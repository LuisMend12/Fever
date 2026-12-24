import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { startAudioEngine, type AudioEngine } from "./audio";
import { StepGrid } from "./components/StepGrid";
import { TransportBar } from "./components/TransportBar";
import { DEFAULT_BPM, DEFAULT_VELOCITY, DRUM, type DrumId } from "./messages";
import { clampVelocity, emptyPattern, onCells, withCell } from "./pattern";

type Status = "idle" | "starting" | "ready" | "error";

interface PadSpec {
  drum: DrumId;
  label: string;
  /** `KeyboardEvent.code` that plays this pad. */
  keyCode: string;
  keyLabel: string;
}

const PADS: readonly PadSpec[] = [
  { drum: DRUM.kick, label: "Kick", keyCode: "Space", keyLabel: "Space" },
  { drum: DRUM.snare, label: "Snare", keyCode: "KeyS", keyLabel: "S" },
  { drum: DRUM.hihat, label: "Hi-hat", keyCode: "KeyH", keyLabel: "H" },
];

const FLASH_MS = 120;

export function App() {
  const [status, setStatus] = createSignal<Status>("idle");
  const [errorMessage, setErrorMessage] = createSignal("");
  const [litPads, setLitPads] = createSignal<ReadonlySet<DrumId>>(new Set());
  const [playing, setPlaying] = createSignal(false);
  const [bpm, setBpm] = createSignal(DEFAULT_BPM);
  const [metronome, setMetronome] = createSignal(true);
  const [currentStep, setCurrentStep] = createSignal(-1);
  /** The UI owns the pattern; the engine gets a copy, one changed cell at a time. */
  const [pattern, setPattern] = createSignal(emptyPattern());

  // Started on the first key press or click, then reused.
  let engine: Promise<AudioEngine> | null = null;
  /** Runs `action` once the engine is ready. Errors are already shown by getEngine. */
  const withEngine = (action: (started: AudioEngine) => void) => {
    getEngine().then(action, () => {});
  };

  const getEngine = (): Promise<AudioEngine> => {
    if (!engine) {
      setStatus("starting");
      engine = startAudioEngine().then(
        (started) => {
          // Send settings the user may have changed before audio started.
          started.setTempo(bpm());
          started.setMetronome(metronome());
          for (const { drum, step, velocity } of onCells(pattern())) {
            started.setCell(drum, step, velocity);
          }
          started.onStep(setCurrentStep);
          setStatus("ready");
          return started;
        },
        (error: unknown) => {
          engine = null; // Let the next press try again.
          setErrorMessage(error instanceof Error ? error.message : String(error));
          setStatus("error");
          throw error;
        },
      );
    }
    return engine;
  };

  const flashTimers = new Map<DrumId, number>();
  const flashPad = (drum: DrumId) => {
    setLitPads((lit) => new Set(lit).add(drum));
    clearTimeout(flashTimers.get(drum));
    flashTimers.set(
      drum,
      window.setTimeout(() => {
        setLitPads((lit) => {
          const next = new Set(lit);
          next.delete(drum);
          return next;
        });
      }, FLASH_MS),
    );
  };

  const play = (drum: DrumId) => {
    flashPad(drum);
    withEngine((started) => started.trigger(drum));
  };

  const togglePlay = () => {
    const shouldPlay = !playing();
    setPlaying(shouldPlay);
    getEngine().then(
      (started) => (shouldPlay ? started.play() : started.stop()),
      () => setPlaying(false), // Startup failed, so nothing is playing.
    );
  };

  const changeBpm = (next: number) => {
    setBpm(next);
    engine?.then((started) => started.setTempo(next), () => {});
  };

  const changeMetronome = (on: boolean) => {
    setMetronome(on);
    engine?.then((started) => started.setMetronome(on), () => {});
  };

  /** Sets one cell in the UI pattern and sends it to the engine, if it actually changed. */
  const setCellVelocity = (drum: DrumId, step: number, velocity: number) => {
    const next = clampVelocity(velocity);
    if (pattern()[drum][step] === next) {
      return; // Dragging sends a message only when the value changes.
    }
    setPattern((current) => withCell(current, drum, step, next));
    // Before audio starts there is no engine yet; startup sends every on cell.
    engine?.then((started) => started.setCell(drum, step, next), () => {});
  };

  /** Click: off ↔ on at the default velocity. */
  const toggleCell = (drum: DrumId, step: number) => {
    setCellVelocity(drum, step, pattern()[drum][step] > 0 ? 0 : DEFAULT_VELOCITY);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // Leave browser shortcuts like Ctrl+S alone, and ignore key auto-repeat.
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) {
      return;
    }
    // A focused grid cell or form field uses Space/S/H itself (toggle, checkbox, typing).
    if (event.target instanceof Element && event.target.closest(".cell, input")) {
      return;
    }
    const pad = PADS.find((p) => p.keyCode === event.code);
    if (!pad) {
      return;
    }
    event.preventDefault(); // Stop Space from scrolling the page.
    play(pad.drum);
  };

  onMount(() => window.addEventListener("keydown", onKeyDown));
  onCleanup(() => {
    window.removeEventListener("keydown", onKeyDown);
    flashTimers.forEach((timer) => clearTimeout(timer));
  });

  return (
    <main class="app">
      <header>
        <h1>Fever</h1>
        <p class="status" data-status={status()}>
          {statusText(status())}
        </p>
      </header>

      <TransportBar
        playing={playing()}
        bpm={bpm()}
        metronome={metronome()}
        currentStep={currentStep()}
        onTogglePlay={togglePlay}
        onBpmChange={changeBpm}
        onMetronomeChange={changeMetronome}
      />

      <StepGrid
        rows={PADS}
        pattern={pattern()}
        currentStep={currentStep()}
        onToggle={toggleCell}
        onVelocityChange={setCellVelocity}
      />

      <section class="pads" aria-label="Drum pads">
        <For each={PADS}>
          {(pad) => (
            // pointerdown instead of click: drums should sound on press, not on release.
            <button
              type="button"
              class="pad"
              classList={{ hit: litPads().has(pad.drum) }}
              onPointerDown={() => play(pad.drum)}
              aria-label={`${pad.label} (${pad.keyLabel})`}
            >
              {pad.label}
              <span class="key">{pad.keyLabel}</span>
            </button>
          )}
        </For>
      </section>

      <Show when={status() === "error"}>
        <p class="error" role="alert">
          {errorMessage()}
        </p>
      </Show>
    </main>
  );
}

function statusText(status: Status): string {
  switch (status) {
    case "idle":
      return "Press Space, S or H (or click a pad) to start audio";
    case "starting":
      return "Starting audio…";
    case "ready":
      return "Audio on";
    case "error":
      return "Audio failed to start";
  }
}
