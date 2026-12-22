import { For } from "solid-js";
import { MAX_BPM, MIN_BPM, STEPS_PER_BAR, STEPS_PER_BEAT } from "../messages";

interface TransportBarProps {
  playing: boolean;
  bpm: number;
  metronome: boolean;
  /** Playing step (0–15), or -1 when stopped. */
  currentStep: number;
  onTogglePlay: () => void;
  onBpmChange: (bpm: number) => void;
  onMetronomeChange: (on: boolean) => void;
}

const STEP_INDEXES = Array.from({ length: STEPS_PER_BAR }, (_, index) => index);

/** Play/Stop, tempo, metronome, and a row of 16 dots showing the playing step. */
export function TransportBar(props: TransportBarProps) {
  const commitBpm = (input: HTMLInputElement) => {
    const value = Number(input.value);
    if (Number.isFinite(value) && value >= MIN_BPM && value <= MAX_BPM) {
      props.onBpmChange(Math.round(value));
    } else {
      input.value = String(props.bpm); // Put the last valid tempo back.
    }
  };

  return (
    <section class="transport" aria-label="Transport">
      <button
        type="button"
        class="play"
        classList={{ playing: props.playing }}
        onClick={() => props.onTogglePlay()}
      >
        {props.playing ? "Stop" : "Play"}
      </button>

      <label class="bpm">
        <input
          type="number"
          min={MIN_BPM}
          max={MAX_BPM}
          step="1"
          value={props.bpm}
          onChange={(event) => commitBpm(event.currentTarget)}
          aria-label={`Tempo in BPM (${MIN_BPM}–${MAX_BPM})`}
        />
        BPM
      </label>

      <label class="metronome">
        <input
          type="checkbox"
          checked={props.metronome}
          onChange={(event) => props.onMetronomeChange(event.currentTarget.checked)}
        />
        Metronome
      </label>

      <ol class="steps" aria-label="Playing step">
        <For each={STEP_INDEXES}>
          {(index) => (
            <li
              class="step"
              classList={{
                current: props.currentStep === index,
                "beat-start": index % STEPS_PER_BEAT === 0,
              }}
              aria-current={props.currentStep === index ? "step" : undefined}
            />
          )}
        </For>
      </ol>
    </section>
  );
}
