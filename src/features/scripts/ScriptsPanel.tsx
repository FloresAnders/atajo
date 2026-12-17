import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/icons";
import type { Script } from "../../types";
import { EXAMPLE_SCRIPT_CODE, EXAMPLE_SCRIPT_NAME } from "./template";

interface ScriptsPanelProps {
  scripts: Script[];
  onSave: (scripts: Script[]) => Promise<{ saved: boolean }>;
}

function newScript(overrides: Partial<Script> = {}): Script {
  return {
    id: crypto.randomUUID(),
    name: "Nuevo script",
    code: "",
    ...overrides,
  };
}

function sameScripts(first: Script[], second: Script[]): boolean {
  return JSON.stringify(first) === JSON.stringify(second);
}

function downloadScript(script: Script) {
  const blob = new Blob([script.code], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `${(script.name.trim() || "script").replace(/[\\/:*?"<>|]/g, "_")}.rhai`;
  link.click();
  URL.revokeObjectURL(url);
}

export function ScriptsPanel({ scripts, onSave }: ScriptsPanelProps) {
  const [draft, setDraft] = useState<Script[]>(scripts);
  const [selectedId, setSelectedId] = useState<string | null>(scripts[0]?.id ?? null);
  const [saving, setSaving] = useState(false);
  const previous = useRef<Script[]>(scripts);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setDraft((current) => (sameScripts(current, previous.current) ? scripts : current));
    previous.current = scripts;
  }, [scripts]);

  const dirty = !sameScripts(draft, scripts);
  const selected = draft.find((script) => script.id === selectedId) ?? draft[0] ?? null;

  const addScript = (script: Script) => {
    setDraft((list) => [...list, script]);
    setSelectedId(script.id);
  };

  const updateSelected = (patch: Partial<Script>) => {
    if (!selected) {
      return;
    }
    setDraft((list) => list.map((script) => (script.id === selected.id ? { ...script, ...patch } : script)));
  };

  const duplicateSelected = () => {
    if (!selected) {
      return;
    }
    addScript(
      newScript({
        name: `${selected.name.trim() || "Script"} (copia)`,
        code: selected.code,
      }),
    );
  };

  const removeSelected = () => {
    if (!selected) {
      return;
    }
    const name = selected.name.trim() || "sin nombre";
    if (!window.confirm(`¿Eliminar el script «${name}»? No se puede deshacer.`)) {
      return;
    }
    setDraft((list) => list.filter((script) => script.id !== selected.id));
    setSelectedId(null);
  };

  const importFile = (file: File) => {
    file.text().then((code) => {
      addScript(newScript({ name: file.name.replace(/\.(rhai|txt)$/i, ""), code }));
    });
  };

  const handleSave = async () => {
    if (saving || !dirty) {
      return;
    }
    setSaving(true);
    await onSave(draft);
    setSaving(false);
  };

  const handleDiscard = () => {
    setDraft(scripts);
    setSelectedId(scripts[0]?.id ?? null);
  };

  return (
    <div className="scripts">
      <header className="scripts-head">
        <div>
          <h2>Scripts</h2>
          <p>Automatizá con Rhai. Se guardan junto con tu configuración de Atajo.</p>
        </div>
        <div className="scripts-head-actions">
          {dirty ? <span className="meta-text">Cambios sin guardar</span> : null}
          <button type="button" className="btn btn-ghost" onClick={handleDiscard} disabled={!dirty || saving}>
            Descartar
          </button>
          <button type="button" className="btn btn-primary" onClick={() => void handleSave()} disabled={!dirty || saving}>
            <Icon name="check" size={16} />
            {saving ? "Guardando…" : "Guardar"}
          </button>
        </div>
      </header>

      <div className="scripts-toolbar">
        <button type="button" className="btn btn-secondary" onClick={() => addScript(newScript())}>
          <Icon name="plus" size={15} />
          Nuevo
        </button>
        <button type="button" className="btn btn-secondary" onClick={() => fileInput.current?.click()}>
          <Icon name="app" size={15} />
          Importar .rhai
        </button>
        <button
          type="button"
          className="btn btn-secondary"
          onClick={() =>
            addScript(newScript({ name: EXAMPLE_SCRIPT_NAME, code: EXAMPLE_SCRIPT_CODE }))
          }
        >
          <Icon name="code" size={15} />
          Crear ejemplo
        </button>
        <input
          ref={fileInput}
          type="file"
          accept=".rhai,.txt"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) {
              importFile(file);
            }
            event.target.value = "";
          }}
        />
      </div>

      {draft.length === 0 || !selected ? (
        <div className="scripts-empty">
          <span className="script-row-icon">
            <Icon name="code" size={18} />
          </span>
          <strong>Todavía no hay scripts</strong>
          <p>Creá uno nuevo, importá un archivo .rhai o probá el ejemplo de MAYÚSCULAS.</p>
        </div>
      ) : (
        <div className="scripts-layout">
          <ul className="scripts-list">
            {draft.map((script) => (
              <li key={script.id}>
                <button
                  type="button"
                  className={`script-row ${script.id === selected.id ? "is-selected" : ""}`}
                  onClick={() => setSelectedId(script.id)}
                >
                  <span className="script-row-icon">
                    <Icon name="code" size={16} />
                  </span>
                  <span className="script-row-text">
                    <strong>{script.name.trim() || "(sin nombre)"}</strong>
                    <span>Rhai</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>

          <div className="script-editor">
            <label className="field">
              <span className="field-label">Nombre</span>
              <input
                className="input"
                value={selected.name}
                maxLength={80}
                spellCheck={false}
                onChange={(event) => updateSelected({ name: event.target.value })}
              />
            </label>
            <label className="field">
              <span className="field-label">Código Rhai</span>
              <textarea
                className="input textarea script-code"
                value={selected.code}
                spellCheck={false}
                placeholder={EXAMPLE_SCRIPT_CODE}
                onChange={(event) => updateSelected({ code: event.target.value })}
              />
              <span className="hint">
                Funciones: waitKeyUp, sendKeys, sendText, sleep, clipboardSave, clipboardRestore,
                clipboardSet, clipboardGet, clipboardWait, upper, lower, openUrl y runProgram. Límite:
                100 000 operaciones y 30 segundos por ejecución.
              </span>
            </label>
            <div className="script-actions">
              <button type="button" className="btn btn-secondary" onClick={duplicateSelected}>
                Duplicar
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => downloadScript(selected)}
              >
                Exportar .rhai
              </button>
              <button type="button" className="btn btn-secondary" onClick={removeSelected}>
                <Icon name="trash" size={15} />
                Eliminar
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
