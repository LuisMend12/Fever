//! Fever's audio engine.
//!
//! The JS ↔ Rust boundary is numbers only (no wasm-bindgen):
//! - `init(sample_rate)` once, after the AudioWorklet instantiates the module
//! - `trigger(drum)` when the UI sends a trigger message (see [`Drum`] for the numbers)
//! - `play()`, `stop()`, `set_tempo(bpm)`, `set_metronome(on)` for the transport
//! - `set_cell(drum, step, velocity)` when a step-grid cell changes (0 = off, 1–127 = on)
//! - `render()` on every `process()` call, which fills the output buffer
//! - `current_step()` after each render, so JS can show the playing step (-1 when stopped)
//! - `output_ptr()` once, so JS can view the buffer as a `Float32Array`

mod click;
mod dsp;
mod hihat;
mod kick;
mod pattern;
mod snare;
mod transport;
mod voice;

use std::cell::UnsafeCell;

use click::Click;
use hihat::HiHat;
use kick::Kick;
use pattern::{Pattern, velocity_gain};
use snare::Snare;
use transport::{STEPS_PER_BEAT, Transport};
use voice::VoicePool;

/// Samples per render call. Matches the Web Audio render quantum.
pub const BLOCK_SIZE: usize = 128;
/// Overlapping hits each drum can play before the oldest is stolen.
const VOICES_PER_DRUM: usize = 8;
/// Scales the summed drums down so stacked hits rarely reach the ±1 limit.
const MASTER_GAIN: f32 = 0.6;
/// Hit gain for live keys and pads, which can't sense how hard you press.
const FULL_GAIN: f32 = 1.0;

/// The drum numbers JS sends to `trigger`. Keep in sync with `DRUM` in web/src/messages.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drum {
    Kick = 0,
    Snare = 1,
    HiHat = 2,
}

impl Drum {
    pub const COUNT: usize = 3;
    pub const ALL: [Self; Self::COUNT] = [Self::Kick, Self::Snare, Self::HiHat];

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
    pattern: Pattern,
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
            pattern: Pattern::new(),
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

    /// Called on the exact sample each step starts: plays that step's drums and the click.
    fn on_step(&mut self, step: u32) {
        for drum in Drum::ALL {
            let velocity = self.pattern.velocity(drum, step);
            if velocity > 0 {
                self.trigger(drum, velocity_gain(velocity));
            }
        }
        if self.metronome_on && step.is_multiple_of(STEPS_PER_BEAT) {
            self.click.trigger(step == 0);
        }
    }

    /// Validates the raw numbers from JS, then sets one pattern cell.
    fn set_cell(&mut self, drum: u32, step: u32, velocity: u32) -> bool {
        Drum::from_id(drum).is_some_and(|drum| self.pattern.set(drum, step, velocity))
    }

    /// Play one hit at `gain` (0.0–1.0; see `velocity_gain`).
    fn trigger(&mut self, drum: Drum, gain: f32) {
        match drum {
            Drum::Kick => self.kick.trigger(gain),
            Drum::Snare => self.snare.trigger(gain),
            Drum::HiHat => self.hihat.trigger(gain),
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

/// Play one hit of a drum at full strength (keys and pads). Unknown drum numbers are ignored.
#[unsafe(no_mangle)]
pub extern "C" fn trigger(drum: u32) {
    if let Some(drum) = Drum::from_id(drum) {
        engine().trigger(drum, FULL_GAIN);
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

/// Set one step-grid cell's velocity: 0 = off, 1–127 = on at that strength. Returns 1 if
/// accepted, 0 if the drum, step or velocity is out of range (then nothing changes). Works
/// live while playing; a cell turned on for the step already playing sounds next time around.
#[unsafe(no_mangle)]
pub extern "C" fn set_cell(drum: u32, step: u32, velocity: u32) -> u32 {
    u32::from(engine().set_cell(drum, step, velocity))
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
            engine.trigger(drum, FULL_GAIN);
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

    /// Playing with no metronome, so only pattern hits make sound.
    fn playing_engine_without_click() -> Engine {
        let mut engine = ready_engine();
        engine.metronome_on = false;
        engine.transport.play();
        engine
    }

    /// Checks that a hit starts at sample `at`: silence before it, sound right after.
    /// The kick's sine starts at phase 0, so its very first sample is 0.0 and the first
    /// non-zero sample is `at + 1`.
    fn assert_hit_starts_at(out: &[f32], at: usize, label: &str) {
        assert!(
            out[..at].iter().all(|&s| s == 0.0),
            "{label}: sound before {at}"
        );
        let first = out.iter().position(|s| s.abs() > 1e-4);
        assert!(
            matches!(first, Some(i) if i == at || i == at + 1),
            "{label}: first sound at {first:?}, expected {at}"
        );
    }

    #[test]
    fn pattern_cells_fire_on_their_exact_step_sample() {
        // 120 BPM at 48 kHz: 6000 samples per step. Step 3 starts at sample 18000,
        // which is in the middle of a 128-sample block.
        for drum in Drum::ALL {
            let mut engine = playing_engine_without_click();
            assert!(engine.pattern.set(drum, 3, 127));
            let out = render_blocks(&mut engine, 20_000 / BLOCK_SIZE);
            assert_hit_starts_at(&out, 18_000, &format!("{drum:?}"));
        }
    }

    #[test]
    fn empty_pattern_is_silent_while_playing() {
        let mut engine = playing_engine_without_click();
        assert!(render_blocks(&mut engine, 400).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn cell_turned_off_stops_playing() {
        let mut engine = playing_engine_without_click();
        engine.pattern.set(Drum::Kick, 1, 100);
        engine.pattern.set(Drum::Kick, 1, 0);
        assert!(render_blocks(&mut engine, 400).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn cell_set_for_the_playing_step_sounds_next_time_around() {
        let mut engine = playing_engine_without_click();
        render_blocks(&mut engine, 1); // step 0 has started
        assert!(engine.pattern.set(Drum::Kick, 0, 100));
        // The rest of this bar stays silent...
        let bar = 6000 * 16;
        let rest = render_blocks(&mut engine, bar / BLOCK_SIZE - 1);
        assert!(
            rest.iter().all(|&s| s == 0.0),
            "fired late in the same pass"
        );
        // ...and the kick lands on step 0 of the next bar (sample 96000).
        let next = render_blocks(&mut engine, 2);
        assert_hit_starts_at(&next, 0, "next bar");
    }

    /// Output of `drum` on step 0 at `velocity`, versus a live full-strength hit at sample 0.
    fn step_hit_and_live_hit(drum: Drum, velocity: u32) -> (Vec<f32>, Vec<f32>) {
        let mut stepped = playing_engine_without_click();
        assert!(stepped.pattern.set(drum, 0, velocity));
        let mut live = ready_engine();
        live.trigger(drum, FULL_GAIN);
        (
            render_blocks(&mut stepped, 40),
            render_blocks(&mut live, 40),
        )
    }

    #[test]
    fn velocity_127_sounds_exactly_like_a_live_hit() {
        for drum in Drum::ALL {
            let (stepped, live) = step_hit_and_live_hit(drum, 127);
            assert_eq!(stepped, live, "{drum:?}");
        }
    }

    #[test]
    fn lower_velocity_scales_the_hit_by_the_curve() {
        for drum in Drum::ALL {
            let (stepped, live) = step_hit_and_live_hit(drum, 64);
            let gain = velocity_gain(64);
            for (index, (&soft, &full)) in stepped.iter().zip(&live).enumerate() {
                assert!(
                    (soft - full * gain).abs() < 1e-6,
                    "{drum:?} sample {index}: {soft} vs {}",
                    full * gain
                );
            }
            assert!(
                peak_of(&stepped) < peak_of(&live) * 0.3,
                "{drum:?} not quieter"
            );
        }
    }

    fn peak_of(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    #[test]
    fn set_cell_validates_raw_input() {
        // Uses a local engine, not the global one, because tests run on parallel threads.
        let mut engine = ready_engine();
        assert!(engine.set_cell(2, 15, 90));
        assert_eq!(engine.pattern.velocity(Drum::HiHat, 15), 90);
        assert!(engine.set_cell(2, 15, 0));
        assert!(!engine.set_cell(3, 0, 100), "unknown drum");
        assert!(!engine.set_cell(0, 16, 100), "step out of range");
        assert!(!engine.set_cell(0, 0, 128), "velocity out of range");
        assert_eq!(engine.pattern, Pattern::new());
    }

    #[test]
    fn many_stacked_hits_stay_within_unit_range() {
        let mut engine = ready_engine();
        for _ in 0..VOICES_PER_DRUM * 2 {
            engine.trigger(Drum::Kick, FULL_GAIN);
            engine.trigger(Drum::Snare, FULL_GAIN);
            engine.trigger(Drum::HiHat, FULL_GAIN);
        }
        let out = render_blocks(&mut engine, 40);
        assert!(out.iter().all(|s| s.abs() <= 1.0));
    }
}
