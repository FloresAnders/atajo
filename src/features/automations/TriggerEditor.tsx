import { useState } from "react";
import { Icon } from "../../components/icons";
import type { Trigger } from "../../types";
import { TRIGGERS } from "./actionCatalog";
import { HotkeyRecorder } from "./HotkeyRecorder";
import { issueFor, type FieldIssues } from "./issues";

interface TriggerEditorProps {
  trigger: Trigger;
  fields: FieldIssues;
  hotkeyError?: string;
  replacementPreview: string;
  onChange: (trigger: Trigger) => void;
}

function defaultTrigger(type: Trigger["type"]): Trigger {
  switch (type) {
    case "hotkey":
      return { type: "hotkey", combo: "" };
    case "textExpansion":
      return { type: "textExpansion", keyword: "" };
    case "manual":
      return { type: "manual" };
  }
}

export function TriggerEditor({
  trigger,
  fields,
  hotkeyError,
  replacementPreview,
  onChange,
}: TriggerEditorProps) {
  const [listening, setListening] = useState(false);
  const comboError = issueFor(fields, "trigger.combo");
  const keywordError = issueFor(fields, "trigger.keyword");

  return (
    <div className="trigger-editor">
      <div className="segmented" role="tablist" aria-label="Tipo de disparador">
        {TRIGGERS.map((meta) => {
          const active = meta.type === trigger.type;
          return (
            <button
              key={meta.type}
              type="button"
              role="tab"
              aria-selected={active}
              className={`segment ${active ? "is-active" : ""}`}
              onClick={() => {
                if (!active) {
                  onChange(defaultTrigger(meta.type));
                }
              }}
            >
              <span className="segment-icon">
                <Icon name={meta.icon} size={20} />
              </span>
              <span className="segment-text">
                <strong>{meta.label}</strong>
                <span>{meta.description}</span>
              </span>
            </button>
          );
        })}
      </div>

      <div className="trigger-body">
        {trigger.type === "hotkey" ? (
          <>
            <HotkeyRecorder
              value={trigger.combo}
              invalid={Boolean(comboError) && !listening}
              onChange={(combo) => onChange({ type: "hotkey", combo })}
              onRecordingChange={setListening}
            />
            <p className="hint">
              Funciona aunque Atajo esté minimizado. Evitá la tecla Windows: el sistema la reserva para sus propios atajos.
            </p>
            {comboError && !listening ? <p className="field-error">{comboError}</p> : null}
            {hotkeyError && !comboError ? (
              <p className="field-error field-warn">
                <Icon name="alert" size={15} /> {hotkeyError}
              </p>
            ) : null}
          </>
        ) : null}

        {trigger.type === "textExpansion" ? (
          <>
            <label className="field">
              <span className="field-label">Palabra clave</span>
              <div className={`input-wrap ${keywordError ? "has-error" : ""}`}>
                <span className="input-prefix">escribí</span>
                <input
                  className="input input-mono"
                  value={trigger.keyword}
                  placeholder="gracias"
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) =>
                    onChange({ type: "textExpansion", keyword: event.target.value })
                  }
                />
              </div>
            </label>
            {keywordError ? <p className="field-error">{keywordError}</p> : null}
            <div className="expansion-preview">
              <span className="preview-label">Escribís</span>
              <kbd className={`chip ${trigger.keyword ? "" : "chip-empty"}`}>
                {trigger.keyword || "palabra"}
              </kbd>
              <kbd className="chip chip-key">Espacio</kbd>
              <span className="preview-arrow">→</span>
              <span className="preview-label">Sale</span>
              <span className={`preview-text ${replacementPreview ? "" : "is-empty"}`}>
                {replacementPreview || "el texto de tu primera acción «Escribir texto»"}
              </span>
            </div>
            <p className="hint">
              Se dispara con espacio, Enter o Tab. Usá palabras distintivas: la comparación no distingue mayúsculas.
            </p>
          </>
        ) : null}

        {trigger.type === "manual" ? (
          <div className="manual-card">
            <span className="manual-icon">
              <Icon name="hand" size={22} />
            </span>
            <div>
              <strong>Se ejecuta cuando vos querés</strong>
              <p>
                Tocá «Probar» en esta tarjeta para correrla. Si después le asignás un atajo o una palabra clave, también arranca sola.
              </p>
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
