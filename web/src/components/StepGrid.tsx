import { For } from "solid-js";
import { STEPS_PER_BAR, STEPS_PER_BEAT, type DrumId } from "../messages";
import type { Pattern } from "../pattern";

interface StepGridRow {
  drum: DrumId;
  label: string;
}

interface StepGridProps {
  rows: readonly StepGridRow[];
  pattern: Pattern;
  /** Playing step (0–15), or -1 when stopped. */
  currentStep: number;
  onToggle: (drum: DrumId, step: number) => void;
}

const STEP_INDEXES = Array.from({ length: STEPS_PER_BAR }, (_, index) => index);

/** One row of 16 toggle buttons per drum. The playing step's column is highlighted. */
export function StepGrid(props: StepGridProps) {
  return (
    <section class="step-grid" aria-label="Step sequencer">
      <For each={props.rows}>
        {(row) => (
          <div class="grid-row" role="group" aria-label={row.label}>
            <span class="grid-label">{row.label}</span>
            <For each={STEP_INDEXES}>
              {(step) => (
                // onClick (not pointerdown like the pads): editing isn't timing-critical, and
                // click also fires for Enter/Space on a focused cell and skips cancelled presses.
                <button
                  type="button"
                  class="cell"
                  classList={{
                    on: props.pattern[row.drum][step],
                    current: props.currentStep === step,
                    "beat-start": step % STEPS_PER_BEAT === 0,
                  }}
                  aria-pressed={props.pattern[row.drum][step]}
                  aria-label={`${row.label} step ${step + 1}`}
                  onClick={() => props.onToggle(row.drum, step)}
                />
              )}
            </For>
          </div>
        )}
      </For>
    </section>
  );
}
