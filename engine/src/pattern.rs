//! The engine's copy of the step-sequencer grid: which drums play on which steps, and how hard.
//!
//! The UI owns the pattern and sends one cell at a time (live, even while playing).
//! The engine keeps this copy so it can fire drums on each step's exact sample.
//! Each cell is a MIDI-style velocity: 0 = off, 1–127 = on at that strength.

use crate::Drum;
use crate::transport::STEPS_PER_BAR;

/// Highest velocity, as in MIDI.
pub const MAX_VELOCITY: u8 = 127;

const STEPS: usize = STEPS_PER_BAR as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// `cells[drum][step]` is a velocity, indexed by `Drum as usize`.
    cells: [[u8; STEPS]; Drum::COUNT],
}

impl Pattern {
    pub const fn new() -> Self {
        Self {
            cells: [[0; STEPS]; Drum::COUNT],
        }
    }

    /// Set one cell's velocity (0 turns it off). Returns `false` (and changes nothing) if
    /// `step` is out of range or `velocity` is above 127.
    pub fn set(&mut self, drum: Drum, step: u32, velocity: u32) -> bool {
        let Ok(velocity) = u8::try_from(velocity) else {
            return false;
        };
        if velocity > MAX_VELOCITY {
            return false;
        }
        match self.cells[drum as usize].get_mut(step as usize) {
            Some(cell) => {
                *cell = velocity;
                true
            }
            None => false,
        }
    }

    /// The velocity `drum` plays at on `step` (0 = off). Out-of-range steps are off.
    pub fn velocity(&self, drum: Drum, step: u32) -> u8 {
        self.cells[drum as usize]
            .get(step as usize)
            .copied()
            .unwrap_or(0)
    }
}

/// Loudness for a velocity: `(v / 127)²`. The square curve matches how ears hear loudness
/// better than a straight line (velocity 64 is about a quarter of full amplitude).
pub fn velocity_gain(velocity: u8) -> f32 {
    let fraction = f32::from(velocity.min(MAX_VELOCITY)) / f32::from(MAX_VELOCITY);
    fraction * fraction
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_empty() {
        let pattern = Pattern::new();
        for drum in Drum::ALL {
            for step in 0..STEPS_PER_BAR {
                assert_eq!(pattern.velocity(drum, step), 0);
            }
        }
    }

    #[test]
    fn set_changes_one_cell() {
        let mut pattern = Pattern::new();
        assert!(pattern.set(Drum::Snare, 4, 100));
        assert_eq!(pattern.velocity(Drum::Snare, 4), 100);
        assert_eq!(pattern.velocity(Drum::Kick, 4), 0, "other drum changed");
        assert_eq!(pattern.velocity(Drum::Snare, 5), 0, "other step changed");

        assert!(pattern.set(Drum::Snare, 4, 0));
        assert_eq!(pattern, Pattern::new());
    }

    #[test]
    fn rejects_out_of_range_steps_and_velocities() {
        let mut pattern = Pattern::new();
        assert!(!pattern.set(Drum::Kick, STEPS_PER_BAR, 100));
        assert!(!pattern.set(Drum::Kick, u32::MAX, 100));
        assert!(!pattern.set(Drum::Kick, 0, 128));
        assert!(
            !pattern.set(Drum::Kick, 0, 256),
            "must not wrap around to 0"
        );
        assert!(!pattern.set(Drum::Kick, 0, u32::MAX));
        assert_eq!(pattern, Pattern::new());
        assert!(pattern.set(Drum::Kick, 0, 127), "127 is allowed");
    }

    #[test]
    fn velocity_curve_is_squared() {
        assert_eq!(velocity_gain(0), 0.0);
        assert_eq!(velocity_gain(127), 1.0);
        let half = velocity_gain(64);
        assert!((half - (64.0f32 / 127.0).powi(2)).abs() < 1e-6);
        assert!(half > 0.25 && half < 0.26);
        assert!(
            velocity_gain(10) < velocity_gain(11),
            "louder as velocity rises"
        );
    }
}
