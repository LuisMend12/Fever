//! The transport: play / stop / tempo, and a sample-accurate step clock.
//!
//! The clock moves forward one sample at a time. A step lasts `sample_rate × 60 / bpm / 4`
//! samples (four steps per beat). Whenever the count crosses the end of a step, the next step
//! starts on that exact sample, even in the middle of a 128-sample block. Positions are kept
//! in `f64`, and the leftover fraction carries into the next step, so timing never drifts.

use crate::dsp::is_valid_sample_rate;

/// 16th notes: four steps per beat.
pub const STEPS_PER_BEAT: u32 = 4;
/// One bar of 4/4 = 16 steps, then the pattern loops.
pub const STEPS_PER_BAR: u32 = 16;
pub const DEFAULT_BPM: f32 = 120.0;
pub const MIN_BPM: f32 = 40.0;
pub const MAX_BPM: f32 = 300.0;

pub struct Transport {
    sample_rate: f64,
    bpm: f64,
    /// Length of one step in samples (can be fractional).
    samples_per_step: f64,

    playing: bool,
    /// The step that is currently sounding, 0..STEPS_PER_BAR.
    step: u32,
    /// Samples since the current step began.
    samples_into_step: f64,
    /// True right after `play()`: step 0 starts on the next sample.
    start_pending: bool,
}

impl Transport {
    pub const fn new() -> Self {
        Self {
            sample_rate: 0.0,
            bpm: DEFAULT_BPM as f64,
            samples_per_step: 0.0,
            playing: false,
            step: 0,
            samples_into_step: 0.0,
            start_pending: false,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        self.sample_rate = sample_rate as f64;
        self.update_step_length();
    }

    /// Change the tempo. Values outside `MIN_BPM..=MAX_BPM` (or not a number) are ignored.
    /// While playing, the position inside the current step is kept as a fraction
    /// (e.g. 94% through stays 94% through), so a big tempo jump never fires a burst of steps.
    pub fn set_tempo(&mut self, bpm: f32) -> bool {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return false;
        }
        let old_step_length = self.samples_per_step;
        self.bpm = bpm as f64;
        self.update_step_length();
        if self.playing && old_step_length > 0.0 {
            let fraction = self.samples_into_step / old_step_length;
            self.samples_into_step = fraction * self.samples_per_step;
        }
        true
    }

    /// Start from step 0. Does nothing if already playing.
    pub fn play(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        self.step = 0;
        self.samples_into_step = 0.0;
        self.start_pending = true;
    }

    /// Stop and go back to step 0.
    pub fn stop(&mut self) {
        self.playing = false;
        self.step = 0;
        self.samples_into_step = 0.0;
        self.start_pending = false;
    }

    /// The current step, or `None` when stopped.
    pub fn current_step(&self) -> Option<u32> {
        self.playing.then_some(self.step)
    }

    /// Move forward one sample. Returns the step number if a step starts on this sample.
    pub fn tick(&mut self) -> Option<u32> {
        if !self.playing || self.samples_per_step <= 0.0 {
            return None;
        }
        if self.start_pending {
            self.start_pending = false;
            self.samples_into_step = 1.0;
            return Some(self.step);
        }
        if self.samples_into_step >= self.samples_per_step {
            // Keep the leftover fraction so the next step boundary is still exact.
            self.samples_into_step -= self.samples_per_step;
            self.step = (self.step + 1) % STEPS_PER_BAR;
            self.samples_into_step += 1.0;
            return Some(self.step);
        }
        self.samples_into_step += 1.0;
        None
    }

    fn update_step_length(&mut self) {
        if self.sample_rate > 0.0 {
            self.samples_per_step = self.sample_rate * 60.0 / self.bpm / STEPS_PER_BEAT as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn ready() -> Transport {
        let mut transport = Transport::new();
        transport.set_sample_rate(RATE);
        transport
    }

    /// Runs the clock for `samples` samples and returns (sample index, step) for every step start.
    fn step_starts(transport: &mut Transport, samples: usize) -> Vec<(usize, u32)> {
        (0..samples)
            .filter_map(|index| transport.tick().map(|step| (index, step)))
            .collect()
    }

    #[test]
    fn does_nothing_until_play() {
        let mut transport = ready();
        assert_eq!(transport.current_step(), None);
        assert!(step_starts(&mut transport, 48_000).is_empty());
    }

    #[test]
    fn steps_land_on_exact_samples_at_120_bpm() {
        // 48000 × 60 / 120 / 4 = 6000 samples per step.
        let mut transport = ready();
        transport.play();
        let starts = step_starts(&mut transport, 6000 * 4 + 1);
        assert_eq!(
            starts,
            vec![(0, 0), (6000, 1), (12000, 2), (18000, 3), (24000, 4)]
        );
    }

    #[test]
    fn wraps_to_step_0_after_a_bar() {
        let mut transport = ready();
        transport.play();
        let starts = step_starts(&mut transport, 6000 * 17 + 1);
        let steps: Vec<u32> = starts.iter().map(|&(_, step)| step).collect();
        let expected: Vec<u32> = (0..16).chain([0, 1]).collect();
        assert_eq!(steps, expected);
        assert_eq!(starts[16].0, 6000 * 16);
    }

    #[test]
    fn fractional_step_lengths_do_not_drift() {
        // 44100 × 60 / 128 / 4 = 5167.96875 samples per step.
        let mut transport = Transport::new();
        transport.set_sample_rate(44_100.0);
        transport.set_tempo(128.0);
        transport.play();
        let starts = step_starts(&mut transport, 600_000);
        let per_step = 44_100.0 * 60.0 / 128.0 / 4.0;
        for (count, &(index, _)) in starts.iter().enumerate() {
            let ideal = count as f64 * per_step;
            assert!(
                (index as f64 - ideal).abs() < 1.0,
                "step {count} at {index}, ideal {ideal}"
            );
        }
    }

    #[test]
    fn tempo_changes_keep_the_position() {
        let mut transport = ready();
        transport.play();
        step_starts(&mut transport, 6000 * 2 + 100); // into step 2
        assert_eq!(transport.current_step(), Some(2));

        assert!(transport.set_tempo(240.0)); // 3000 samples per step
        assert_eq!(transport.current_step(), Some(2));
        let starts = step_starts(&mut transport, 3000);
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].1, 3);
    }

    #[test]
    fn big_tempo_jump_up_fires_one_step_at_the_scaled_spot() {
        // 40 BPM = 18000 samples per step; 300 BPM = 2400.
        let mut transport = ready();
        assert!(transport.set_tempo(40.0));
        transport.play();
        step_starts(&mut transport, 16_920); // 94% through step 0

        assert!(transport.set_tempo(300.0));
        let starts = step_starts(&mut transport, 2400);
        assert_eq!(starts.len(), 1, "burst of steps: {starts:?}");
        let (index, step) = starts[0];
        assert_eq!(step, 1);
        // The remaining 6% of 2400 samples is 144.
        assert!((143..=145).contains(&index), "step 1 at {index}");
    }

    #[test]
    fn big_tempo_jump_down_waits_the_scaled_remainder() {
        let mut transport = ready();
        assert!(transport.set_tempo(300.0));
        transport.play();
        step_starts(&mut transport, 1200); // 50% through step 0

        assert!(transport.set_tempo(40.0));
        let starts = step_starts(&mut transport, 18_000);
        assert_eq!(starts.len(), 1, "unexpected steps: {starts:?}");
        let (index, step) = starts[0];
        assert_eq!(step, 1);
        // The remaining 50% of 18000 samples is 9000.
        assert!((8999..=9001).contains(&index), "step 1 at {index}");
    }

    #[test]
    fn ignores_tempos_out_of_range() {
        let mut transport = ready();
        for bad in [0.0, 39.9, 300.1, -120.0, f32::NAN, f32::INFINITY] {
            assert!(!transport.set_tempo(bad), "accepted {bad}");
        }
        transport.play();
        assert_eq!(step_starts(&mut transport, 6001).len(), 2, "tempo changed");
    }

    #[test]
    fn stop_resets_and_play_restarts_at_step_0() {
        let mut transport = ready();
        transport.play();
        step_starts(&mut transport, 6000 * 5 + 10);
        assert_eq!(transport.current_step(), Some(5));

        transport.stop();
        assert_eq!(transport.current_step(), None);
        assert!(step_starts(&mut transport, 10_000).is_empty());

        transport.play();
        assert_eq!(transport.current_step(), Some(0));
        assert_eq!(step_starts(&mut transport, 1), vec![(0, 0)]);
    }

    #[test]
    fn play_while_playing_keeps_going() {
        let mut transport = ready();
        transport.play();
        step_starts(&mut transport, 6000 * 3 + 10);
        transport.play();
        assert_eq!(transport.current_step(), Some(3));
    }

    #[test]
    fn stays_silent_without_a_sample_rate() {
        let mut transport = Transport::new();
        transport.play();
        assert!(step_starts(&mut transport, 10_000).is_empty());
    }
}
