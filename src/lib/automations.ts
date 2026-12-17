import type { Automation, Config, Trigger } from "../types";

export function newAutomation(): Automation {
  return {
    id: crypto.randomUUID(),
    name: "Nueva automatización",
    enabled: true,
    trigger: { type: "manual" },
    actions: [],
  };
}

export function cloneAutomation(automation: Automation): Automation {
  return structuredClone(automation);
}

export function sameAutomation(first: Automation, second: Automation): boolean {
  return JSON.stringify(first) === JSON.stringify(second);
}

export function configWithDraft(
  saved: Config,
  draft: Automation,
): Config {
  const exists = saved.automations.some((item) => item.id === draft.id);
  const automations = exists
    ? saved.automations.map((item) => (item.id === draft.id ? draft : item))
    : [...saved.automations, draft];
  return { ...saved, automations };
}

export function configWithout(saved: Config, automationId: string): Config {
  return {
    ...saved,
    automations: saved.automations.filter((item) => item.id !== automationId),
  };
}

export function describeTrigger(trigger: Trigger): string {
  switch (trigger.type) {
    case "hotkey":
      return trigger.combo || "Sin atajo";
    case "textExpansion":
      return trigger.keyword ? `«${trigger.keyword}»` : "Sin palabra clave";
    case "manual":
      return "Manual";
  }
}

export function triggerIcon(trigger: Trigger): "keyboard" | "text" | "hand" {
  switch (trigger.type) {
    case "hotkey":
      return "keyboard";
    case "textExpansion":
      return "text";
    case "manual":
      return "hand";
  }
}
