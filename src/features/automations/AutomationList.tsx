import { Icon } from "../../components/icons";
import { Switch } from "../../components/Switch";
import { describeTrigger, triggerIcon } from "../../lib/automations";
import type { Automation } from "../../types";

interface AutomationListProps {
  automations: Automation[];
  selectedId: string | null;
  runningId: string | null;
  hotkeyErrors: Record<string, string>;
  onSelect: (id: string) => void;
  onToggle: (id: string, enabled: boolean) => void;
}

export function AutomationList({
  automations,
  selectedId,
  runningId,
  hotkeyErrors,
  onSelect,
  onToggle,
}: AutomationListProps) {
  if (automations.length === 0) {
    return (
      <div className="list-empty">
        <p>Ninguna todavía.</p>
        <span>Tocá + para crear tu primera automatización.</span>
      </div>
    );
  }

  return (
    <ul className="automation-list">
      {automations.map((automation) => {
        const selected = automation.id === selectedId;
        const running = automation.id === runningId;
        const keyError = hotkeyErrors[automation.id];
        return (
          <li key={automation.id}>
            <div className={`automation-row ${selected ? "is-selected" : ""}`}>
              <button
                type="button"
                className="automation-main"
                onClick={() => onSelect(automation.id)}
              >
                <span
                  className={`automation-tile ${automation.enabled ? "" : "is-off"} ${running ? "is-running" : ""}`}
                >
                  <Icon name={running ? "bolt" : triggerIcon(automation.trigger)} size={17} />
                </span>
                <span className="automation-text">
                  <strong>{automation.name.trim() || "(sin nombre)"}</strong>
                  <span className="automation-sub">
                    {describeTrigger(automation.trigger)}
                    {keyError ? (
                      <span className="mini-warn" title={keyError}>
                        <Icon name="alert" size={13} /> atajo ocupado
                      </span>
                    ) : null}
                  </span>
                </span>
              </button>
              <Switch
                checked={automation.enabled}
                label={automation.enabled ? "Desactivar automatización" : "Activar automatización"}
                onChange={(enabled) => onToggle(automation.id, enabled)}
              />
            </div>
          </li>
        );
      })}
    </ul>
  );
}
