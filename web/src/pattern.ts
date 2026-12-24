// The step-sequencer pattern as the UI owns it: pattern[drum][step] is true when that drum
// plays on that step. Updates return a new pattern instead of changing the old one.

import { DRUM, STEPS_PER_BAR, type DrumId } from "./messages";

export type Pattern = readonly (readonly boolean[])[];

const DRUM_COUNT = Object.keys(DRUM).length;

export function emptyPattern(): Pattern {
  return Array.from({ length: DRUM_COUNT }, () => Array<boolean>(STEPS_PER_BAR).fill(false));
}

/** A copy of `pattern` with one cell set. */
export function withCell(pattern: Pattern, drum: DrumId, step: number, on: boolean): Pattern {
  return pattern.map((row, rowDrum) =>
    rowDrum === drum ? row.map((cell, cellStep) => (cellStep === step ? on : cell)) : row,
  );
}

/** Every cell that is on, e.g. to send the whole pattern once when the engine starts. */
export function onCells(pattern: Pattern): { drum: DrumId; step: number }[] {
  return pattern.flatMap((row, drum) =>
    row.flatMap((on, step) => (on ? [{ drum: drum as DrumId, step }] : [])),
  );
}
