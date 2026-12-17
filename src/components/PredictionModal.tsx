import { useEffect, useState } from "react";
import { Icon } from "./icons";

interface PredictionModalProps {
  prefix: string;
  options: string[];
  onCancel: () => void;
  onApply: (choice: string) => void;
}

export function PredictionModal({ prefix, options, onCancel, onApply }: PredictionModalProps) {
  const [selected, setSelected] = useState(0);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onCancel]);

  const current = options[selected] ?? options[0] ?? "";

  return (
    <div className="modal-backdrop">
      <div className="modal" role="dialog" aria-modal="true" aria-label="Predecir palabra">
        <header className="modal-head">
          <span className="modal-icon">
            <Icon name="spellcheck" size={19} />
          </span>
          <div>
            <h2>Predecir palabra</h2>
            <p>
              Elegí cómo completar <strong>«{prefix}»</strong>. Si cancelás, el texto queda igual.
            </p>
          </div>
        </header>
        <div className="modal-options" role="listbox" aria-label="Palabras posibles">
          {options.map((option, index) => (
            <button
              key={option}
              type="button"
              role="option"
              aria-selected={index === selected}
              className={`predict-option ${index === selected ? "is-selected" : ""}`}
              onClick={() => setSelected(index)}
              onDoubleClick={() => onApply(option)}
            >
              <span className="predict-radio" />
              <span className="predict-word">{option}</span>
            </button>
          ))}
        </div>
        <footer className="modal-foot">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            Cancelar
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!current}
            onClick={() => onApply(current)}
          >
            <Icon name="check" size={16} />
            Aplicar
          </button>
        </footer>
      </div>
    </div>
  );
}
