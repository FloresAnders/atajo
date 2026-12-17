import { Icon } from "../../components/icons";
import type { EngineStatus, RunSummary } from "../../types";

interface EnginePanelProps {
  status: EngineStatus;
  busy: boolean;
  onTogglePaused: () => void;
}

function lastRunText(lastRun: RunSummary): string {
  switch (lastRun.outcome.kind) {
    case "ok":
      return `«${lastRun.name}» terminó bien`;
    case "cancelled":
      return `«${lastRun.name}» se detuvo por la pausa`;
    case "notice":
      return `«${lastRun.name}»: ${lastRun.outcome.message}`;
    case "failed":
      return `«${lastRun.name}» falló: ${lastRun.outcome.message}`;
  }
}

export function EnginePanel({ status, busy, onTogglePaused }: EnginePanelProps) {
  const { paused, running, lastRun } = status;
  return (
    <section className={`engine-panel ${paused ? "is-paused" : ""}`}>
      <div className="engine-top">
        <span className={`engine-dot ${paused ? "is-paused" : "is-live"}`} />
        <strong>{paused ? "Motor en pausa" : "Motor activo"}</strong>
        <span className="engine-flag">{paused ? "PAUSA" : "EN LÍNEA"}</span>
      </div>

      <div className="engine-state">
        {running ? (
          <>
            <span className="spinner" aria-hidden="true" />
            <span>
              Ejecutando <strong>«{running.name}»</strong>
            </span>
          </>
        ) : paused ? (
          <span>Nada corre mientras esté en pausa, ni los atajos.</span>
        ) : (
          <span>Esperando un disparador o el botón Probar.</span>
        )}
      </div>

      {lastRun ? (
        <p className={`engine-last kind-${lastRun.outcome.kind}`} title={lastRunText(lastRun)}>
          {lastRunText(lastRun)}
        </p>
      ) : null}

      <button
        type="button"
        className={`btn btn-pause ${paused ? "is-resume" : ""}`}
        onClick={onTogglePaused}
        disabled={busy}
      >
        <Icon name={paused ? "play" : "pause"} size={16} />
        {paused ? "Reanudar todo" : "Pausar todo"}
      </button>
    </section>
  );
}
