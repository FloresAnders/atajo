import { Icon } from "../../components/icons";
import type { Action, ActionType, Script, SpellCheckMode, TextTransform } from "../../types";
import { ACTIONS, actionMeta } from "./actionCatalog";
import { issueFor, type FieldIssues } from "./issues";

interface ActionEditorProps {
  action: Action;
  index: number;
  total: number;
  fields: FieldIssues;
  scripts: Script[];
  onOpenScripts: () => void;
  onChange: (action: Action) => void;
  onMove: (direction: -1 | 1) => void;
  onRemove: () => void;
}

export function ActionEditor({
  action,
  index,
  total,
  fields,
  scripts,
  onOpenScripts,
  onChange,
  onMove,
  onRemove,
}: ActionEditorProps) {
  const meta = actionMeta(action.type);
  const field = (name: string) => issueFor(fields, `actions.${index}.${name}`);

  const changeType = (type: ActionType) => {
    if (type !== action.type) {
      onChange(actionMeta(type).create());
    }
  };

  return (
    <article className="action-card">
      <div className="action-rail">
        <span className="action-index">{index + 1}</span>
      </div>
      <div className="action-content">
        <header className="action-head">
          <span className="action-type-icon">
            <Icon name={meta.icon} size={18} />
          </span>
          <div className={`select-wrap ${field("type") ? "has-error" : ""}`}>
            <select
              className="select"
              value={action.type}
              aria-label={`Tipo de la acción ${index + 1}`}
              onChange={(event) => changeType(event.target.value as ActionType)}
            >
              {ACTIONS.map((option) => (
                <option key={option.type} value={option.type}>
                  {option.label}
                </option>
              ))}
            </select>
            <span className="select-chevron">
              <Icon name="arrowDown" size={14} />
            </span>
          </div>
          <div className="action-controls">
            <button
              type="button"
              className="btn-icon"
              title="Subir"
              aria-label="Subir acción"
              disabled={index === 0}
              onClick={() => onMove(-1)}
            >
              <Icon name="arrowUp" size={16} />
            </button>
            <button
              type="button"
              className="btn-icon"
              title="Bajar"
              aria-label="Bajar acción"
              disabled={index === total - 1}
              onClick={() => onMove(1)}
            >
              <Icon name="arrowDown" size={16} />
            </button>
            <button
              type="button"
              className="btn-icon btn-icon-danger"
              title="Quitar acción"
              aria-label="Quitar acción"
              onClick={onRemove}
            >
              <Icon name="trash" size={16} />
            </button>
          </div>
        </header>

        <div className="action-fields">
          {action.type === "typeText" ? (
            <label className="field">
              <span className="field-label">Texto a escribir</span>
              <textarea
                className={`input textarea ${field("text") ? "has-error" : ""}`}
                rows={3}
                value={action.text}
                placeholder="Hola, gracias por escribir."
                spellCheck={false}
                onChange={(event) => onChange({ ...action, text: event.target.value })}
              />
              {field("text") ? <span className="field-error">{field("text")}</span> : null}
              <span className="hint">Se escribe donde esté el cursor. Los saltos de línea se mandan como Enter.</span>
            </label>
          ) : null}

          {action.type === "sendKeys" ? (
            <label className="field">
              <span className="field-label">Teclas</span>
              <input
                className={`input input-mono ${field("keys") ? "has-error" : ""}`}
                value={action.keys}
                placeholder="Ctrl+C"
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => onChange({ ...action, keys: event.target.value })}
              />
              {field("keys") ? <span className="field-error">{field("keys")}</span> : null}
              <span className="hint">Una tecla (Enter, Tab, Esc…) o una combinación: Ctrl+S, Alt+F4, Ctrl+Shift+T.</span>
            </label>
          ) : null}

          {action.type === "runProgram" ? (
            <>
              <label className="field">
                <span className="field-label">Programa, archivo o carpeta</span>
                <input
                  className={`input input-mono ${field("program") ? "has-error" : ""}`}
                  value={action.program}
                  placeholder="notepad.exe"
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) => onChange({ ...action, program: event.target.value })}
                />
                {field("program") ? <span className="field-error">{field("program")}</span> : null}
              </label>
              <label className="field">
                <span className="field-label">Argumentos (opcional)</span>
                <input
                  className={`input input-mono ${field("args") ? "has-error" : ""}`}
                  value={action.args}
                  placeholder="C:\Users\vos\notas.txt"
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) => onChange({ ...action, args: event.target.value })}
                />
                <span className="hint">Se pasan tal cual al programa. Podés usar comillas para rutas con espacios.</span>
              </label>
            </>
          ) : null}

          {action.type === "openUrl" ? (
            <label className="field">
              <span className="field-label">URL</span>
              <input
                className={`input input-mono ${field("url") ? "has-error" : ""}`}
                value={action.url}
                placeholder="https://ejemplo.com"
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => onChange({ ...action, url: event.target.value })}
              />
              {field("url") ? <span className="field-error">{field("url")}</span> : null}
              <span className="hint">Se abre en tu navegador predeterminado.</span>
            </label>
          ) : null}

          {action.type === "wait" ? (
            <label className="field">
              <span className="field-label">Milisegundos</span>
              <div className={`input-wrap input-suffix-wrap ${field("ms") ? "has-error" : ""}`}>
                <input
                  className="input input-mono"
                  type="number"
                  min={1}
                  step={50}
                  value={Number.isFinite(action.ms) ? action.ms : 0}
                  onChange={(event) =>
                    onChange({ ...action, ms: Math.trunc(Number(event.target.value)) || 0 })
                  }
                />
                <span className="input-suffix">ms</span>
              </div>
              {field("ms") ? <span className="field-error">{field("ms")}</span> : null}
              <span className="hint">1000 ms = 1 segundo. Útil para dar tiempo a que abra una app.</span>
            </label>
          ) : null}

          {action.type === "pasteText" ? (
            <label className="field">
              <span className="field-label">Texto para pegar</span>
              <textarea
                className={`input textarea ${field("text") ? "has-error" : ""}`}
                rows={3}
                value={action.text}
                placeholder="Tu firma de correo"
                spellCheck={false}
                onChange={(event) => onChange({ ...action, text: event.target.value })}
              />
              {field("text") ? <span className="field-error">{field("text")}</span> : null}
              <span className="hint">Reemplaza lo que tengas copiado y lo pega con Ctrl+V en la app activa.</span>
            </label>
          ) : null}

          {action.type === "transformSelection" ? (
            <label className="field">
              <span className="field-label">Modo</span>
              <div className={`select-wrap ${field("mode") ? "has-error" : ""}`}>
                <select
                  className="select"
                  value={action.mode}
                  aria-label="Modo de transformación"
                  onChange={(event) =>
                    onChange({ ...action, mode: event.target.value as TextTransform })
                  }
                >
                  <option value="upper">MAYÚSCULAS</option>
                  <option value="lower">minúsculas</option>
                </select>
                <span className="select-chevron">
                  <Icon name="arrowDown" size={14} />
                </span>
              </div>
              {field("mode") ? <span className="field-error">{field("mode")}</span> : null}
              <span className="hint">
                Copia el texto seleccionado, lo transforma y lo pega en su lugar. Después devuelve tu
                portapapeles como estaba.
              </span>
            </label>
          ) : null}

          {action.type === "spellCheck" ? (
            <label className="field">
              <span className="field-label">Modo</span>
              <div className={`select-wrap ${field("mode") ? "has-error" : ""}`}>
                <select
                  className="select"
                  value={action.mode}
                  aria-label="Modo del corrector ortográfico"
                  onChange={(event) =>
                    onChange({ ...action, mode: event.target.value as SpellCheckMode })
                  }
                >
                  <option value="auto">Corregir automáticamente</option>
                  <option value="review">Revisar sugerencias</option>
                  <option value="predict">Predecir palabras</option>
                </select>
                <span className="select-chevron">
                  <Icon name="arrowDown" size={14} />
                </span>
              </div>
              {field("mode") ? <span className="field-error">{field("mode")}</span> : null}
              <span className="hint">
                {action.mode === "review"
                  ? "Copia el texto seleccionado, te muestra las palabras dudosas con sugerencias y aplica lo que elijas. Al cancelar no cambia nada."
                  : action.mode === "predict"
                    ? "Copia lo seleccionado o la última palabra que estás escribiendo y la completa con la palabra más frecuente del diccionario español. Si hay varias opciones, te deja elegir. Conserva mayúsculas, acentos, puntuación y espacios, y devuelve tu portapapeles como estaba."
                    : "Copia el texto seleccionado, cambia cada palabra dudosa por la sugerencia más probable según frecuencia, contexto y ortografía, y conserva mayúsculas, acentos, puntuación y espacios. Después devuelve tu portapapeles como estaba."}
              </span>
            </label>
          ) : null}

          {action.type === "runScript" ? (
            <label className="field">
              <span className="field-label">Script</span>
              {scripts.length === 0 ? (
                <div className="hint">
                  Todavía no hay scripts guardados.{" "}
                  <button type="button" className="link-button" onClick={onOpenScripts}>
                    Creá o importá uno en Scripts
                  </button>
                  .
                </div>
              ) : (
                <>
                  <div className={`select-wrap ${field("scriptId") ? "has-error" : ""}`}>
                    <select
                      className="select"
                      value={action.scriptId}
                      aria-label="Script a ejecutar"
                      onChange={(event) => onChange({ ...action, scriptId: event.target.value })}
                    >
                      <option value="">Elegí un script…</option>
                      {scripts.map((script) => (
                        <option key={script.id} value={script.id}>
                          {script.name.trim() || "(sin nombre)"}
                        </option>
                      ))}
                    </select>
                    <span className="select-chevron">
                      <Icon name="arrowDown" size={14} />
                    </span>
                  </div>
                  {field("scriptId") ? (
                    <span className="field-error">{field("scriptId")}</span>
                  ) : null}
                  <span className="hint">
                    Ejecuta el código Rhai guardado.{" "}
                    <button type="button" className="link-button" onClick={onOpenScripts}>
                      Editar scripts
                    </button>
                  </span>
                </>
              )}
            </label>
          ) : null}
        </div>
      </div>
    </article>
  );
}
