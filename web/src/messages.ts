// Messages sent between the main thread and the AudioWorklet over its MessagePort.
// Shared by both sides so they agree on the shape.

/** Drum numbers understood by the Rust `trigger(drum)` export. Keep in sync with `Drum` in engine/src/lib.rs. */
export const DRUM = {
  kick: 0,
  snare: 1,
  hihat: 2,
} as const;

export type DrumId = (typeof DRUM)[keyof typeof DRUM];

/** Main thread → worklet. */
export type ToWorklet =
  | { type: "load"; module: WebAssembly.Module }
  | { type: "trigger"; drum: DrumId };

/** Worklet → main thread. */
export type FromWorklet = { type: "ready" } | { type: "error"; message: string };

/** Name the processor is registered under. */
export const PROCESSOR_NAME = "fever-engine";
