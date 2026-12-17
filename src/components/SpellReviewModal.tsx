import { useEffect, useState } from "react";
import type { SpellIssueView } from "../types";
import { Icon } from "./icons";

interface SpellReviewModalProps {
  issues: SpellIssueView[];
  onCancel: () => void;
  onApply: (choices: (string | null)[]) => void;
}

export function SpellReviewModal({ issues, onCancel, onApply }: SpellReviewModalProps) {
  const [choices, setChoices] = useState<(string | null)[]>(() => issues.map(() => null));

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

  const choose = (index: number, value: string) => {
    setChoices((current) =>
      current.map((item, position) =>
        position === index ? (value === "" ? null : value) : item,
      ),
    );
  };

  return (
    <div className="modal-backdrop">
      <div className="modal" role="dialog" aria-modal="true" aria-label="Revisar ortografía">
        <header className="modal-head">
          <span className="modal-icon">
            <Icon name="spellcheck" size={19} />
          </span>
          <div>
            <h2>Revisar ortografía</h2>
            <p>
              {issues.length === 1
                ? "Encontré 1 palabra dudosa. Elegí una sugerencia o dejala como está."
                : `Encontré ${issues.length} palabras dudosas. Elegí una sugerencia o dejalas como están.`}
            </p>
          </div>
        </header>
        <div className="modal-list">
          {issues.map((issue, index) => (
            <div key={`${issue.word}-${index}`} className="modal-row">
              <span className="modal-word">{issue.word}</span>
              <div className="select-wrap modal-select">
                <select
                  className="select"
                  value={choices[index] ?? ""}
                  aria-label={`Sugerencia para «${issue.word}»`}
                  onChange={(event) => choose(index, event.target.value)}
                >
                  <option value="">Dejarla como está</option>
                  {issue.suggestions.map((suggestion) => (
                    <option key={suggestion} value={suggestion}>
                      {suggestion}
                    </option>
                  ))}
                </select>
                <span className="select-chevron">
                  <Icon name="arrowDown" size={14} />
                </span>
              </div>
            </div>
          ))}
        </div>
        <footer className="modal-foot">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            Cancelar
          </button>
          <button type="button" className="btn btn-primary" onClick={() => onApply(choices)}>
            <Icon name="check" size={16} />
            Aplicar cambios
          </button>
        </footer>
      </div>
    </div>
  );
}
