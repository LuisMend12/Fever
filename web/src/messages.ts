// Messages sent between the main thread and the AudioWorklet over its MessagePort.
// Shared by both sides so they agree on the shape.

/** Drum numbers understood by the Rust `trigger(drum)` export. Keep in sync with `Drum` in engine/src/lib.rs. */
export const DRUM = {
  kick: 0,
  snare: 1,
  hihat: 2,
} as const;

export type DrumId = (typeof DRUM)[keyof typeof DRUM];

/** Tempo limits and default. Keep in sync with engine/src/transport.rs. */
export const MIN_BPM = 40;
export const MAX_BPM = 300;
export const DEFAULT_BPM = 120;
export const STEPS_PER_BAR = 16;
export const STEPS_PER_BEAT = 4;

/** Main thread → worklet. */
export type ToWorklet =
  | { type: "load"; module: WebAssembly.Module }
  | { type: "trigger"; drum: DrumId }
  | { type: "play" }
  | { type: "stop" }
  | { type: "tempo"; bpm: number }
  | { type: "metronome"; on: boolean }
  /** One step-grid cell changed (sent live, even while playing). */
  | { type: "cell"; drum: DrumId; step: number; on: boolean };

/** Worklet → main thread. `step` is the playing step (0–15), or -1 when stopped. */
export type FromWorklet =
  | { type: "ready" }
  | { type: "error"; message: string }
  | { type: "step"; step: number };

/** Name the processor is registered under. */
export const PROCESSOR_NAME = "fever-engine";
