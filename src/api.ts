import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  CaptureResponse,
  Config,
  PredictionEvent,
  SaveOutcome,
  Script,
  Snapshot,
  SpellReviewEvent,
  ValidationReport,
} from "./types";

export function getSnapshot(): Promise<Snapshot> {
  return invoke<Snapshot>("get_snapshot");
}

export function validateConfig(config: Config): Promise<ValidationReport> {
  return invoke<ValidationReport>("validate_config", { config });
}

export function saveConfig(config: Config): Promise<SaveOutcome> {
  return invoke<SaveOutcome>("save_config", { config });
}

export function saveScripts(scripts: Script[]): Promise<SaveOutcome> {
  return invoke<SaveOutcome>("save_scripts", { scripts });
}

export function captureHotkey(): Promise<CaptureResponse> {
  return invoke<CaptureResponse>("capture_hotkey");
}

export function cancelCapture(): Promise<void> {
  return invoke<void>("cancel_capture");
}

export function setAutomationEnabled(
  id: string,
  enabled: boolean,
): Promise<SaveOutcome> {
  return invoke<SaveOutcome>("set_automation_enabled", { id, enabled });
}

export function runAutomation(id: string): Promise<void> {
  return invoke<void>("run_automation", { id });
}

export function resolveSpellReview(
  id: number,
  choices: (string | null)[] | null,
): Promise<void> {
  return invoke<void>("resolve_spell_review", { id, choices });
}

export function onSpellReview(
  handler: (review: SpellReviewEvent) => void,
): Promise<UnlistenFn> {
  return listen<SpellReviewEvent>("spell-review", (event) => handler(event.payload));
}

export function resolvePrediction(id: number, choice: string | null): Promise<void> {
  return invoke<void>("resolve_prediction", { id, choice });
}

export function onPrediction(
  handler: (prediction: PredictionEvent) => void,
): Promise<UnlistenFn> {
  return listen<PredictionEvent>("prediction-choice", (event) => handler(event.payload));
}

export function setPaused(paused: boolean): Promise<Snapshot> {
  return invoke<Snapshot>("set_paused", { paused });
}

export function setAutostart(enabled: boolean): Promise<Snapshot> {
  return invoke<Snapshot>("set_autostart", { enabled });
}

export function onSnapshot(
  handler: (snapshot: Snapshot) => void,
): Promise<UnlistenFn> {
  return listen<Snapshot>("snapshot", (event) => handler(event.payload));
}
