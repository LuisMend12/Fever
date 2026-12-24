import { For } from "solid-js";
import { MAX_VELOCITY, STEPS_PER_BAR, STEPS_PER_BEAT, type DrumId } from "../messages";
import type { Pattern } from "../pattern";

interface StepGridRow {
  drum: DrumId;
  label: string;
}

interface StepGridProps {
  rows: readonly StepGridRow[];
  /** pattern[drum][step] is a velocity: 0 = off, 1–127 = on. */
  pattern: Pattern;
  /** Playing step (0–15), or -1 when stopped. */
  currentStep: number;
  /** Click: turn a cell off, or on at the default velocity. */
  onToggle: (drum: DrumId, step: number) => void;
  /** Drag or arrow keys on an on cell. */
  onVelocityChange: (drum: DrumId, step: number, velocity: number) => void;
}

const STEP_INDEXES = Array.from({ length: STEPS_PER_BAR }, (_, index) => index);
/** Pixels the pointer must move before a press counts as a drag (so clicks still work). */
const DRAG_THRESHOLD_PX = 4;
/** Velocity change per pixel dragged. */
const VELOCITY_PER_PX = 1;
/** Velocity change per Arrow Up/Down press. */
const VELOCITY_KEY_STEP = 8;
/** Dragging or arrow keys never go below this, so they can't turn a cell off by accident. */
const MIN_ON_VELOCITY = 1;

interface Drag {
  pointerId: number;
  drum: DrumId;
  step: number;
  startY: number;
  startVelocity: number;
  moved: boolean;
}

const clampOn = (velocity: number) =>
  Math.min(MAX_VELOCITY, Math.max(MIN_ON_VELOCITY, Math.round(velocity)));

/**
 * One row of 16 cells per drum. Click toggles a cell; drag up/down (or Arrow Up/Down) on an
 * on cell sets its velocity, shown as a fill from the bottom. The playing column is highlighted.
 */
export function StepGrid(props: StepGridProps) {
  /** Only one drag at a time; extra pointers (a second finger) are ignored while it lasts. */
  let drag: Drag | null = null;
  /** The cell whose next click comes from a finished drag, so that click doesn't also toggle it. */
  let ignoreClickOn: { drum: DrumId; step: number } | null = null;

  const velocityOf = (drum: DrumId, step: number) => props.pattern[drum][step];

  const startDrag = (event: PointerEvent, drum: DrumId, step: number) => {
    if (drag) {
      return; // Already dragging with another pointer.
    }
    ignoreClickOn = null;
    const velocity = velocityOf(drum, step);
    if (event.button !== 0 || velocity === 0) {
      return; // Only on cells can be dragged; off cells just toggle on click.
    }
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag = { pointerId: event.pointerId, drum, step, startY: event.clientY, startVelocity: velocity, moved: false };
  };

  const moveDrag = (event: PointerEvent) => {
    if (!drag || event.pointerId !== drag.pointerId) {
      return;
    }
    const upPx = drag.startY - event.clientY; // Up = louder.
    if (!drag.moved && Math.abs(upPx) < DRAG_THRESHOLD_PX) {
      return;
    }
    drag.moved = true;
    props.onVelocityChange(drag.drum, drag.step, clampOn(drag.startVelocity + upPx * VELOCITY_PER_PX));
  };

  const endDrag = (event: PointerEvent) => {
    if (!drag || event.pointerId !== drag.pointerId) {
      return;
    }
    // pointerup is followed by a click on the same cell; a cancelled pointer gets no click.
    ignoreClickOn =
      event.type === "pointerup" && drag.moved ? { drum: drag.drum, step: drag.step } : null;
    drag = null;
  };

  const click = (drum: DrumId, step: number) => {
    const fromDrag = ignoreClickOn?.drum === drum && ignoreClickOn.step === step;
    ignoreClickOn = null;
    if (!fromDrag) {
      props.onToggle(drum, step);
    }
  };

  const keyDown = (event: KeyboardEvent, drum: DrumId, step: number) => {
    const direction = event.key === "ArrowUp" ? 1 : event.key === "ArrowDown" ? -1 : 0;
    const velocity = velocityOf(drum, step);
    if (direction === 0 || velocity === 0) {
      return;
    }
    event.preventDefault(); // Don't scroll the page.
    props.onVelocityChange(drum, step, clampOn(velocity + direction * VELOCITY_KEY_STEP));
  };

  const cellLabel = (label: string, step: number, velocity: number) =>
    `${label} step ${step + 1}, ${velocity > 0 ? `velocity ${velocity}` : "off"}`;

  return (
    <section class="step-grid" aria-label="Step sequencer">
      <For each={props.rows}>
        {(row) => (
          <div class="grid-row" role="group" aria-label={row.label}>
            <span class="grid-label">{row.label}</span>
            <For each={STEP_INDEXES}>
              {(step) => {
                const velocity = () => velocityOf(row.drum, step);
                return (
                  // onClick (not pointerdown like the pads): editing isn't timing-critical, and
                  // click also fires for Enter/Space on a focused cell and skips cancelled presses.
                  <button
                    type="button"
                    class="cell"
                    classList={{
                      on: velocity() > 0,
                      current: props.currentStep === step,
                      "beat-start": step % STEPS_PER_BEAT === 0,
                    }}
                    style={{ "--velocity": String(velocity() / MAX_VELOCITY) }}
                    aria-pressed={velocity() > 0}
                    aria-label={cellLabel(row.label, step, velocity())}
                    title={cellLabel(row.label, step, velocity())}
                    onClick={() => click(row.drum, step)}
                    onPointerDown={(event) => startDrag(event, row.drum, step)}
                    onPointerMove={moveDrag}
                    onPointerUp={endDrag}
                    onPointerCancel={endDrag}
                    onKeyDown={(event) => keyDown(event, row.drum, step)}
                  />
                );
              }}
            </For>
          </div>
        )}
      </For>
    </section>
  );
}
