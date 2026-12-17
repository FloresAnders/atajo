use serde::{Deserialize, Serialize};

use crate::transform::TextTransform;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Trigger {
    Hotkey { combo: String },
    TextExpansion { keyword: String },
    Manual,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpellCheckMode {
    #[default]
    Auto,
    Review,
    Predict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    TypeText {
        text: String,
    },
    SendKeys {
        keys: String,
    },
    RunProgram {
        program: String,
        args: String,
    },
    OpenUrl {
        url: String,
    },
    Wait {
        ms: u64,
    },
    PasteText {
        text: String,
    },
    TransformSelection {
        #[serde(default)]
        mode: TextTransform,
    },
    SpellCheck {
        #[serde(default)]
        mode: SpellCheckMode,
    },
    RunScript {
        #[serde(rename = "scriptId")]
        script_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Script {
    pub id: String,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub launch_at_startup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub schema_version: u32,
    pub settings: Settings,
    pub automations: Vec<Automation>,
    pub scripts: Vec<Script>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            automations: Vec::new(),
            scripts: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_uses_current_schema() {
        assert_eq!(Config::default().schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn actions_serialize_with_type_tag() {
        let action = Action::Wait { ms: 250 };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json, serde_json::json!({ "type": "wait", "ms": 250 }));
    }

    #[test]
    fn trigger_roundtrips_through_json() {
        let trigger = Trigger::TextExpansion {
            keyword: "gracias".into(),
        };
        let json = serde_json::to_string(&trigger).unwrap();
        let back: Trigger = serde_json::from_str(&json).unwrap();
        assert_eq!(back, trigger);
    }

    #[test]
    fn transform_selection_defaults_to_upper() {
        let action: Action = serde_json::from_str(r#"{"type":"transformSelection"}"#).unwrap();
        assert_eq!(
            action,
            Action::TransformSelection {
                mode: TextTransform::Upper,
            }
        );
    }

    #[test]
    fn transform_selection_roundtrips_through_json() {
        let action = Action::TransformSelection {
            mode: TextTransform::Lower,
        };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "transformSelection", "mode": "lower" })
        );
        let back: Action = serde_json::from_value(json).unwrap();
        assert_eq!(back, action);
    }

    #[test]
    fn spell_check_defaults_to_auto() {
        let action: Action = serde_json::from_str(r#"{"type":"spellCheck"}"#).unwrap();
        assert_eq!(
            action,
            Action::SpellCheck {
                mode: SpellCheckMode::Auto,
            }
        );
    }

    #[test]
    fn spell_check_roundtrips_review_mode() {
        let action = Action::SpellCheck {
            mode: SpellCheckMode::Review,
        };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "spellCheck", "mode": "review" })
        );
        let back: Action = serde_json::from_value(json).unwrap();
        assert_eq!(back, action);
    }

    #[test]
    fn spell_check_roundtrips_predict_mode() {
        let action = Action::SpellCheck {
            mode: SpellCheckMode::Predict,
        };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "spellCheck", "mode": "predict" })
        );
        let back: Action = serde_json::from_value(json).unwrap();
        assert_eq!(back, action);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let config: Config = serde_json::from_str(r#"{"automations":[]}"#).unwrap();
        assert_eq!(config.schema_version, SCHEMA_VERSION);
        assert!(!config.settings.launch_at_startup);
        assert!(config.scripts.is_empty());
    }

    #[test]
    fn run_script_roundtrips_through_json() {
        let action = Action::RunScript {
            script_id: "convertir-mayusculas".into(),
        };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "runScript", "scriptId": "convertir-mayusculas" })
        );
        let back: Action = serde_json::from_value(json).unwrap();
        assert_eq!(back, action);
    }

    #[test]
    fn config_with_scripts_and_special_hotkey_roundtrips() {
        let config = Config {
            automations: vec![Automation {
                id: "a1".into(),
                name: "Mayúsculas".into(),
                enabled: true,
                trigger: Trigger::Hotkey {
                    combo: "Ctrl+Alt+Play/Pause".into(),
                },
                actions: vec![Action::RunScript {
                    script_id: "s1".into(),
                }],
            }],
            scripts: vec![Script {
                id: "s1".into(),
                name: "Ejemplo".into(),
                code: "sendText(\"hola\");".into(),
            }],
            ..Config::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, config);
    }
}
