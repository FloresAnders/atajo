import type { IconName } from "../../components/icons";
import type { Action, ActionType, TriggerType } from "../../types";

export interface ActionMeta {
  type: ActionType;
  label: string;
  description: string;
  icon: IconName;
  create: () => Action;
}

export const ACTIONS: ActionMeta[] = [
  {
    type: "typeText",
    label: "Escribir texto",
    description: "Teclas como si las escribieras vos.",
    icon: "text",
    create: () => ({ type: "typeText", text: "" }),
  },
  {
    type: "sendKeys",
    label: "Enviar teclas",
    description: "Una combinación, como Ctrl+C o Enter.",
    icon: "command",
    create: () => ({ type: "sendKeys", keys: "" }),
  },
  {
    type: "runProgram",
    label: "Ejecutar programa",
    description: "Abre un .exe, un .bat o una carpeta.",
    icon: "app",
    create: () => ({ type: "runProgram", program: "", args: "" }),
  },
  {
    type: "openUrl",
    label: "Abrir URL",
    description: "Abre un enlace en el navegador.",
    icon: "globe",
    create: () => ({ type: "openUrl", url: "https://" }),
  },
  {
    type: "wait",
    label: "Esperar",
    description: "Una pausa entre pasos, en milisegundos.",
    icon: "clock",
    create: () => ({ type: "wait", ms: 500 }),
  },
  {
    type: "pasteText",
    label: "Pegar texto",
    description: "Copia el texto y lo pega con Ctrl+V.",
    icon: "clipboard",
    create: () => ({ type: "pasteText", text: "" }),
  },
  {
    type: "transformSelection",
    label: "Transformar texto seleccionado",
    description: "Copia lo seleccionado, cambia MAYÚSCULAS y lo reemplaza.",
    icon: "transform",
    create: () => ({ type: "transformSelection", mode: "upper" }),
  },
  {
    type: "spellCheck",
    label: "Corrector ortográfico",
    description: "Corrige, revisa o completa la última palabra seleccionada.",
    icon: "spellcheck",
    create: () => ({ type: "spellCheck", mode: "auto" }),
  },
  {
    type: "runScript",
    label: "Ejecutar script",
    description: "Corre un script Rhai guardado en Atajo.",
    icon: "code",
    create: () => ({ type: "runScript", scriptId: "" }),
  },
];

export function actionMeta(type: ActionType): ActionMeta {
  const found = ACTIONS.find((entry) => entry.type === type);
  if (!found) {
    throw new Error(`Tipo de acción desconocido: ${type}`);
  }
  return found;
}

export interface TriggerMeta {
  type: TriggerType;
  label: string;
  description: string;
  icon: IconName;
}

export const TRIGGERS: TriggerMeta[] = [
  {
    type: "hotkey",
    label: "Atajo de teclado",
    description: "Funciona en cualquier app.",
    icon: "keyboard",
  },
  {
    type: "textExpansion",
    label: "Expansión de texto",
    description: "Escribí una palabra clave y se reemplaza.",
    icon: "text",
  },
  {
    type: "manual",
    label: "Manual",
    description: "Solo cuando la ejecutás vos.",
    icon: "hand",
  },
];

