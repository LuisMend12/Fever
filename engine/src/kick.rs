//! Synthesized kick drum: a sine wave whose pitch sweeps down fast while its volume decays.

use std::f32::consts::TAU;

use crate::dsp::{decay_coeff, is_valid_sample_rate};
use crate::voice::Voice;

/// Pitch at the moment of the hit.
const START_HZ: f32 = 150.0;
/// Pitch the sweep settles toward.
const END_HZ: f32 = 50.0;
/// Time constant of the pitch sweep (how fast 150 Hz falls toward 50 Hz).
const PITCH_TAU_SECONDS: f32 = 0.03;
/// Time constant of the volume decay.
const AMP_TAU_SECONDS: f32 = 0.08;
/// Total length of one hit. After this the kick is silent.
pub const LENGTH_SECONDS: f32 = 0.4;
/// Output level, kept below 1.0 to leave headroom.
const GAIN: f32 = 0.8;

/// One kick hit.
#[derive(Clone, Copy)]
pub struct Kick {
    sample_rate: f32,
    /// Per-sample multipliers that turn the exponential decays into one multiply each.
    pitch_coeff: f32,
    amp_coeff: f32,
    length_samples: u32,

    // State of the current hit.
    phase: f32,
    pitch_offset_hz: f32,
    amp: f32,
    remaining_samples: u32,
}

impl Kick {
    /// A kick with no sample rate yet. It stays silent until `set_sample_rate` is called.
    pub const fn new() -> Self {
        Self {
            sample_rate: 0.0,
            pitch_coeff: 0.0,
            amp_coeff: 0.0,
            length_samples: 0,
            phase: 0.0,
            pitch_offset_hz: 0.0,
            amp: 0.0,
            remaining_samples: 0,
        }
    }
}

impl Voice for Kick {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        self.sample_rate = sample_rate;
        self.pitch_coeff = decay_coeff(PITCH_TAU_SECONDS, sample_rate);
        self.amp_coeff = decay_coeff(AMP_TAU_SECONDS, sample_rate);
        self.length_samples = (LENGTH_SECONDS * sample_rate) as u32;
        self.remaining_samples = 0;
    }

    fn trigger(&mut self) {
        if self.sample_rate <= 0.0 {
            return;
        }
        self.phase = 0.0;
        self.pitch_offset_hz = START_HZ - END_HZ;
        self.amp = 1.0;
        self.remaining_samples = self.length_samples;
    }

    fn next_sample(&mut self) -> f32 {
        if self.remaining_samples == 0 {
            return 0.0;
        }
        let value = self.phase.sin() * self.amp * GAIN;

        let freq_hz = END_HZ + self.pitch_offset_hz;
        self.phase = (self.phase + TAU * freq_hz / self.sample_rate) % TAU;
        self.pitch_offset_hz *= self.pitch_coeff;
        self.amp *= self.amp_coeff;
        self.remaining_samples -= 1;

        value
    }

    fn is_active(&self) -> bool {
        self.remaining_samples > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::test_support::{
        check_drum_basics, check_silent_without_sample_rate, ready, render,
    };

    #[test]
    fn behaves_like_a_drum() {
        check_drum_basics(Kick::new(), LENGTH_SECONDS, 0.5);
    }

    #[test]
    fn stays_silent_without_a_sample_rate() {
        check_silent_without_sample_rate(Kick::new());
    }

    #[test]
    fn retrigger_restarts_from_the_beginning() {
        let mut fresh = ready(Kick::new());
        fresh.trigger();
        let expected = render(&mut fresh, 0.01);

        let mut kick = ready(Kick::new());
        kick.trigger();
        render(&mut kick, 0.1);
        kick.trigger();
        let actual = render(&mut kick, 0.01);

        assert_eq!(actual, expected);
    }
}
