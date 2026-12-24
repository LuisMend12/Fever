# Fever

An open-source digital audio workstation (DAW) that runs in the browser. Fever uses a pattern-based workflow: build beats and melodies in patterns, then arrange them into songs. All of its instruments and effects are written from scratch, so it needs no third-party plugins.

> **Status:** early planning. Nothing is playable yet. Follow progress in the [issues](https://github.com/LuisMend12/Fever/issues).

## Planned features

- **Instruments:** guitar and drums to start, each available as a synthesizer (sound generated in code) and as a sample player (recorded audio)
- **Live playing:** computer keyboard and on-screen pads
- **Transport:** play, stop, tempo, and a sample-accurate clock
- **Step sequencer:** a grid for building beats quickly
- **Piano roll:** a note editor for melodies and chords
- **Playlist:** arrange patterns into a full song
- **Mixer and effects:** per-instrument channels with built-in effects
- **Save / load:** keep projects and open them later

## Roadmap

Features are built in this order. The first goal is a playable beat, so the drums, clock and step sequencer come before the guitar ([#12](https://github.com/LuisMend12/Fever/issues/12)).

| Step | Feature | Issue | Status |
|---|---|---|---|
| 0 | Decide build tooling and first sound | [#1](https://github.com/LuisMend12/Fever/issues/1) | Done |
| 1 | Project scaffold + first sound (kick) | [#2](https://github.com/LuisMend12/Fever/issues/2) | Done |
| 2 | Drums: voice pool, snare, hi-hat | [#4](https://github.com/LuisMend12/Fever/issues/4) | Done |
| 3 | Transport and clock | [#5](https://github.com/LuisMend12/Fever/issues/5) | Done |
| 4 | Step sequencer, which gives the **first beat** | [#6](https://github.com/LuisMend12/Fever/issues/6) | Done |
| 5 | Guitar + sample-based instruments | [#4](https://github.com/LuisMend12/Fever/issues/4), [#3](https://github.com/LuisMend12/Fever/issues/3) | |
| 6 | Piano roll | [#7](https://github.com/LuisMend12/Fever/issues/7) | |
| 7 | Playlist / arrangement | [#8](https://github.com/LuisMend12/Fever/issues/8) | |
| 8 | Mixer and effects | [#9](https://github.com/LuisMend12/Fever/issues/9) | |
| 9 | Save / load projects | [#10](https://github.com/LuisMend12/Fever/issues/10) | |

## Architecture (planned)

```
 Browser
 ┌──────────────────────────────┐        ┌───────────────────────────────┐
 │ Main thread                  │        │ AudioWorklet (audio thread)   │
 │ UI: TypeScript + Solid       │ ─────► │ Audio engine: Rust → WASM     │
 │ keys, pads, editors          │ ◄───── │ instruments, effects, mixing  │
 └──────────────────────────────┘        └───────────────┬───────────────┘
                                                         ▼
                                                      speakers
```

- **Audio engine:** Rust compiled to WebAssembly, running inside a Web Audio `AudioWorklet`. The browser asks it for a small block of audio (128 samples by default) every few milliseconds, so it has to be fast and predictable.
- **UI:** TypeScript with [Solid](https://www.solidjs.com/), running on the main thread. It sends commands such as "play this note" to the engine.

- **Bundler:** [Parcel](https://parceljs.org/), which can bundle the AudioWorklet directly
- **WASM build:** plain `cargo build --target wasm32-unknown-unknown` with hand-written `extern "C"` exports (no `wasm-bindgen`)
- **Backend:** none for now. One will be added if a feature needs it.

Decided in [#1](https://github.com/LuisMend12/Fever/issues/1). Still open: where the sequencer clock lives and who owns project state ([#5](https://github.com/LuisMend12/Fever/issues/5)).

## Getting started

Right now Fever is a three-piece synthesized drum kit:

| Drum | Key | Pad |
|---|---|---|
| Kick | **Space** | Kick |
| Snare | **S** | Snare |
| Hi-hat | **H** | Hi-hat |

Hits overlap naturally (up to 8 at once per drum).

The transport bar has **Play/Stop**, a **BPM** field (40–300), a **metronome** toggle, and 16 dots that show the playing step.

Below it is the **step grid**: one row per drum, 16 steps per bar. Click a cell (or focus it and press **Enter** or **Space**) to turn it on or off, then press **Play** to loop the beat. You can edit cells before audio starts or while it plays. A cell turned on for the step that is playing right now sounds the next time around.

Each on cell has a **velocity** (how hard it hits, 1–127, shown as a fill from the bottom). A click turns a cell on at 100. **Drag up or down** on an on cell to change it, or focus it and press **Arrow Up/Down** (±8). Loudness follows a curve, `(velocity / 127)²`, so 64 is about a quarter of full volume. Keys and pads always play at full strength.

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable), plus the WebAssembly target:
  ```sh
  rustup target add wasm32-unknown-unknown
  ```
  On Windows without Visual Studio Build Tools, install the GNU host toolchain
  (`rustup-init --default-host x86_64-pc-windows-gnu`) so `cargo test` can link.
- [Node.js](https://nodejs.org/) 20 or newer
- A modern browser (tested in Chrome)

### Run it

```sh
npm install
npm run dev      # builds the Rust engine, then serves the app at http://localhost:1234
```

The first key press or pad click starts audio. Browsers don't allow sound before a user gesture.

### Other commands

| Command | What it does |
|---|---|
| `npm run build` | Production build into `dist/` |
| `npm test` | Rust unit tests for the engine |
| `npm run typecheck` | TypeScript type check |
| `npm run build:engine` | Rebuild only the `.wasm` engine |

`npm run dev` builds the engine once at startup. After changing Rust code, run `npm run build:engine` in another terminal, then reload the page.

### Project layout

```
engine/            Rust audio engine (compiled to WebAssembly)
  src/lib.rs       exports (init, trigger, play, stop, set_tempo, set_metronome, set_cell,
                   current_step, render, output_ptr, block_size), drum ids, mixing
  src/pattern.rs   engine's copy of the step grid (3 drums x 16 steps, velocity 0-127) + loudness curve
  src/transport.rs sample-accurate step clock (play/stop/tempo, 16 steps per bar)
  src/click.rs     metronome click
  src/voice.rs     Voice trait + generic VoicePool (8 voices, steal oldest with a short fade)
  src/dsp.rs       shared helpers: decay coefficient, sample-rate check, noise
  src/kick.rs      kick drum voice + tests
  src/snare.rs     snare voice + tests
  src/hihat.rs     closed hi-hat voice + tests
web/
  index.html
  src/audio.ts     creates the AudioContext, compiles the .wasm, loads the worklet
  src/worklet/     AudioWorkletProcessor that runs the engine on the audio thread
  src/messages.ts  message types + DRUM ids shared by the UI and the worklet
  src/pattern.ts   the UI's pattern of velocities (owned by the UI, immutable updates)
  src/App.tsx      Solid UI: drum pads + Space/S/H keys, wires the transport
  src/components/TransportBar.tsx   Play/Stop, BPM, metronome, step dots
  src/components/StepGrid.tsx       the 3 x 16 step-sequencer grid (click, drag for velocity)
```

## Contributing

1. Pick an open [issue](https://github.com/LuisMend12/Fever/issues), or open one to discuss a new idea.
2. Create a branch from `main`.
3. Add a line to [CHANGELOG.md](CHANGELOG.md) under **Unreleased** describing what changed, linked to the issue.
4. Open a pull request that references the issue (for example `Closes #4`).

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `chore:` ...).

## Samples and licensing

The code is licensed under [MIT](LICENSE). Audio samples in this repo keep their own licenses:

- Only commit samples that are **CC0** (public domain), or **CC-BY** with credit given.
- Do **not** commit CC-BY-NC, CC-BY-ND, or commercial "royalty-free" packs. They don't allow redistribution here.
- Record each sample's source URL, author, and license next to the files.

## License

[MIT](LICENSE)
