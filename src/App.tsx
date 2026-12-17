import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import { Icon } from "./components/icons";
import { PredictionModal } from "./components/PredictionModal";
import { SpellReviewModal } from "./components/SpellReviewModal";
import { Toasts, type Toast } from "./components/Toasts";
import { AutomationEditor } from "./features/automations/AutomationEditor";
import { AutomationList } from "./features/automations/AutomationList";
import { EmptyState, NoSelection } from "./features/automations/EmptyState";
import { EnginePanel } from "./features/engine/EnginePanel";
import { SettingsPanel } from "./features/engine/SettingsPanel";
import { ScriptsPanel } from "./features/scripts/ScriptsPanel";
import {
  cloneAutomation,
  configWithDraft,
  configWithout,
  newAutomation,
  sameAutomation,
} from "./lib/automations";
import type {
  Automation,
  Issue,
  PredictionEvent,
  Script,
  Snapshot,
  SpellReviewEvent,
} from "./types";

let toastSequence = 0;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

const DISCARD_QUESTION = "Tenés cambios sin guardar. ¿Querés descartarlos?";

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Automation | null>(null);
  const [isNew, setIsNew] = useState(false);
  const [issues, setIssues] = useState<Issue[]>([]);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [busy, setBusy] = useState(false);
  const [pauseBusy, setPauseBusy] = useState(false);
  const [warningDismissed, setWarningDismissed] = useState(false);
  const [view, setView] = useState<"automations" | "scripts">("automations");
  const [spellReview, setSpellReview] = useState<SpellReviewEvent | null>(null);
  const [prediction, setPrediction] = useState<PredictionEvent | null>(null);
  const lastSavedRef = useRef<Automation | null>(null);
  const lastRunRef = useRef<string | null>(null);

  const notify = useCallback((kind: Toast["kind"], message: string) => {
    const id = ++toastSequence;
    setToasts((list) => [...list.slice(-2), { id, kind, message }]);
    window.setTimeout(
      () => setToasts((list) => list.filter((toast) => toast.id !== id)),
      kind === "error" ? 6500 : 3200,
    );
  }, []);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    api
      .getSnapshot()
      .then((initial) => {
        if (alive) setSnapshot(initial);
      })
      .catch((error) => {
        if (alive) setLoadError(errorMessage(error));
      });
    api
      .onSnapshot((next) => setSnapshot(next))
      .then((stop) => {
        if (alive) unlisten = stop;
        else stop();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    api
      .onSpellReview((review) => setSpellReview(review))
      .then((stop) => {
        if (alive) unlisten = stop;
        else stop();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    api
      .onPrediction((next) => setPrediction(next))
      .then((stop) => {
        if (alive) unlisten = stop;
        else stop();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  const savedSelected =
    snapshot?.config.automations.find((item) => item.id === selectedId) ?? null;
  const dirty =
    draft !== null && (isNew || !savedSelected || !sameAutomation(draft, savedSelected));

  useEffect(() => {
    if (!snapshot || !selectedId || isNew) {
      return;
    }
    const saved = snapshot.config.automations.find((item) => item.id === selectedId) ?? null;
    if (!saved) {
      lastSavedRef.current = null;
      setSelectedId(null);
      setDraft(null);
      setIssues([]);
      return;
    }
    const previousSaved = lastSavedRef.current;
    lastSavedRef.current = cloneAutomation(saved);
    setDraft((previous) => {
      if (!previous) {
        return cloneAutomation(saved);
      }
      if (!previousSaved || !sameAutomation(previous, previousSaved)) {
        return previous;
      }
      return sameAutomation(previous, saved) ? previous : cloneAutomation(saved);
    });
  }, [snapshot, selectedId, isNew]);

  useEffect(() => {
    if (!snapshot || !draft) {
      setIssues([]);
      return;
    }
    const full = configWithDraft(snapshot.config, draft);
    let cancelled = false;
    const timer = window.setTimeout(() => {
      api
        .validateConfig(full)
        .then((report) => {
          if (!cancelled) setIssues(report.issues);
        })
        .catch(() => undefined);
    }, 160);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [snapshot?.config, draft]);

  useEffect(() => {
    const lastRun = snapshot?.status.lastRun;
    if (!lastRun) {
      return;
    }
    const key = JSON.stringify(lastRun);
    if (lastRunRef.current === key) {
      return;
    }
    const firstSighting = lastRunRef.current === null;
    lastRunRef.current = key;
    if (firstSighting) {
      return;
    }
    if (lastRun.outcome.kind === "ok") {
      notify("success", `«${lastRun.name}» se ejecutó`);
    } else if (lastRun.outcome.kind === "notice") {
      notify("info", `«${lastRun.name}»: ${lastRun.outcome.message}`);
    } else if (lastRun.outcome.kind === "failed") {
      notify("error", `«${lastRun.name}» falló: ${lastRun.outcome.message}`);
    }
  }, [snapshot?.status.lastRun, notify]);

  const handleSelect = useCallback(
    (id: string) => {
      if (!snapshot || (id === selectedId && !isNew)) {
        return;
      }
      if (dirty && !window.confirm(DISCARD_QUESTION)) {
        return;
      }
      const found = snapshot.config.automations.find((item) => item.id === id);
      if (!found) {
        return;
      }
      lastSavedRef.current = cloneAutomation(found);
      setView("automations");
      setSelectedId(id);
      setIsNew(false);
      setDraft(cloneAutomation(found));
      setIssues([]);
    },
    [snapshot, selectedId, isNew, dirty],
  );

  const handleNew = useCallback(() => {
    if (dirty && !window.confirm(DISCARD_QUESTION)) {
      return;
    }
    const automation = newAutomation();
    lastSavedRef.current = null;
    setView("automations");
    setSelectedId(automation.id);
    setIsNew(true);
    setDraft(automation);
    setIssues([]);
  }, [dirty]);

  const handleDiscard = useCallback(() => {
    if (isNew) {
      lastSavedRef.current = null;
      setSelectedId(null);
      setDraft(null);
      setIsNew(false);
      setIssues([]);
      return;
    }
    const saved = snapshot?.config.automations.find((item) => item.id === selectedId);
    if (saved) {
      lastSavedRef.current = cloneAutomation(saved);
      setDraft(cloneAutomation(saved));
    }
  }, [isNew, snapshot, selectedId]);

  const handleSave = useCallback(async () => {
    if (!draft || !snapshot || busy || !dirty) {
      return;
    }
    setBusy(true);
    try {
      const outcome = await api.saveConfig(configWithDraft(snapshot.config, draft));
      setIssues(outcome.issues);
      setSnapshot(outcome.snapshot);
      if (outcome.saved) {
        lastSavedRef.current = cloneAutomation(draft);
        setSelectedId(draft.id);
        setIsNew(false);
        notify("success", "Automatización guardada");
      } else {
        notify("error", outcome.issues[0]?.message ?? "Revisá los campos marcados");
      }
    } catch (error) {
      notify("error", errorMessage(error));
    } finally {
      setBusy(false);
    }
  }, [draft, snapshot, busy, dirty, notify]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void handleSave();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleSave]);

  const handleToggle = useCallback(
    async (id: string, enabled: boolean) => {
      try {
        const outcome = await api.setAutomationEnabled(id, enabled);
        setSnapshot(outcome.snapshot);
        if (!outcome.saved) {
          notify("error", outcome.issues[0]?.message ?? "No pude guardar el cambio");
          return;
        }
        setDraft((current) =>
          current && current.id === id ? { ...current, enabled } : current,
        );
      } catch (error) {
        notify("error", errorMessage(error));
      }
    },
    [notify],
  );

  const handleDelete = useCallback(
    async (id: string) => {
      if (!snapshot) {
        return;
      }
      const target = snapshot.config.automations.find((item) => item.id === id);
      if (!target) {
        return;
      }
      const name = target.name.trim() || "sin nombre";
      if (!window.confirm(`¿Eliminar «${name}»? No se puede deshacer.`)) {
        return;
      }
      try {
        const outcome = await api.saveConfig(configWithout(snapshot.config, id));
        setSnapshot(outcome.snapshot);
        if (!outcome.saved) {
          notify("error", outcome.issues[0]?.message ?? "No pude eliminar la automatización");
          return;
        }
        if (selectedId === id) {
          lastSavedRef.current = null;
          setSelectedId(null);
          setDraft(null);
          setIsNew(false);
          setIssues([]);
        }
        notify("info", `«${name}» fue eliminada`);
      } catch (error) {
        notify("error", errorMessage(error));
      }
    },
    [snapshot, selectedId, notify],
  );

  const handleDeleteDraft = useCallback(() => {
    if (!draft) {
      return;
    }
    if (isNew) {
      if (window.confirm("¿Descartar esta automatización nueva?")) {
        handleDiscard();
      }
      return;
    }
    void handleDelete(draft.id);
  }, [draft, isNew, handleDiscard, handleDelete]);

  const handleRun = useCallback(() => {
    if (!draft) {
      return;
    }
    api.runAutomation(draft.id).catch((error) => notify("error", errorMessage(error)));
  }, [draft, notify]);

  const handleTogglePaused = useCallback(async () => {
    if (!snapshot) {
      return;
    }
    setPauseBusy(true);
    try {
      const next = await api.setPaused(!snapshot.status.paused);
      setSnapshot(next);
    } catch (error) {
      notify("error", errorMessage(error));
    } finally {
      setPauseBusy(false);
    }
  }, [snapshot, notify]);

  const handleAutostart = useCallback(
    async (enabled: boolean) => {
      try {
        const next = await api.setAutostart(enabled);
        setSnapshot(next);
        notify(
          "success",
          enabled ? "Atajo se abrirá con Windows" : "Atajo ya no se abrirá con Windows",
        );
      } catch (error) {
        notify("error", errorMessage(error));
      }
    },
    [notify],
  );

  const handleSaveScripts = useCallback(
    async (scripts: Script[]): Promise<{ saved: boolean }> => {
      try {
        const outcome = await api.saveScripts(scripts);
        setSnapshot(outcome.snapshot);
        if (outcome.saved) {
          notify("success", "Scripts guardados");
          return { saved: true };
        }
        notify("error", outcome.issues[0]?.message ?? "Revisá los scripts");
        return { saved: false };
      } catch (error) {
        notify("error", errorMessage(error));
        return { saved: false };
      }
    },
    [notify],
  );

  const dismissToast = useCallback((id: number) => {
    setToasts((list) => list.filter((toast) => toast.id !== id));
  }, []);

  const handleSpellResolve = useCallback(
    (choices: (string | null)[] | null) => {
      if (!spellReview) {
        return;
      }
      const id = spellReview.id;
      setSpellReview(null);
      api.resolveSpellReview(id, choices).catch((error) => notify("error", errorMessage(error)));
    },
    [spellReview, notify],
  );

  const handlePredictionResolve = useCallback(
    (choice: string | null) => {
      if (!prediction) {
        return;
      }
      const id = prediction.id;
      setPrediction(null);
      api.resolvePrediction(id, choice).catch((error) => notify("error", errorMessage(error)));
    },
    [prediction, notify],
  );

  const automations = snapshot?.config.automations ?? [];
  const enginePaused = snapshot?.status.paused ?? false;
  const canRun =
    draft !== null && !isNew && !dirty && draft.enabled && savedSelected !== null && !enginePaused;
  const runHint = enginePaused
    ? "El motor está en pausa. Reanudalo para probar."
    : draft && !draft.enabled
      ? "Activá la automatización para probarla."
      : dirty
        ? "Guardá los cambios antes de probar."
        : "Ejecutala ahora con los ajustes guardados.";

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">
            <Icon name="bolt" size={21} />
          </div>
          <div className="brand-text">
            <h1>Atajo</h1>
            <p>Automatización visual para Windows</p>
          </div>
        </div>

        <nav className="view-tabs" aria-label="Secciones">
          <button
            type="button"
            className={`view-tab ${view === "automations" ? "is-active" : ""}`}
            onClick={() => setView("automations")}
          >
            Automatizaciones
          </button>
          <button
            type="button"
            className={`view-tab ${view === "scripts" ? "is-active" : ""}`}
            onClick={() => setView("scripts")}
          >
            Scripts
          </button>
        </nav>

        {snapshot ? (
          <EnginePanel
            status={snapshot.status}
            busy={pauseBusy}
            onTogglePaused={handleTogglePaused}
          />
        ) : (
          <div className="engine-panel engine-panel-skeleton" />
        )}

        <div className="list-head">
          <span className="eyebrow">Automatizaciones</span>
          <span className="count-pill">{automations.length}</span>
          <span className="list-head-line" />
          <button
            type="button"
            className="btn-icon btn-add"
            onClick={handleNew}
            title="Nueva automatización"
            aria-label="Nueva automatización"
            disabled={!snapshot}
          >
            <Icon name="plus" size={17} />
          </button>
        </div>

        <div className="list-scroll">
          <AutomationList
            automations={automations}
            selectedId={selectedId}
            runningId={snapshot?.status.running?.automationId ?? null}
            hotkeyErrors={snapshot?.hotkeyErrors ?? {}}
            onSelect={handleSelect}
            onToggle={handleToggle}
          />
        </div>

        <div className="sidebar-footer">
          <SettingsPanel
            enabled={snapshot?.config.settings.launchAtStartup ?? false}
            dataPath={snapshot?.dataPath ?? ""}
            disabled={!snapshot}
            onToggle={handleAutostart}
          />
        </div>
      </aside>

      <main className="main">
        {snapshot?.startupWarning && !warningDismissed ? (
          <div className="banner banner-warn banner-top">
            <Icon name="alert" size={17} />
            <span>{snapshot.startupWarning}</span>
            <button
              type="button"
              className="btn-icon"
              aria-label="Cerrar aviso"
              onClick={() => setWarningDismissed(true)}
            >
              <Icon name="close" size={15} />
            </button>
          </div>
        ) : null}

        {loadError ? (
          <div className="empty-state">
            <div className="empty-orb empty-orb-error">
              <Icon name="alert" size={28} />
            </div>
            <h2>No pude cargar Atajo</h2>
            <p>{loadError}</p>
          </div>
        ) : !snapshot ? (
          <div className="empty-state">
            <div className="empty-orb">
              <Icon name="bolt" size={30} />
            </div>
            <h2>Abriendo Atajo…</h2>
            <p>Un segundo, estoy cargando tus automatizaciones.</p>
          </div>
        ) : view === "scripts" ? (
          <ScriptsPanel scripts={snapshot.config.scripts} onSave={handleSaveScripts} />
        ) : draft ? (
          <AutomationEditor
            draft={draft}
            isNew={isNew}
            issues={issues}
            scripts={snapshot.config.scripts}
            onOpenScripts={() => setView("scripts")}
            hotkeyError={savedSelected ? snapshot.hotkeyErrors[draft.id] : undefined}
            dirty={dirty}
            canRun={canRun}
            runHint={runHint}
            saving={busy}
            onChange={setDraft}
            onSave={() => void handleSave()}
            onDiscard={handleDiscard}
            onDelete={handleDeleteDraft}
            onRun={handleRun}
          />
        ) : automations.length === 0 ? (
          <EmptyState onCreate={handleNew} />
        ) : (
          <NoSelection />
        )}
      </main>

      {spellReview ? (
        <SpellReviewModal
          key={spellReview.id}
          issues={spellReview.issues}
          onCancel={() => handleSpellResolve(null)}
          onApply={(choices) => handleSpellResolve(choices)}
        />
      ) : null}

      {prediction ? (
        <PredictionModal
          key={prediction.id}
          prefix={prediction.prefix}
          options={prediction.options}
          onCancel={() => handlePredictionResolve(null)}
          onApply={(choice) => handlePredictionResolve(choice)}
        />
      ) : null}

      <Toasts toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}
