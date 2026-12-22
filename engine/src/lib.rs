//! Fever's audio engine.
//!
//! The JS ↔ Rust boundary is numbers only (no wasm-bindgen):
//! - `init(sample_rate)` once, after the AudioWorklet instantiates the module
//! - `trigger(drum)` when the UI sends a trigger message (see [`Drum`] for the numbers)
//! - `render()` on every `process()` call, which fills the output buffer
//! - `output_ptr()` once, so JS can view the buffer as a `Float32Array`

mod dsp;
mod hihat;
mod kick;
mod snare;
mod voice;

use std::cell::UnsafeCell;

use hihat::HiHat;
use kick::Kick;
use snare::Snare;
use voice::VoicePool;

/// Samples per render call. Matches the Web Audio render quantum.
pub const BLOCK_SIZE: usize = 128;
/// Overlapping hits each drum can play before the oldest is stolen.
const VOICES_PER_DRUM: usize = 8;
/// Scales the summed drums down so stacked hits rarely reach the ±1 limit.
const MASTER_GAIN: f32 = 0.6;

/// The drum numbers JS sends to `trigger`. Keep in sync with `DRUM` in web/src/messages.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drum {
    Kick = 0,
    Snare = 1,
    HiHat = 2,
}

impl Drum {
    /// `None` for a number that isn't a drum, so bad input from JS is ignored.
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0 => Some(Self::Kick),
            1 => Some(Self::Snare),
            2 => Some(Self::HiHat),
            _ => None,
        }
    }
}

struct Engine {
    kick: VoicePool<Kick, VOICES_PER_DRUM>,
    snare: VoicePool<Snare, VOICES_PER_DRUM>,
    hihat: VoicePool<HiHat, VOICES_PER_DRUM>,
    /// Mono output. JS copies it to both stereo channels.
    output: [f32; BLOCK_SIZE],
}

impl Engine {
    const fn new() -> Self {
        Self {
            kick: VoicePool::new(Kick::new()),
            snare: VoicePool::new(Snare::new()),
            hihat: VoicePool::new(HiHat::new()),
            output: [0.0; BLOCK_SIZE],
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.kick.set_sample_rate(sample_rate);
        self.snare.set_sample_rate(sample_rate);
        self.hihat.set_sample_rate(sample_rate);
    }

    fn trigger(&mut self, drum: Drum) {
        match drum {
            Drum::Kick => self.kick.trigger(),
            Drum::Snare => self.snare.trigger(),
            Drum::HiHat => self.hihat.trigger(),
        }
    }

    fn render(&mut self) {
        for sample in self.output.iter_mut() {
            let mix = self.kick.next_sample() + self.snare.next_sample() + self.hihat.next_sample();
            *sample = (mix * MASTER_GAIN).clamp(-1.0, 1.0);
        }
    }
}

/// Holds the global engine. `UnsafeCell` is Rust's marker for "mutated through a shared
/// reference"; we promise (below) that this only ever happens from one thread.
struct EngineCell(UnsafeCell<Engine>);

// SAFETY: this crate is only run as a WASM module inside one AudioWorklet, which is a single
// thread. Nothing ever accesses the cell from two threads.
unsafe impl Sync for EngineCell {}

/// The one engine instance. Rust owns this memory; JS only reads `output` through a pointer.
static ENGINE: EngineCell = EngineCell(UnsafeCell::new(Engine::new()));

fn engine() -> &'static mut Engine {
    // SAFETY: single thread (see `EngineCell`), and each export takes this reference once and
    // drops it before returning. The exports never call each other, so at most one
    // `&mut Engine` exists at a time.
    unsafe { &mut *ENGINE.0.get() }
}

#[unsafe(no_mangle)]
pub extern "C" fn init(sample_rate: f32) {
    engine().set_sample_rate(sample_rate);
}

/// Play one hit of a drum. Unknown drum numbers are ignored.
#[unsafe(no_mangle)]
pub extern "C" fn trigger(drum: u32) {
    if let Some(drum) = Drum::from_id(drum) {
        engine().trigger(drum);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn render() {
    engine().render();
}

/// Byte offset of the output buffer inside WASM linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn output_ptr() -> *const f32 {
    engine().output.as_ptr()
}

/// Length of the output buffer, so JS doesn't have to hard-code it.
#[unsafe(no_mangle)]
pub extern "C" fn block_size() -> u32 {
    BLOCK_SIZE as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_engine() -> Engine {
        let mut engine = Engine::new();
        engine.set_sample_rate(48_000.0);
        engine
    }

    fn render_blocks(engine: &mut Engine, blocks: usize) -> Vec<f32> {
        let mut all = Vec::with_capacity(blocks * BLOCK_SIZE);
        for _ in 0..blocks {
            engine.render();
            all.extend_from_slice(&engine.output);
        }
        all
    }

    #[test]
    fn drum_numbers_match_the_js_side() {
        assert_eq!(Drum::from_id(0), Some(Drum::Kick));
        assert_eq!(Drum::from_id(1), Some(Drum::Snare));
        assert_eq!(Drum::from_id(2), Some(Drum::HiHat));
        assert_eq!(Drum::from_id(3), None);
        assert_eq!(Drum::from_id(u32::MAX), None);
    }

    #[test]
    fn is_silent_until_a_drum_is_triggered() {
        let mut engine = ready_engine();
        assert!(render_blocks(&mut engine, 4).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn each_drum_makes_sound() {
        for drum in [Drum::Kick, Drum::Snare, Drum::HiHat] {
            let mut engine = ready_engine();
            engine.trigger(drum);
            let out = render_blocks(&mut engine, 8);
            assert!(out.iter().any(|s| s.abs() > 0.05), "{drum:?} was silent");
        }
    }

    #[test]
    fn many_stacked_hits_stay_within_unit_range() {
        let mut engine = ready_engine();
        for _ in 0..VOICES_PER_DRUM * 2 {
            engine.trigger(Drum::Kick);
            engine.trigger(Drum::Snare);
            engine.trigger(Drum::HiHat);
        }
        let out = render_blocks(&mut engine, 40);
        assert!(out.iter().all(|s| s.abs() <= 1.0));
    }
}
