//! Synthesized closed hi-hat: very short, high-pitched noise.

use std::f32::consts::TAU;

use crate::dsp::{Noise, decay_coeff, is_valid_sample_rate};
use crate::voice::Voice;

/// Everything below roughly this frequency is filtered out, leaving the bright "tss".
const HIGH_PASS_HZ: f32 = 7_000.0;
const AMP_TAU_SECONDS: f32 = 0.015;
/// Total length of one hit.
pub const LENGTH_SECONDS: f32 = 0.08;
const GAIN: f32 = 0.5;
const NOISE_SEED: u32 = 0x5EED_0002;

/// One hi-hat hit.
#[derive(Clone, Copy)]
pub struct HiHat {
    sample_rate: f32,
    amp_coeff: f32,
    /// One-pole high-pass filter coefficient.
    filter_coeff: f32,
    length_samples: u32,

    amp: f32,
    noise: Noise,
    previous_input: f32,
    previous_output: f32,
    remaining_samples: u32,
}

impl HiHat {
    pub const fn new() -> Self {
        Self {
            sample_rate: 0.0,
            amp_coeff: 0.0,
            filter_coeff: 0.0,
            length_samples: 0,
            amp: 0.0,
            noise: Noise::new(NOISE_SEED),
            previous_input: 0.0,
            previous_output: 0.0,
            remaining_samples: 0,
        }
    }

    /// One-pole high-pass: passes quick changes (high frequencies), blocks slow ones.
    fn high_pass(&mut self, input: f32) -> f32 {
        let output = self.filter_coeff * (self.previous_output + input - self.previous_input);
        self.previous_input = input;
        self.previous_output = output;
        output
    }
}

impl Voice for HiHat {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        self.sample_rate = sample_rate;
        self.amp_coeff = decay_coeff(AMP_TAU_SECONDS, sample_rate);
        let rc = 1.0 / (TAU * HIGH_PASS_HZ);
        self.filter_coeff = rc / (rc + 1.0 / sample_rate);
        self.length_samples = (LENGTH_SECONDS * sample_rate) as u32;
        self.remaining_samples = 0;
    }

    fn trigger(&mut self) {
        if self.sample_rate <= 0.0 {
            return;
        }
        self.amp = 1.0;
        self.previous_input = 0.0;
        self.previous_output = 0.0;
        self.remaining_samples = self.length_samples;
    }

    fn next_sample(&mut self) -> f32 {
        if self.remaining_samples == 0 {
            return 0.0;
        }
        let raw = self.noise.next_sample();
        let value = self.high_pass(raw) * self.amp * GAIN;

        self.amp *= self.amp_coeff;
        self.remaining_samples -= 1;
        value
    }

    fn is_active(&self) -> bool {
        self.remaining_samples > 0
    }

    fn set_seed(&mut self, seed: u32) {
        self.noise = Noise::for_voice(NOISE_SEED, seed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::test_support::{
        check_drum_basics, check_seeds_differ, check_silent_without_sample_rate,
    };

    #[test]
    fn behaves_like_a_drum() {
        check_drum_basics(HiHat::new(), LENGTH_SECONDS, 0.2);
    }

    #[test]
    fn stays_silent_without_a_sample_rate() {
        check_silent_without_sample_rate(HiHat::new());
    }

    #[test]
    fn differently_seeded_voices_play_different_noise() {
        check_seeds_differ(HiHat::new());
    }
}
