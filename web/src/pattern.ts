// The step-sequencer pattern as the UI owns it: pattern[drum][step] is a MIDI-style velocity
// (0 = off, 1–127 = on at that strength). Updates return a new pattern instead of changing
// the old one.

import { DRUM, MAX_VELOCITY, STEPS_PER_BAR, type DrumId } from "./messages";

export type Pattern = readonly (readonly number[])[];

const DRUM_COUNT = Object.keys(DRUM).length;

export function emptyPattern(): Pattern {
  return Array.from({ length: DRUM_COUNT }, () => Array<number>(STEPS_PER_BAR).fill(0));
}

/** Rounds and limits a velocity to 0–127. */
export function clampVelocity(velocity: number): number {
  if (!Number.isFinite(velocity)) {
    return 0;
  }
  return Math.min(MAX_VELOCITY, Math.max(0, Math.round(velocity)));
}

/** A copy of `pattern` with one cell set to `velocity` (0 turns it off). */
export function withCell(pattern: Pattern, drum: DrumId, step: number, velocity: number): Pattern {
  const value = clampVelocity(velocity);
  return pattern.map((row, rowDrum) =>
    rowDrum === drum ? row.map((cell, cellStep) => (cellStep === step ? value : cell)) : row,
  );
}

/** Every cell that is on, e.g. to send the whole pattern once when the engine starts. */
export function onCells(pattern: Pattern): { drum: DrumId; step: number; velocity: number }[] {
  return pattern.flatMap((row, drum) =>
    row.flatMap((velocity, step) =>
      velocity > 0 ? [{ drum: drum as DrumId, step, velocity }] : [],
    ),
  );
}
