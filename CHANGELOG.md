# Changelog

All notable changes to Fever are recorded here, newest first.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Each entry links to the issue it belongs to. Decisions and their reasons live in the linked issues.

## [Unreleased]

### Added — velocity per step ([#18](https://github.com/LuisMend12/Fever/issues/18))
- Each step-grid cell is a **MIDI-style velocity**: 0 = off, 1–127 = on at that strength. A click turns a cell on at **100**. **Drag up/down** on an on cell (about 1 per pixel) or press **Arrow Up/Down** (±8) to change it. The level shows as a fill from the bottom, and the cell's label says the number.
- **Loudness curve** `(velocity / 127)²` (`velocity_gain` in `engine/src/pattern.rs`), so 64 is about a quarter of full amplitude, which sounds closer to "half" than a straight line would.
- `VoicePool::trigger(gain)` scales each voice by its own hit gain. A stolen voice keeps its gain while it fades out. The drum voices themselves didn't change.
- `set_cell(drum, step, velocity)` and the `cell` message now carry a velocity instead of on/off. Values above 127 are rejected. Keys and pads still play at full strength.
- Codex review fixes: a cancelled drag no longer swallows the next click (suppression is tied to the dragged cell, set only on a real pointerup); a second finger is ignored while dragging; the worklet only passes whole numbers to `set_cell` (WASM would turn NaN into 0 and change the wrong cell).
- 51 Rust tests, including velocity 127 sounding sample-for-sample like a live hit and velocity 64 being exactly the curve's fraction of it.

### Added — step sequencer ([#6](https://github.com/LuisMend12/Fever/issues/6))
- **Step grid** (`web/src/components/StepGrid.tsx`): one row each for kick, snare and hi-hat, 16 steps per bar, with beat groups and the playing column highlighted. Click a cell, or focus it and press Enter or Space, to toggle it (the drum keys are ignored while a cell or input has focus). **This is Fever's first playable beat.**
- **The UI owns the pattern** (`web/src/pattern.ts`, immutable updates). The engine keeps a copy (`engine/src/pattern.rs`) and fires each step's drums on the step's **exact sample** inside `on_step`.
- **Cell-by-cell updates, live:** each toggle sends one `cell` message (`{ drum, step, on }`) to the new `set_cell(drum, step, on)` export, which returns 1 if accepted and ignores out-of-range input. Cells set before audio starts are sent once at startup. A cell turned on for the step already playing sounds the next time around.
- Codex review fixes: cells toggle on click, so the keyboard works and a cancelled press does nothing; the `set_cell` test uses a local engine instead of the shared global.
- 45 Rust tests, including drum hits landing on step 3's exact sample (18000 at 120 BPM / 48 kHz, mid-block) and "next time around" for the playing step.

### Added — transport and clock ([#5](https://github.com/LuisMend12/Fever/issues/5))
- **Play / Stop button, BPM field (40–300, default 120), metronome toggle**, and a row of **16 step dots** that lights the playing step.
- **Sample-accurate clock in Rust** (`engine/src/transport.rs`), running inside the AudioWorklet. It counts samples in `f64`, 4 steps per beat and 16 steps per bar, looping. A step starts on its exact sample, even in the middle of a 128-sample block, and the leftover fraction carries over so it never drifts. Stop resets to step 0. Changing tempo keeps the position **as a fraction of the current step** (94% through stays 94% through), so even a jump from 40 to 300 BPM moves on smoothly instead of firing a burst of steps (found in Codex review).
- **Metronome click** (`engine/src/click.rs`): a short 1 kHz blip on every beat, 1.5 kHz on beat 1. On by default.
- New exports: `play()`, `stop()`, `set_tempo(bpm)` (returns 1 if accepted), `set_metronome(on)`, `current_step()` (−1 when stopped).
- New messages: `play`, `stop`, `tempo`, `metronome` to the worklet, and **`step`** back to the UI, sent only when the step changes.
- If audio fails to start, the Play button goes back to "Play" instead of showing "Stop".
- 37 Rust tests, including exact step positions (0, 6000, 12000… samples at 120 BPM / 48 kHz), no drift with fractional step lengths, and big tempo jumps in both directions.

### Added — drum kit and voices ([#4](https://github.com/LuisMend12/Fever/issues/4))
- **Snare** (key **S**) and **closed hi-hat** (key **H**), each with its own pad next to the kick (Space).
- **Shared voice pool** (`engine/src/voice.rs`). Every drum implements a `Voice` trait (`set_sample_rate`, `trigger`, `next_sample`, `is_active`), and a generic `VoicePool<V, 8>` gives each drum **8 overlapping voices**. When all 8 are busy, the **oldest voice is stolen** and faded out over ~3 ms instead of cut, so fast hits don't click.
- `engine/src/dsp.rs`: shared helpers (exponential decay coefficient, sample-rate check, xorshift white noise).
- Snare = 180 Hz tone + noise burst (0.25 s). Hi-hat = noise through a 7 kHz one-pole high-pass (0.08 s).
- 18 Rust tests: pool overlap, oldest-voice stealing, smooth fade on steal, the drum-number contract, and basic checks every drum must pass.

### Changed
- **Engine boundary:** `trigger_kick()` is replaced by **`trigger(drum)`**, with drum numbers `0` = kick, `1` = snare, `2` = hi-hat (`Drum` in `engine/src/lib.rs`, mirrored by `DRUM` in `web/src/messages.ts`). Unknown numbers are ignored.
- The trigger message is now `{ type: "trigger", drum }`.
- Drums are summed, scaled by a master gain of 0.6, and clamped to ±1.
- Retriggering the kick no longer clicks: hits overlap instead of restarting.
- Keyboard shortcuts with Ctrl, Alt or Cmd (for example Ctrl+S) no longer trigger drums.
- **Build order changed to "beat first"** ([#12](https://github.com/LuisMend12/Fever/issues/12)): drums → transport → step sequencer, then the guitar and samples.

### Added — first kick ([#2](https://github.com/LuisMend12/Fever/issues/2))
- **First sound: a synthesized kick drum** ([#2](https://github.com/LuisMend12/Fever/issues/2)).
  Press **Space** or click the **Kick** pad. The first press starts audio, since browsers require a user gesture.
- **Rust audio engine** in `engine/`, compiled with plain `cargo build --target wasm32-unknown-unknown` (no `wasm-bindgen`).
  - Exports over a numbers-only boundary: `init(sample_rate)`, `trigger_kick()`, `render()`, `output_ptr()`, `block_size()`.
  - The engine owns a fixed 128-sample output buffer. JS reads it through a `Float32Array` view at `output_ptr()`.
  - Kick sound: a sine wave sweeping from 150 Hz toward 50 Hz with an exponential volume decay, 0.4 s long. Mono, copied to both stereo channels.
  - 7 unit tests (`npm test`) covering silence before a trigger, sound after it, ±1 range, decay to silence, retrigger, and invalid sample rates.
- **AudioWorklet loading** (`web/src/audio.ts`, `web/src/worklet/processor.ts`). The main thread fetches and compiles the `.wasm` and posts the module to the worklet, which instantiates it and replies `ready`. Startup gives up after 5 s and shows an error.
- **UI** in Solid 1.9 + TypeScript (`web/src/App.tsx`) with a status line and the Kick pad.
- **Tooling:** Parcel 2 (with `packageExports` enabled so Solid's browser build is used), `babel-preset-solid` via `.babelrc`, `tsconfig.json`, and npm scripts `dev`, `build`, `test`, `typecheck`, `build:engine`.
- **Docs:** README sections for planned features, roadmap, architecture, getting started, project layout, contributing, and sample licensing.
- **Project tracking:** GitHub issues #1–#10 for decisions and each build step.

### Decided
- Stack, bundler, WASM build, first sound, and backend. See [#1](https://github.com/LuisMend12/Fever/issues/1) (closed).
- Solid **1.9** rather than 2.0, because Solid 2.0's compiler preset is still a release candidate.

### Known issues
- Many hits stacked at once can reach the ±1 clamp, which hard-clips. A proper limiter can come with the mixer ([#9](https://github.com/LuisMend12/Fever/issues/9)).
- The `AudioContext` is never closed (fine for now, since the app never unmounts).
- The worklet assumes the default 128-sample render block.

### Setup notes
- Windows without Visual Studio Build Tools: install Rust with the GNU host toolchain (`rustup-init --default-host x86_64-pc-windows-gnu`) so `cargo test` can link.
