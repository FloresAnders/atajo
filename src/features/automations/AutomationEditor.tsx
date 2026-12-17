import { Icon } from "../../components/icons";
import { Switch } from "../../components/Switch";
import type { Action, Automation, Issue, Script, Trigger } from "../../types";
import { ACTIONS } from "./actionCatalog";
import { ActionEditor } from "./ActionEditor";
import { groupIssues, issueFor, automationIssues } from "./issues";
import { TriggerEditor } from "./TriggerEditor";

interface AutomationEditorProps {
  draft: Automation;
  isNew: boolean;
  issues: Issue[];
  scripts: Script[];
  onOpenScripts: () => void;
  hotkeyError?: string;
  dirty: boolean;
  canRun: boolean;
  runHint: string;
  saving: boolean;
  onChange: (next: Automation) => void;
  onSave: () => void;
  onDiscard: () => void;
  onDelete: () => void;
  onRun: () => void;
}

function replacementPreview(actions: Action[]): string {
  const first = actions.find((action) => action.type === "typeText");
  if (!first || !first.text) {
    return "";
  }
  const singleLine = first.text.replace(/\s+/g, " ").trim();
  return singleLine.length > 70 ? `${singleLine.slice(0, 68)}…` : singleLine;
}

export function AutomationEditor({
  draft,
  isNew,
  issues,
  scripts,
  onOpenScripts,
  hotkeyError,
  dirty,
  canRun,
  runHint,
  saving,
  onChange,
  onSave,
  onDiscard,
  onDelete,
  onRun,
}: AutomationEditorProps) {
  const ownIssues = automationIssues(issues, draft.id);
  const fields = groupIssues(ownIssues);
  const nameError = issueFor(fields, "name");
  const actionsError = issueFor(fields, "actions");

  const setTrigger = (trigger: Trigger) => onChange({ ...draft, trigger });
  const setAction = (index: number, action: Action) =>
    onChange({
      ...draft,
      actions: draft.actions.map((item, position) => (position === index ? action : item)),
    });
  const addAction = (action: Action) => onChange({ ...draft, actions: [...draft.actions, action] });
  const removeAction = (index: number) =>
    onChange({ ...draft, actions: draft.actions.filter((_, position) => position !== index) });
  const moveAction = (index: number, direction: -1 | 1) => {
    const target = index + direction;
    if (target < 0 || target >= draft.actions.length) {
      return;
    }
    const actions = [...draft.actions];
    [actions[index], actions[target]] = [actions[target], actions[index]];
    onChange({ ...draft, actions });
  };

  return (
    <div className="editor">
      <header className="editor-head">
        <div className="editor-title">
          <input
            className={`title-input ${nameError ? "has-error" : ""}`}
            value={draft.name}
            aria-label="Nombre de la automatización"
            placeholder="Nombre de la automatización"
            maxLength={80}
            spellCheck={false}
            onChange={(event) => onChange({ ...draft, name: event.target.value })}
          />
          {nameError ? <p className="field-error">{nameError}</p> : null}
          <div className="editor-meta">
            <span className={`badge ${draft.enabled ? "badge-on" : "badge-off"}`}>
              <span className="badge-dot" />
              {draft.enabled ? "Activa" : "Desactivada"}
            </span>
            <span className="meta-text">
              {isNew ? "Sin guardar" : dirty ? "Cambios sin guardar" : "Todo guardado"}
            </span>
          </div>
        </div>
        <div className="editor-tools">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onRun}
            disabled={!canRun}
            title={runHint}
          >
            <Icon name="play" size={15} />
            Probar
          </button>
          <div className="enable-toggle" title="Activar o desactivar sin borrar">
            <span>{draft.enabled ? "Activa" : "Inactiva"}</span>
            <Switch
              checked={draft.enabled}
              label="Activar automatización"
              onChange={(enabled) => onChange({ ...draft, enabled })}
            />
          </div>
          <button
            type="button"
            className="btn-icon btn-icon-danger"
            onClick={onDelete}
            title="Eliminar automatización"
            aria-label="Eliminar automatización"
          >
            <Icon name="trash" size={17} />
          </button>
        </div>
      </header>

      <section className="section">
        <div className="section-head">
          <div>
            <h2>Disparador</h2>
            <p>¿Qué hace que esta automatización arranque?</p>
          </div>
        </div>
        <TriggerEditor
          trigger={draft.trigger}
          fields={fields}
          hotkeyError={hotkeyError}
          replacementPreview={replacementPreview(draft.actions)}
          onChange={setTrigger}
        />
      </section>

      <section className="section">
        <div className="section-head">
          <div>
            <h2>Acciones</h2>
            <p>Se ejecutan en orden, de arriba abajo.</p>
          </div>
          <span className="count-pill">
            {draft.actions.length} {draft.actions.length === 1 ? "paso" : "pasos"}
          </span>
        </div>

        {draft.actions.length === 0 ? (
          <div className="empty-actions">
            <span className="empty-actions-icon">
              <Icon name="bolt" size={20} />
            </span>
            <div>
              <strong>Todavía no hay pasos</strong>
              <p>Elegí una acción de abajo para empezar a armar la secuencia.</p>
            </div>
          </div>
        ) : (
          <div className="action-list">
            {draft.actions.map((action, index) => (
              <ActionEditor
                key={index}
                action={action}
                index={index}
                total={draft.actions.length}
                fields={fields}
                scripts={scripts}
                onOpenScripts={onOpenScripts}
                onChange={(next) => setAction(index, next)}
                onMove={(direction) => moveAction(index, direction)}
                onRemove={() => removeAction(index)}
              />
            ))}
          </div>
        )}
        {actionsError ? <p className="field-error">{actionsError}</p> : null}

        <div className="palette-head">
          <span className="eyebrow">Agregar acción</span>
          <span className="palette-line" />
        </div>
        <div className="palette">
          {ACTIONS.map((meta) => (
            <button
              key={meta.type}
              type="button"
              className="palette-item"
              onClick={() => addAction(meta.create())}
            >
              <span className="palette-icon">
                <Icon name={meta.icon} size={18} />
              </span>
              <span className="palette-label">
                <strong>{meta.label}</strong>
                <span>{meta.description}</span>
              </span>
              <span className="palette-plus">
                <Icon name="plus" size={15} />
              </span>
            </button>
          ))}
        </div>
      </section>

      {dirty ? (
        <div className="savebar">
          <div className="savebar-info">
            <span className="savebar-dot" />
            <span>
              {ownIssues.length > 0
                ? "Hay campos por corregir antes de guardar"
                : "Cambios sin guardar"}
            </span>
            <span className="savebar-keys">Ctrl+S</span>
          </div>
          <div className="savebar-actions">
            <button type="button" className="btn btn-ghost" onClick={onDiscard} disabled={saving}>
              Descartar
            </button>
            <button type="button" className="btn btn-primary" onClick={onSave} disabled={saving}>
              <Icon name="check" size={16} />
              {saving ? "Guardando…" : "Guardar"}
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
