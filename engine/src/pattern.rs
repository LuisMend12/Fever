//! The engine's copy of the step-sequencer grid: which drums play on which steps.
//!
//! The UI owns the pattern and sends one cell at a time (live, even while playing).
//! The engine keeps this copy so it can fire drums on each step's exact sample.

use crate::Drum;
use crate::transport::STEPS_PER_BAR;

const STEPS: usize = STEPS_PER_BAR as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// `cells[drum][step]`, indexed by `Drum as usize`.
    cells: [[bool; STEPS]; Drum::COUNT],
}

impl Pattern {
    pub const fn new() -> Self {
        Self {
            cells: [[false; STEPS]; Drum::COUNT],
        }
    }

    /// Turn one cell on or off. Returns `false` (and changes nothing) if `step` is out of range.
    pub fn set(&mut self, drum: Drum, step: u32, on: bool) -> bool {
        match self.cells[drum as usize].get_mut(step as usize) {
            Some(cell) => {
                *cell = on;
                true
            }
            None => false,
        }
    }

    /// Whether `drum` plays on `step`. Out-of-range steps are off.
    pub fn is_on(&self, drum: Drum, step: u32) -> bool {
        self.cells[drum as usize]
            .get(step as usize)
            .copied()
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_empty() {
        let pattern = Pattern::new();
        for drum in Drum::ALL {
            for step in 0..STEPS_PER_BAR {
                assert!(!pattern.is_on(drum, step));
            }
        }
    }

    #[test]
    fn set_turns_one_cell_on_and_off() {
        let mut pattern = Pattern::new();
        assert!(pattern.set(Drum::Snare, 4, true));
        assert!(pattern.is_on(Drum::Snare, 4));
        assert!(!pattern.is_on(Drum::Kick, 4), "other drum changed");
        assert!(!pattern.is_on(Drum::Snare, 5), "other step changed");

        assert!(pattern.set(Drum::Snare, 4, false));
        assert_eq!(pattern, Pattern::new());
    }

    #[test]
    fn rejects_steps_out_of_range() {
        let mut pattern = Pattern::new();
        assert!(!pattern.set(Drum::Kick, STEPS_PER_BAR, true));
        assert!(!pattern.set(Drum::Kick, u32::MAX, true));
        assert_eq!(pattern, Pattern::new());
        assert!(!pattern.is_on(Drum::Kick, u32::MAX));
    }
}
