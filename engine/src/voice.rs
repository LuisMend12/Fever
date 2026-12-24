//! Voices and the shared voice pool.
//!
//! A *voice* is one playing hit of an instrument, with its own state. The pool holds a fixed
//! number of voices so hits can overlap. When every voice is busy, the oldest one is stolen:
//! it is copied into a "fading" slot that ramps down over a few milliseconds (so it doesn't
//! click) while the new hit starts right away in the freed slot.

use crate::dsp::is_valid_sample_rate;

/// How long a stolen voice takes to fade out.
const STEAL_FADE_SECONDS: f32 = 0.003;

/// What the pool needs from any instrument's voice.
pub trait Voice: Copy {
    fn set_sample_rate(&mut self, sample_rate: f32);
    /// Start a hit from the beginning.
    fn trigger(&mut self);
    /// Next output sample (0.0 when not active).
    fn next_sample(&mut self) -> f32;
    fn is_active(&self) -> bool;
    /// Give this voice its own random seed, so voices that use noise don't all play the
    /// same noise. The pool calls it with a different number for each voice. Optional.
    fn set_seed(&mut self, _seed: u32) {}
}

/// `N` voices of type `V`, stored inline in a fixed array: nothing is allocated on the audio thread.
pub struct VoicePool<V: Voice, const N: usize> {
    voices: [V; N],
    /// When each voice was last triggered, as a counter. The smallest is the oldest.
    started_at: [u64; N],
    next_stamp: u64,
    /// Each voice's loudness for its current hit (from velocity), 0.0–1.0.
    gains: [f32; N],

    /// A copy of the last stolen voice, still sounding while it fades out.
    fading: V,
    /// The stolen voice's own hit gain, kept so its fade starts from the right level.
    fading_hit_gain: f32,
    fade_gain: f32,
    /// How much `fade_gain` drops per sample. Zero until the sample rate is known.
    fade_step: f32,
}

impl<V: Voice, const N: usize> VoicePool<V, N> {
    /// A pool whose voices all start as copies of `voice`.
    pub const fn new(voice: V) -> Self {
        Self {
            voices: [voice; N],
            started_at: [0; N],
            next_stamp: 0,
            gains: [1.0; N],
            fading: voice,
            fading_hit_gain: 1.0,
            fade_gain: 0.0,
            fade_step: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        for (index, voice) in (1u32..).zip(self.voices.iter_mut()) {
            voice.set_sample_rate(sample_rate);
            voice.set_seed(index);
        }
        self.fading.set_sample_rate(sample_rate);
        self.fade_gain = 0.0;
        self.fade_step = 1.0 / (STEAL_FADE_SECONDS * sample_rate);
    }

    /// Start a new hit at `gain` (0.0–1.0, from velocity) in a free voice, or steal the
    /// oldest one if all are busy. A gain that isn't a number plays silently.
    pub fn trigger(&mut self, gain: f32) {
        let gain = if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let slot = self.free_slot().unwrap_or_else(|| self.oldest_slot());

        if self.voices[slot].is_active() && self.fade_step > 0.0 {
            // If an earlier steal is still fading, it gets cut here. That's rare and quiet.
            self.fading = self.voices[slot];
            self.fading_hit_gain = self.gains[slot];
            self.fade_gain = 1.0;
        }

        self.gains[slot] = gain;
        self.voices[slot].trigger();
        self.started_at[slot] = self.next_stamp;
        self.next_stamp += 1;
    }

    /// The sum of every voice's next sample, plus the fading voice.
    pub fn next_sample(&mut self) -> f32 {
        let mut sum: f32 = self
            .voices
            .iter_mut()
            .zip(self.gains)
            .map(|(voice, gain)| voice.next_sample() * gain)
            .sum();

        if self.fade_gain > 0.0 {
            sum += self.fading.next_sample() * self.fading_hit_gain * self.fade_gain;
            self.fade_gain = (self.fade_gain - self.fade_step).max(0.0);
        }
        sum
    }

    fn free_slot(&self) -> Option<usize> {
        self.voices.iter().position(|voice| !voice.is_active())
    }

    fn oldest_slot(&self) -> usize {
        (0..N)
            .min_by_key(|&slot| self.started_at[slot])
            .unwrap_or(0)
    }

    #[cfg(test)]
    pub fn active_count(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }
}

/// Checks every drum voice should pass. Each drum's test module calls these.
#[cfg(test)]
pub mod test_support {
    use super::Voice;

    pub const RATE: f32 = 48_000.0;

    pub fn ready<V: Voice>(mut voice: V) -> V {
        voice.set_sample_rate(RATE);
        voice
    }

    pub fn render<V: Voice>(voice: &mut V, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .map(|_| voice.next_sample())
            .collect()
    }

    pub fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    /// Silent before a trigger; audible, within ±1, then silent after `length_seconds`.
    pub fn check_drum_basics<V: Voice>(new_voice: V, length_seconds: f32, min_peak: f32) {
        let mut voice = ready(new_voice);
        assert!(!voice.is_active());
        assert_eq!(
            peak(&render(&mut voice, 0.05)),
            0.0,
            "sound before a trigger"
        );

        voice.trigger();
        assert!(voice.is_active());
        let hit = render(&mut voice, length_seconds);
        let hit_peak = peak(&hit);
        assert!(hit_peak >= min_peak, "peak {hit_peak} below {min_peak}");
        assert!(hit_peak <= 1.0, "peak {hit_peak} above 1.0");

        let tail = &hit[hit.len() - 128..];
        assert!(peak(tail) < 0.02, "tail still loud: {}", peak(tail));
        assert!(!voice.is_active(), "still active after its length");
        assert_eq!(
            peak(&render(&mut voice, 0.05)),
            0.0,
            "sound after the hit ended"
        );
    }

    /// Two voices given different seeds and triggered together don't produce the same output.
    pub fn check_seeds_differ<V: Voice>(new_voice: V) {
        let mut first = ready(new_voice);
        let mut second = ready(new_voice);
        first.set_seed(1);
        second.set_seed(2);
        first.trigger();
        second.trigger();
        assert_ne!(render(&mut first, 0.01), render(&mut second, 0.01));
    }

    /// Stays silent when triggered without a valid sample rate.
    pub fn check_silent_without_sample_rate<V: Voice>(mut voice: V) {
        voice.set_sample_rate(f32::NAN);
        voice.trigger();
        assert!(!voice.is_active());
        assert_eq!(peak(&render(&mut voice, 0.01)), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::RATE;
    use super::*;

    /// A voice that outputs a constant 1.0 for `LENGTH` samples, so sums are easy to predict.
    #[derive(Clone, Copy)]
    struct TestVoice {
        ready: bool,
        remaining: u32,
    }

    const LENGTH: u32 = 10_000;

    impl Voice for TestVoice {
        fn set_sample_rate(&mut self, _sample_rate: f32) {
            self.ready = true;
        }
        fn trigger(&mut self) {
            if self.ready {
                self.remaining = LENGTH;
            }
        }
        fn next_sample(&mut self) -> f32 {
            if self.remaining == 0 {
                return 0.0;
            }
            self.remaining -= 1;
            1.0
        }
        fn is_active(&self) -> bool {
            self.remaining > 0
        }
    }

    fn pool() -> VoicePool<TestVoice, 8> {
        let mut pool = VoicePool::new(TestVoice {
            ready: false,
            remaining: 0,
        });
        pool.set_sample_rate(RATE);
        pool
    }

    #[test]
    fn hits_overlap_up_to_the_voice_count() {
        let mut pool = pool();
        for expected in 1..=8 {
            pool.trigger(1.0);
            assert_eq!(pool.active_count(), expected);
        }
        assert_eq!(pool.next_sample(), 8.0);
    }

    #[test]
    fn a_ninth_hit_steals_the_oldest_voice() {
        let mut pool = pool();
        for _ in 0..8 {
            pool.trigger(1.0);
        }
        let oldest = pool.oldest_slot();
        assert_eq!(pool.started_at[oldest], 0);

        pool.trigger(1.0);

        assert_eq!(pool.active_count(), 8);
        assert_eq!(
            pool.started_at[oldest], 8,
            "the oldest slot should hold the new hit"
        );
        assert!(pool.started_at.iter().all(|&stamp| stamp >= 1));
    }

    #[test]
    fn a_stolen_voice_fades_out_smoothly_instead_of_cutting() {
        let mut pool = pool();
        for _ in 0..8 {
            pool.trigger(1.0);
        }
        pool.next_sample();
        pool.trigger(1.0); // Steals a voice that is still at full level.

        // 7 old voices + the new hit + the stolen voice at full gain.
        let first = pool.next_sample();
        assert!(
            (first - 9.0).abs() < 1e-6,
            "first sample after steal was {first}"
        );

        let fade_samples = (STEAL_FADE_SECONDS * RATE).ceil() as usize;
        let mut previous = first;
        for _ in 0..fade_samples + 10 {
            let sample = pool.next_sample();
            assert!(
                previous - sample <= pool.fade_step + 1e-6,
                "dropped too fast"
            );
            assert!(
                sample <= previous + 1e-6,
                "should only go down while fading"
            );
            previous = sample;
        }
        assert_eq!(previous, 8.0, "fade should end with just the 8 live voices");
    }

    #[test]
    fn each_hit_is_scaled_by_its_own_gain() {
        let mut pool = pool();
        pool.trigger(0.25);
        pool.trigger(0.5);
        assert!((pool.next_sample() - 0.75).abs() < 1e-6);
    }

    #[test]
    fn gain_is_clamped_and_nan_is_silent() {
        for (gain, expected) in [(2.0, 1.0), (f32::NAN, 0.0), (-1.0, 0.0)] {
            let mut fresh = pool();
            fresh.trigger(gain);
            assert!((fresh.next_sample() - expected).abs() < 1e-6, "gain {gain}");
        }
    }

    #[test]
    fn a_stolen_voice_keeps_its_own_gain_while_fading() {
        let mut pool = pool();
        pool.trigger(0.5); // the oldest, quieter hit
        for _ in 0..7 {
            pool.trigger(1.0);
        }
        pool.next_sample();
        pool.trigger(1.0); // steals the 0.5 hit

        // 7 old voices + the new hit + the stolen voice at its own 0.5 gain.
        let first = pool.next_sample();
        assert!(
            (first - 8.5).abs() < 1e-6,
            "first sample after steal was {first}"
        );
    }

    #[test]
    fn does_nothing_before_the_sample_rate_is_set() {
        let mut pool: VoicePool<TestVoice, 8> = VoicePool::new(TestVoice {
            ready: false,
            remaining: 0,
        });
        pool.trigger(1.0);
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.next_sample(), 0.0);
    }
}
