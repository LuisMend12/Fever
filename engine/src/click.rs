//! Metronome click: a very short sine blip. Higher on the first beat of the bar (the accent).
//!
//! Clicks are at least 0.2 s apart (one beat at 300 BPM) and last 30 ms, so they never overlap:
//! one voice is enough, and it doesn't need the voice pool.

use std::f32::consts::TAU;

use crate::dsp::{decay_coeff, is_valid_sample_rate};

const NORMAL_HZ: f32 = 1_000.0;
const ACCENT_HZ: f32 = 1_500.0;
const AMP_TAU_SECONDS: f32 = 0.008;
pub const LENGTH_SECONDS: f32 = 0.03;
const GAIN: f32 = 0.35;

pub struct Click {
    sample_rate: f32,
    amp_coeff: f32,
    length_samples: u32,

    phase: f32,
    phase_step: f32,
    amp: f32,
    remaining_samples: u32,
}

impl Click {
    pub const fn new() -> Self {
        Self {
            sample_rate: 0.0,
            amp_coeff: 0.0,
            length_samples: 0,
            phase: 0.0,
            phase_step: 0.0,
            amp: 0.0,
            remaining_samples: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if !is_valid_sample_rate(sample_rate) {
            return;
        }
        self.sample_rate = sample_rate;
        self.amp_coeff = decay_coeff(AMP_TAU_SECONDS, sample_rate);
        self.length_samples = (LENGTH_SECONDS * sample_rate) as u32;
        self.remaining_samples = 0;
    }

    /// Start a click. `accent` = first beat of the bar (higher pitch).
    pub fn trigger(&mut self, accent: bool) {
        if self.sample_rate <= 0.0 {
            return;
        }
        let freq_hz = if accent { ACCENT_HZ } else { NORMAL_HZ };
        self.phase = 0.0;
        self.phase_step = TAU * freq_hz / self.sample_rate;
        self.amp = 1.0;
        self.remaining_samples = self.length_samples;
    }

    pub fn next_sample(&mut self) -> f32 {
        if self.remaining_samples == 0 {
            return 0.0;
        }
        let value = self.phase.sin() * self.amp * GAIN;
        self.phase = (self.phase + self.phase_step) % TAU;
        self.amp *= self.amp_coeff;
        self.remaining_samples -= 1;
        value
    }

    #[cfg(test)]
    pub fn is_active(&self) -> bool {
        self.remaining_samples > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn render(click: &mut Click, samples: usize) -> Vec<f32> {
        (0..samples).map(|_| click.next_sample()).collect()
    }

    /// Counts upward zero crossings, which is roughly the frequency × duration.
    fn rising_crossings(samples: &[f32]) -> usize {
        samples
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count()
    }

    #[test]
    fn is_short_and_quiet_afterwards() {
        let mut click = Click::new();
        click.set_sample_rate(RATE);
        click.trigger(false);
        let out = render(&mut click, (LENGTH_SECONDS * RATE) as usize);
        assert!(out.iter().any(|s| s.abs() > 0.1));
        assert!(out.iter().all(|s| s.abs() <= 1.0));
        assert!(!click.is_active());
        assert!(render(&mut click, 100).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn accent_is_higher_pitched() {
        let samples = (LENGTH_SECONDS * RATE) as usize;
        let mut normal = Click::new();
        normal.set_sample_rate(RATE);
        normal.trigger(false);
        let mut accent = Click::new();
        accent.set_sample_rate(RATE);
        accent.trigger(true);

        let normal_crossings = rising_crossings(&render(&mut normal, samples));
        let accent_crossings = rising_crossings(&render(&mut accent, samples));
        assert!(accent_crossings > normal_crossings);
    }

    #[test]
    fn stays_silent_without_a_sample_rate() {
        let mut click = Click::new();
        click.trigger(true);
        assert!(render(&mut click, 100).iter().all(|&s| s == 0.0));
    }
}
