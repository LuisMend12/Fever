//! Fever's audio engine.
//!
//! The JS ↔ Rust boundary is numbers only (no wasm-bindgen):
//! - `init(sample_rate)` once, after the AudioWorklet instantiates the module
//! - `trigger(drum)` when the UI sends a trigger message (see [`Drum`] for the numbers)
//! - `play()`, `stop()`, `set_tempo(bpm)`, `set_metronome(on)` for the transport
//! - `render()` on every `process()` call, which fills the output buffer
//! - `current_step()` after each render, so JS can show the playing step (-1 when stopped)
//! - `output_ptr()` once, so JS can view the buffer as a `Float32Array`

mod click;
mod dsp;
mod hihat;
mod kick;
mod snare;
mod transport;
mod voice;

use std::cell::UnsafeCell;

use click::Click;
use hihat::HiHat;
use kick::Kick;
use snare::Snare;
use transport::{STEPS_PER_BEAT, Transport};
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
    transport: Transport,
    click: Click,
    metronome_on: bool,
    /// Mono output. JS copies it to both stereo channels.
    output: [f32; BLOCK_SIZE],
}

impl Engine {
    const fn new() -> Self {
        Self {
            kick: VoicePool::new(Kick::new()),
            snare: VoicePool::new(Snare::new()),
            hihat: VoicePool::new(HiHat::new()),
            transport: Transport::new(),
            click: Click::new(),
            metronome_on: true,
            output: [0.0; BLOCK_SIZE],
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.kick.set_sample_rate(sample_rate);
        self.snare.set_sample_rate(sample_rate);
        self.hihat.set_sample_rate(sample_rate);
        self.transport.set_sample_rate(sample_rate);
        self.click.set_sample_rate(sample_rate);
    }

    /// Called for every step that starts. The step grid (#6) will trigger drums here.
    fn on_step(&mut self, step: u32) {
        if self.metronome_on && step.is_multiple_of(STEPS_PER_BEAT) {
            self.click.trigger(step == 0);
        }
    }

    fn trigger(&mut self, drum: Drum) {
        match drum {
            Drum::Kick => self.kick.trigger(),
            Drum::Snare => self.snare.trigger(),
            Drum::HiHat => self.hihat.trigger(),
        }
    }

    fn render(&mut self) {
        for index in 0..BLOCK_SIZE {
            // The clock runs per sample, so a step can start anywhere inside the block.
            if let Some(step) = self.transport.tick() {
                self.on_step(step);
            }
            let mix = self.kick.next_sample()
                + self.snare.next_sample()
                + self.hihat.next_sample()
                + self.click.next_sample();
            self.output[index] = (mix * MASTER_GAIN).clamp(-1.0, 1.0);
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

/// Start playback from step 0 (does nothing if already playing).
#[unsafe(no_mangle)]
pub extern "C" fn play() {
    engine().transport.play();
}

/// Stop playback and go back to step 0.
#[unsafe(no_mangle)]
pub extern "C" fn stop() {
    engine().transport.stop();
}

/// Set the tempo in BPM. Returns 1 if accepted, 0 if outside 40–300 (then nothing changes).
#[unsafe(no_mangle)]
pub extern "C" fn set_tempo(bpm: f32) -> u32 {
    u32::from(engine().transport.set_tempo(bpm))
}

/// Metronome on (any non-zero value) or off (0).
#[unsafe(no_mangle)]
pub extern "C" fn set_metronome(on: u32) {
    engine().metronome_on = on != 0;
}

/// The step currently playing (0–15), or -1 when stopped.
#[unsafe(no_mangle)]
pub extern "C" fn current_step() -> i32 {
    engine()
        .transport
        .current_step()
        .map_or(-1, |step| step as i32)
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
    fn metronome_clicks_on_each_beat_while_playing() {
        // 120 BPM at 48 kHz: one beat = 24000 samples.
        let mut engine = ready_engine();
        engine.transport.play();
        let out = render_blocks(&mut engine, 24_000 * 2 / BLOCK_SIZE + 2);
        let loud_near = |at: usize| out[at..at + 200].iter().any(|s| s.abs() > 0.05);
        assert!(loud_near(0), "no click on beat 1");
        assert!(loud_near(24_000), "no click on beat 2");
        assert!(loud_near(48_000), "no click on beat 3");
        assert!(
            out[2_000..23_900].iter().all(|&s| s == 0.0),
            "sound between beats"
        );
    }

    #[test]
    fn metronome_off_is_silent_while_playing() {
        let mut engine = ready_engine();
        engine.metronome_on = false;
        engine.transport.play();
        assert!(render_blocks(&mut engine, 400).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn stopped_transport_makes_no_clicks() {
        let mut engine = ready_engine();
        assert!(render_blocks(&mut engine, 400).iter().all(|&s| s == 0.0));
        assert_eq!(engine.transport.current_step(), None);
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
