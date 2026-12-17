import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";

type ModifierId = "ctrl" | "alt" | "shift" | "win";

interface KeyItem {
  token: string;
  keywords?: string[];
}

const MODIFIERS: { id: ModifierId; label: string }[] = [
  { id: "ctrl", label: "Ctrl" },
  { id: "alt", label: "Alt" },
  { id: "shift", label: "Shift" },
  { id: "win", label: "Win" },
];

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("").map((letter) => ({ token: letter }));
const DIGITS = "0123456789".split("").map((digit) => ({ token: digit }));
const FUNCTIONS = Array.from({ length: 24 }, (_, index) => ({ token: `F${index + 1}` }));

const NAMED_KEYS: KeyItem[] = [
  { token: "Tab" },
  { token: "Space", keywords: ["espacio"] },
  { token: "Enter", keywords: ["return", "intro"] },
  { token: "Esc", keywords: ["escape"] },
  { token: "Backspace", keywords: ["borrar"] },
  { token: "Delete", keywords: ["del", "supr"] },
  { token: "Insert", keywords: ["ins"] },
  { token: "Home" },
  { token: "End", keywords: ["fin"] },
  { token: "PageUp", keywords: ["pgup"] },
  { token: "PageDown", keywords: ["pgdn"] },
  { token: "Up", keywords: ["arriba", "arrow"] },
  { token: "Down", keywords: ["abajo", "arrow"] },
  { token: "Left", keywords: ["izquierda", "arrow"] },
  { token: "Right", keywords: ["derecha", "arrow"] },
  { token: "Start Mail", keywords: ["mail", "correo", "launchmail"] },
  { token: "Start App 1", keywords: ["launchapp1", "app"] },
  { token: "Calculator", keywords: ["start app 2", "launchapp2", "calculadora"] },
  { token: "Browser Back", keywords: ["atras", "navegador"] },
  { token: "Browser Forward", keywords: ["adelante", "navegador"] },
  { token: "Browser Refresh", keywords: ["recargar", "navegador"] },
  { token: "Browser Stop", keywords: ["detener", "navegador"] },
  { token: "Browser Search", keywords: ["buscar", "navegador"] },
  { token: "Browser Favorites", keywords: ["favoritos", "navegador"] },
  { token: "Browser Home", keywords: ["inicio", "navegador"] },
  { token: "Play/Pause", keywords: ["media", "reproducir"] },
  { token: "Media Next", keywords: ["next", "siguiente"] },
  { token: "Media Previous", keywords: ["previous", "anterior"] },
  { token: "Media Stop", keywords: ["stop media", "detener"] },
  { token: "Mute", keywords: ["silencio", "volumen"] },
  { token: "Volume Down", keywords: ["volumen", "bajar"] },
  { token: "Volume Up", keywords: ["volumen", "subir"] },
];

const KEYS: KeyItem[] = [...NAMED_KEYS, ...FUNCTIONS, ...LETTERS, ...DIGITS];

function parseValue(value: string): { modifiers: ModifierId[]; key: string } {
  const modifiers = new Set<ModifierId>();
  let key = "";
  for (const raw of value.split("+")) {
    const part = raw.trim();
    if (!part) {
      continue;
    }
    const lower = part.toLowerCase();
    if (lower === "ctrl" || lower === "control") {
      modifiers.add("ctrl");
    } else if (lower === "alt") {
      modifiers.add("alt");
    } else if (lower === "shift") {
      modifiers.add("shift");
    } else if (lower === "win" || lower === "windows" || lower === "super" || lower === "meta") {
      modifiers.add("win");
    } else {
      key = part;
    }
  }
  return { modifiers: MODIFIERS.map((item) => item.id).filter((id) => modifiers.has(id)), key };
}

function compose(modifiers: ModifierId[], token: string): string {
  const labels = MODIFIERS.filter((item) => modifiers.includes(item.id)).map((item) => item.label);
  return [...labels, token].join("+");
}

function matches(item: KeyItem, query: string): boolean {
  if (!query) {
    return true;
  }
  const haystack = [item.token, ...(item.keywords ?? [])].join(" ").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.includes(word));
}

interface KeyPickerProps {
  value: string;
  onPick: (combo: string) => void;
  onClose: () => void;
}

export function KeyPicker({ value, onPick, onClose }: KeyPickerProps) {
  const initial = useMemo(() => parseValue(value), [value]);
  const [modifiers, setModifiers] = useState<ModifierId[]>(initial.modifiers);
  const [query, setQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);

  const filtered = useMemo(() => KEYS.filter((item) => matches(item, query)), [query]);
  const active = Math.min(highlight, Math.max(filtered.length - 1, 0));

  useEffect(() => {
    const node = listRef.current?.querySelector('[data-active="true"]');
    node?.scrollIntoView({ block: "nearest" });
  }, [active, query]);

  const toggleModifier = (id: ModifierId) => {
    setModifiers((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
  };

  const pick = (token: string) => {
    const ordered = MODIFIERS.map((item) => item.id).filter((id) => modifiers.includes(id));
    onPick(compose(ordered, token));
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setHighlight((current) => Math.min(current + 1, Math.max(filtered.length - 1, 0)));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setHighlight((current) => Math.max(current - 1, 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      const item = filtered[active];
      if (item) {
        pick(item.token);
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    }
  };

  return (
    <div className="key-picker" role="dialog" aria-label="Seleccionar tecla">
      <div className="key-picker-mods" aria-label="Modificadores">
        {MODIFIERS.map((item) => {
          const selected = modifiers.includes(item.id);
          return (
            <button
              key={item.id}
              type="button"
              className={`mod-chip ${selected ? "is-selected" : ""}`}
              aria-pressed={selected}
              onClick={() => toggleModifier(item.id)}
            >
              {item.label}
            </button>
          );
        })}
        <span className="key-picker-tip">
          {modifiers.length === 0 ? "Tecla sola" : compose(modifiers, "…")}
        </span>
      </div>
      <input
        className="input key-picker-search"
        value={query}
        autoFocus
        spellCheck={false}
        autoComplete="off"
        placeholder="Buscar teclas…"
        aria-label="Buscar teclas"
        onChange={(event) => {
          setQuery(event.target.value);
          setHighlight(0);
        }}
        onKeyDown={handleKeyDown}
      />
      <div className="key-picker-list" role="listbox" ref={listRef}>
        {filtered.length === 0 ? (
          <p className="key-picker-empty">No encontré esa tecla.</p>
        ) : (
          filtered.map((item, index) => {
            const isActive = index === active;
            const isCurrent = item.token.toLowerCase() === initial.key.toLowerCase();
            return (
              <button
                key={item.token}
                type="button"
                role="option"
                aria-selected={isCurrent}
                data-active={isActive}
                className={`key-picker-item ${isActive ? "is-active" : ""} ${
                  isCurrent ? "is-current" : ""
                }`}
                onMouseEnter={() => setHighlight(index)}
                onClick={() => pick(item.token)}
              >
                <span>{item.token}</span>
                {isCurrent ? <span className="key-picker-badge">Actual</span> : null}
              </button>
            );
          })
        )}
      </div>
      <p className="key-picker-hint">
        Elegí modificadores si querés una combinación. La tecla elegida acá no se envía a Windows.
      </p>
    </div>
  );
}
