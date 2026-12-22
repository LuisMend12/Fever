//! Small DSP building blocks shared by the instruments.

/// Multiplier that shrinks a value by a factor of e every `tau_seconds`.
/// Multiplying by it once per sample gives an exponential decay.
pub fn decay_coeff(tau_seconds: f32, sample_rate: f32) -> f32 {
    (-1.0 / (tau_seconds * sample_rate)).exp()
}

/// True for a sample rate we can use: finite and above zero.
pub fn is_valid_sample_rate(sample_rate: f32) -> bool {
    sample_rate.is_finite() && sample_rate > 0.0
}

/// White noise from a xorshift32 random-number generator.
/// No allocation and no library, and a given seed always gives the same sequence (good for tests).
#[derive(Clone, Copy)]
pub struct Noise {
    state: u32,
}

impl Noise {
    pub const fn new(seed: u32) -> Self {
        // xorshift gets stuck at zero, so never start there.
        Self {
            state: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    /// A generator for voice number `voice_seed`, derived from an instrument's `base` seed.
    /// Different voice numbers give different sequences.
    pub const fn for_voice(base: u32, voice_seed: u32) -> Self {
        Self::new(base ^ voice_seed.wrapping_mul(0x9E37_79B9))
    }

    /// Next noise sample, evenly spread between -1.0 and 1.0.
    pub fn next_sample(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_within_unit_range_and_varies() {
        let mut noise = Noise::new(1);
        let samples: Vec<f32> = (0..10_000).map(|_| noise.next_sample()).collect();
        assert!(samples.iter().all(|s| (-1.0..=1.0).contains(s)));
        assert!(samples.iter().any(|&s| s > 0.5));
        assert!(samples.iter().any(|&s| s < -0.5));
    }

    #[test]
    fn noise_never_gets_stuck_with_a_zero_seed() {
        let mut noise = Noise::new(0);
        let first = noise.next_sample();
        let second = noise.next_sample();
        assert_ne!(first, second);
    }

    #[test]
    fn rejects_unusable_sample_rates() {
        assert!(is_valid_sample_rate(48_000.0));
        assert!(!is_valid_sample_rate(0.0));
        assert!(!is_valid_sample_rate(-1.0));
        assert!(!is_valid_sample_rate(f32::NAN));
        assert!(!is_valid_sample_rate(f32::INFINITY));
    }
}
