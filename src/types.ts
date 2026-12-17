export type Trigger =
  | { type: "hotkey"; combo: string }
  | { type: "textExpansion"; keyword: string }
  | { type: "manual" };

export type TextTransform = "upper" | "lower";

export type SpellCheckMode = "auto" | "review" | "predict";

export type Action =
  | { type: "typeText"; text: string }
  | { type: "sendKeys"; keys: string }
  | { type: "runProgram"; program: string; args: string }
  | { type: "openUrl"; url: string }
  | { type: "wait"; ms: number }
  | { type: "pasteText"; text: string }
  | { type: "transformSelection"; mode: TextTransform }
  | { type: "spellCheck"; mode: SpellCheckMode }
  | { type: "runScript"; scriptId: string };

export interface Script {
  id: string;
  name: string;
  code: string;
}

export type TriggerType = Trigger["type"];
export type ActionType = Action["type"];

export interface Automation {
  id: string;
  name: string;
  enabled: boolean;
  trigger: Trigger;
  actions: Action[];
}

export interface Settings {
  launchAtStartup: boolean;
}

export interface Config {
  schemaVersion: number;
  settings: Settings;
  automations: Automation[];
  scripts: Script[];
}

export interface CaptureResponse {
  status: "ok" | "cancelled" | "unsupported" | "timeout" | "failed";
  combo: string | null;
  message: string | null;
}

export interface Issue {
  automationId: string | null;
  field: string;
  message: string;
}

export interface ValidationReport {
  issues: Issue[];
}

export type RunOutcome =
  | { kind: "ok" }
  | { kind: "cancelled" }
  | { kind: "notice"; message: string }
  | { kind: "failed"; message: string };

export interface SpellIssueView {
  word: string;
  suggestions: string[];
}

export interface SpellReviewEvent {
  id: number;
  issues: SpellIssueView[];
}

export interface PredictionEvent {
  id: number;
  prefix: string;
  options: string[];
}

export interface RunningInfo {
  automationId: string;
  name: string;
}

export interface RunSummary {
  automationId: string;
  name: string;
  outcome: RunOutcome;
}

export interface EngineStatus {
  paused: boolean;
  running: RunningInfo | null;
  lastRun: RunSummary | null;
}

export interface Snapshot {
  config: Config;
  status: EngineStatus;
  hotkeyErrors: Record<string, string>;
  startupWarning: string | null;
  dataPath: string;
}

export interface SaveOutcome {
  saved: boolean;
  issues: Issue[];
  snapshot: Snapshot;
}
