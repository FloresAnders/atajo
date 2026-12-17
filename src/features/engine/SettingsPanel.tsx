import { Icon } from "../../components/icons";
import { Switch } from "../../components/Switch";

interface SettingsPanelProps {
  enabled: boolean;
  dataPath: string;
  disabled: boolean;
  onToggle: (enabled: boolean) => void;
}

export function SettingsPanel({ enabled, dataPath, disabled, onToggle }: SettingsPanelProps) {
  return (
    <section className="settings-panel">
      <div className="settings-row">
        <span className="settings-icon">
          <Icon name="windows" size={17} />
        </span>
        <span className="settings-text">
          <strong>Iniciar con Windows</strong>
          <span>Abre Atajo al entrar a tu sesión.</span>
        </span>
        <Switch
          checked={enabled}
          label="Iniciar con Windows"
          disabled={disabled}
          onChange={onToggle}
        />
      </div>
      <p className="settings-path" title={dataPath}>
        Configuración: <code>{dataPath || "…"}</code>
      </p>
    </section>
  );
}
