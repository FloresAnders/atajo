import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../../api";
import { Icon } from "../../components/icons";
import { KeyPicker } from "./KeyPicker";

interface HotkeyRecorderProps {
  value: string;
  invalid?: boolean;
  onChange: (combo: string) => void;
  onRecordingChange?: (recording: boolean) => void;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function HotkeyRecorder({
  value,
  invalid,
  onChange,
  onRecordingChange,
}: HotkeyRecorderProps) {
  const [recording, setRecording] = useState(false);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const sessionRef = useRef(0);
  const recordingRef = useRef(false);

  const stopRecording = useCallback(() => {
    sessionRef.current += 1;
    recordingRef.current = false;
    setRecording(false);
    setHint(null);
    void api.cancelCapture().catch(() => undefined);
  }, []);

  useEffect(() => {
    onRecordingChange?.(recording);
  }, [recording, onRecordingChange]);

  useEffect(() => {
    if (!recording) {
      return;
    }
    const handleBlur = () => stopRecording();
    window.addEventListener("blur", handleBlur);
    return () => window.removeEventListener("blur", handleBlur);
  }, [recording, stopRecording]);

  useEffect(
    () => () => {
      if (recordingRef.current) {
        sessionRef.current += 1;
        recordingRef.current = false;
        void api.cancelCapture().catch(() => undefined);
      }
    },
    [],
  );

  const start = () => {
    if (recording) {
      stopRecording();
      return;
    }
    setPickerOpen(false);
    setHint(null);
    setRecording(true);
    recordingRef.current = true;
    const session = ++sessionRef.current;
    api
      .captureHotkey()
      .then((result) => {
        if (sessionRef.current !== session) {
          return;
        }
        recordingRef.current = false;
        setRecording(false);
        if (result.status === "ok" && result.combo) {
          onChange(result.combo);
          return;
        }
        if (result.status === "cancelled") {
          return;
        }
        setHint(result.message ?? "No pude usar esa tecla.");
      })
      .catch((error) => {
        if (sessionRef.current !== session) {
          return;
        }
        recordingRef.current = false;
        setRecording(false);
        setHint(errorMessage(error));
      });
  };

  const pickKey = (combo: string) => {
    setPickerOpen(false);
    setHint(null);
    onChange(combo);
  };

  return (
    <div className="recorder">
      <button
        type="button"
        className={`recorder-button ${recording ? "is-recording" : ""} ${invalid ? "has-error" : ""}`}
        onClick={start}
      >
        <span className="recorder-icon">
          <Icon name="keyboard" size={22} />
        </span>
        <span className="recorder-body">
          {recording ? (
            <>
              <strong>Escuchando…</strong>
              <span>Apretá tu tecla o combinación. No se envía a Windows. Esc cancela.</span>
            </>
          ) : (
            <>
              <strong className="combo">{value || "Sin atajo"}</strong>
              <span>{value ? "Clic para grabar otra combinación" : "Clic para grabar una combinación"}</span>
            </>
          )}
        </span>
        {value && !recording ? (
          <span
            className="recorder-clear"
            role="button"
            tabIndex={0}
            aria-label="Borrar atajo"
            onClick={(event) => {
              event.stopPropagation();
              onChange("");
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.stopPropagation();
                onChange("");
              }
            }}
          >
            <Icon name="close" size={16} />
          </span>
        ) : null}
      </button>
      <div className="recorder-actions">
        <button
          type="button"
          className="btn btn-secondary btn-compact"
          disabled={recording}
          aria-expanded={pickerOpen}
          onClick={() => setPickerOpen((open) => !open)}
        >
          <Icon name="keyboard" size={15} />
          Seleccionar tecla
        </button>
        {recording ? (
          <button type="button" className="btn btn-ghost btn-compact" onClick={stopRecording}>
            Cancelar captura
          </button>
        ) : null}
      </div>
      {pickerOpen ? (
        <>
          <div className="key-picker-backdrop" onClick={() => setPickerOpen(false)} />
          <KeyPicker value={value} onPick={pickKey} onClose={() => setPickerOpen(false)} />
        </>
      ) : null}
      {hint ? <p className="recorder-hint">{hint}</p> : null}
    </div>
  );
}
