//! Synthesized snare: a short low tone (the drum body) plus a burst of noise (the wires).

use std::f32::consts::TAU;

use crate::dsp::{Noise, decay_coeff, is_valid_sample_rate};
use crate::voice::Voice;

/// Pitch of the drum body.
const TONE_HZ: f32 = 180.0;
const TONE_TAU_SECONDS: f32 = 0.04;
const NOISE_TAU_SECONDS: f32 = 0.05;
/// How much of each part goes into the mix.
const TONE_LEVEL: f32 = 0.45;
const NOISE_LEVEL: f32 = 0.55;
/// Total length of one hit.
pub const LENGTH_SECONDS: f32 = 0.25;
const GAIN: f32 = 0.7;
const NOISE_SEED: u32 = 0x5EED_0001;

/// One snare hit.
#[derive(Clone, Copy)]
pub struct Snare {
    sample_rate: f32,
    tone_coeff: f32,
    noise_coeff: f32,
    length_samples: u32,

    phase: f32,
    tone_amp: f32,
    noise_amp: f32,
    noise: Noise,
    remaining_samples: u32,
}

impl Snare {
    pub const fn new() -> Self {
        Self {
            sample_rate: 0.0,
            tone_coeff: 0.0,
            noise_coeff: 0.0,
            length_samples: 0,
            phase: 0.0,
            tone_amp: 0.0,
            noise_amp: 0.0,
            noise: Noise::new(NOISE_SEED),
            remaining_samples: 0,
        }
    }
}

impl Voice for Snare {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        self.sample_rate = sample_rate;
        self.tone_coeff = decay_coeff(TONE_TAU_SECONDS, sample_rate);
        self.noise_coeff = decay_coeff(NOISE_TAU_SECONDS, sample_rate);
        self.length_samples = (LENGTH_SECONDS * sample_rate) as u32;
        self.remaining_samples = 0;
    }

    fn trigger(&mut self) {
        if self.sample_rate <= 0.0 {
            return;
        }
        self.phase = 0.0;
        self.tone_amp = 1.0;
        self.noise_amp = 1.0;
        self.remaining_samples = self.length_samples;
    }

    fn next_sample(&mut self) -> f32 {
        if self.remaining_samples == 0 {
            return 0.0;
        }
        let tone = self.phase.sin() * self.tone_amp * TONE_LEVEL;
        let noise = self.noise.next_sample() * self.noise_amp * NOISE_LEVEL;

        self.phase = (self.phase + TAU * TONE_HZ / self.sample_rate) % TAU;
        self.tone_amp *= self.tone_coeff;
        self.noise_amp *= self.noise_coeff;
        self.remaining_samples -= 1;

        (tone + noise) * GAIN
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
        check_drum_basics(Snare::new(), LENGTH_SECONDS, 0.3);
    }

    #[test]
    fn stays_silent_without_a_sample_rate() {
        check_silent_without_sample_rate(Snare::new());
    }

    #[test]
    fn differently_seeded_voices_play_different_noise() {
        check_seeds_differ(Snare::new());
    }
}
