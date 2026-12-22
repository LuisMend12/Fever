import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { startAudioEngine, type AudioEngine } from "./audio";
import { DRUM, type DrumId } from "./messages";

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

  // Started on the first key press or pad click, then reused.
  let engine: Promise<AudioEngine> | null = null;

  const getEngine = (): Promise<AudioEngine> => {
    if (!engine) {
      setStatus("starting");
      engine = startAudioEngine().then(
        (started) => {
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
    // A failure is already shown in the UI by getEngine.
    getEngine().then((started) => started.trigger(drum), () => {});
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // Leave browser shortcuts like Ctrl+S alone, and ignore key auto-repeat.
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) {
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
