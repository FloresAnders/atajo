use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::expansion::{valid_keyword, MAX_KEYWORD_CHARS};
use crate::keys::KeyCombo;
use crate::model::{Action, Automation, Config, Script, Trigger, SCHEMA_VERSION};

const MAX_NAME_CHARS: usize = 60;
const MAX_WAIT_MS: u64 = 3_600_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub automation_id: Option<String>,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub issues: Vec<Issue>,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    fn push(
        &mut self,
        automation_id: Option<&str>,
        field: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.issues.push(Issue {
            automation_id: automation_id.map(str::to_string),
            field: field.into(),
            message: message.into(),
        });
    }
}

pub fn validate(config: &Config) -> ValidationReport {
    let mut report = ValidationReport::default();
    if config.schema_version != SCHEMA_VERSION {
        report.push(
            None,
            "schemaVersion",
            format!(
                "La configuración usa la versión {} y esta app entiende la {SCHEMA_VERSION}",
                config.schema_version
            ),
        );
    }

    let script_ids = validate_scripts(&config.scripts, &mut report);
    let mut ids: HashMap<&str, &str> = HashMap::new();
    let mut hotkeys: HashMap<KeyCombo, String> = HashMap::new();
    let mut keywords: HashMap<String, String> = HashMap::new();

    for automation in &config.automations {
        validate_automation(
            automation,
            &mut report,
            &script_ids,
            &mut ids,
            &mut hotkeys,
            &mut keywords,
        );
    }
    report
}

fn validate_scripts<'a>(scripts: &'a [Script], report: &mut ValidationReport) -> HashSet<&'a str> {
    let mut seen = HashSet::new();
    for script in scripts {
        let id = script.id.trim();
        let name = display_name_text(&script.name);
        if id.is_empty() {
            report.push(None, "scripts", "Un script no tiene identificador");
        } else if !seen.insert(id) {
            report.push(
                None,
                "scripts",
                format!("El identificador del script «{name}» está repetido"),
            );
        }
        if script.name.trim().is_empty() {
            report.push(None, "scripts", "Un script no tiene nombre");
        }
    }
    seen
}

fn validate_automation<'a>(
    automation: &'a Automation,
    report: &mut ValidationReport,
    script_ids: &HashSet<&str>,
    ids: &mut HashMap<&'a str, &'a str>,
    hotkeys: &mut HashMap<KeyCombo, String>,
    keywords: &mut HashMap<String, String>,
) {
    let id = automation.id.as_str();
    let label = display_name(automation);

    if id.trim().is_empty() {
        report.push(None, "id", "La automatización no tiene identificador");
    } else if let Some(first) = ids.insert(id, &automation.name) {
        report.push(
            Some(id),
            "id",
            format!("El identificador ya lo usa «{}»", display_name_text(first)),
        );
    }

    let name = automation.name.trim();
    if name.is_empty() {
        report.push(Some(id), "name", "El nombre no puede estar vacío");
    } else if name.chars().count() > MAX_NAME_CHARS {
        report.push(
            Some(id),
            "name",
            format!("El nombre no puede pasar de {MAX_NAME_CHARS} caracteres"),
        );
    }

    validate_trigger(automation, report, hotkeys, keywords, &label);
    validate_actions(automation, report, script_ids);
}

fn validate_trigger(
    automation: &Automation,
    report: &mut ValidationReport,
    hotkeys: &mut HashMap<KeyCombo, String>,
    keywords: &mut HashMap<String, String>,
    label: &str,
) {
    let id = automation.id.as_str();
    match &automation.trigger {
        Trigger::Hotkey { combo } => match KeyCombo::hotkey(combo) {
            Ok(parsed) => {
                let canonical = parsed.to_string();
                if let Some(other) = hotkeys.get(&parsed) {
                    report.push(
                        Some(id),
                        "trigger.combo",
                        format!("El atajo {canonical} ya lo usa {other}"),
                    );
                } else {
                    hotkeys.insert(parsed, format!("«{label}»"));
                }
            }
            Err(err) => report.push(Some(id), "trigger.combo", format!("Atajo inválido: {err}")),
        },
        Trigger::TextExpansion { keyword } => {
            if !valid_keyword(keyword) {
                report.push(
                    Some(id),
                    "trigger.keyword",
                    format!(
                        "La palabra clave debe tener entre 2 y {MAX_KEYWORD_CHARS} caracteres: letras, números, punto, guion o guion bajo"
                    ),
                );
                return;
            }
            let key = keyword.to_lowercase();
            if let Some(other) = keywords.get(&key) {
                report.push(
                    Some(id),
                    "trigger.keyword",
                    format!("La palabra «{keyword}» ya la usa {other}"),
                );
            } else {
                keywords.insert(key, format!("«{label}»"));
            }
        }
        Trigger::Manual => {}
    }
}

fn validate_actions(
    automation: &Automation,
    report: &mut ValidationReport,
    script_ids: &HashSet<&str>,
) {
    let id = automation.id.as_str();
    if automation.actions.is_empty() {
        report.push(Some(id), "actions", "Agregá al menos una acción");
        return;
    }

    for (index, action) in automation.actions.iter().enumerate() {
        let field = |name: &str| format!("actions.{index}.{name}");
        match action {
            Action::TypeText { text } => {
                if text.is_empty() {
                    report.push(
                        Some(id),
                        field("text"),
                        "Escribí el texto que se va a escribir",
                    );
                }
            }
            Action::SendKeys { keys } => {
                if let Err(err) = KeyCombo::keys(keys) {
                    report.push(Some(id), field("keys"), format!("Teclas inválidas: {err}"));
                }
            }
            Action::RunProgram { program, .. } => {
                if program.trim().is_empty() {
                    report.push(
                        Some(id),
                        field("program"),
                        "Indicá el programa o archivo que se va a abrir",
                    );
                }
            }
            Action::OpenUrl { url } => {
                if !valid_url(url) {
                    report.push(
                        Some(id),
                        field("url"),
                        "La URL debe empezar con http:// o https:// y tener un dominio",
                    );
                }
            }
            Action::Wait { ms } => {
                if *ms == 0 || *ms > MAX_WAIT_MS {
                    report.push(
                        Some(id),
                        field("ms"),
                        format!("La espera debe estar entre 1 y {MAX_WAIT_MS} milisegundos"),
                    );
                }
            }
            Action::PasteText { text } => {
                if text.is_empty() {
                    report.push(
                        Some(id),
                        field("text"),
                        "Escribí el texto que se va a pegar",
                    );
                }
            }
            Action::TransformSelection { .. } => {}
            Action::SpellCheck { .. } => {}
            Action::RunScript { script_id } => {
                if script_id.trim().is_empty() {
                    report.push(Some(id), field("scriptId"), "Elegí un script guardado");
                } else if !script_ids.contains(script_id.trim()) {
                    report.push(
                        Some(id),
                        field("scriptId"),
                        "El script elegido ya no existe. Elegí otro o crealo en la sección Scripts",
                    );
                }
            }
        }
    }
}

fn valid_url(url: &str) -> bool {
    if url.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    match rest {
        Some(rest) => !rest.split('/').next().unwrap_or("").is_empty(),
        None => false,
    }
}

fn display_name(automation: &Automation) -> String {
    display_name_text(&automation.name)
}

fn display_name_text(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "(sin nombre)".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::TextTransform;

    fn automation(id: &str, trigger: Trigger) -> Automation {
        Automation {
            id: id.into(),
            name: format!("Automatización {id}"),
            enabled: true,
            trigger,
            actions: vec![Action::TypeText {
                text: "hola".into(),
            }],
        }
    }

    fn config_with(automations: Vec<Automation>) -> Config {
        Config {
            automations,
            ..Config::default()
        }
    }

    fn fields(report: &ValidationReport) -> Vec<String> {
        report.issues.iter().map(|i| i.field.clone()).collect()
    }

    #[test]
    fn valid_config_has_no_issues() {
        let config = config_with(vec![
            automation(
                "a",
                Trigger::Hotkey {
                    combo: "Ctrl+Alt+K".into(),
                },
            ),
            automation(
                "b",
                Trigger::TextExpansion {
                    keyword: "gracias".into(),
                },
            ),
            automation("c", Trigger::Manual),
        ]);
        let report = validate(&config);
        assert!(report.is_valid(), "{:?}", report.issues);
    }

    #[test]
    fn rejects_empty_and_long_names() {
        let mut config = config_with(vec![
            automation("a", Trigger::Manual),
            automation("b", Trigger::Manual),
        ]);
        config.automations[0].name = "   ".into();
        config.automations[1].name = "x".repeat(MAX_NAME_CHARS + 1);
        let report = validate(&config);
        assert_eq!(fields(&report), vec!["name", "name"]);
    }

    #[test]
    fn rejects_duplicate_hotkeys_after_normalizing() {
        let config = config_with(vec![
            automation(
                "a",
                Trigger::Hotkey {
                    combo: "Ctrl+Alt+K".into(),
                },
            ),
            automation(
                "b",
                Trigger::Hotkey {
                    combo: "alt + ctrl + k".into(),
                },
            ),
        ]);
        let report = validate(&config);
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].automation_id.as_deref(), Some("b"));
        assert_eq!(report.issues[0].field, "trigger.combo");
        assert!(report.issues[0].message.contains("Ctrl+Alt+K"));
    }

    #[test]
    fn accepts_single_key_hotkeys_and_detects_duplicates() {
        let config = config_with(vec![
            automation(
                "a",
                Trigger::Hotkey {
                    combo: "Start Mail".into(),
                },
            ),
            automation(
                "b",
                Trigger::Hotkey {
                    combo: "Tab".into(),
                },
            ),
            automation(
                "c",
                Trigger::Hotkey {
                    combo: "Ctrl+Start App 1".into(),
                },
            ),
            automation(
                "d",
                Trigger::Hotkey {
                    combo: "ctrl+launchapp1".into(),
                },
            ),
        ]);
        let report = validate(&config);
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].automation_id.as_deref(), Some("d"));
        assert_eq!(report.issues[0].field, "trigger.combo");
        assert!(report.issues[0].message.contains("Ctrl+Start App 1"));
    }

    #[test]
    fn rejects_duplicate_keywords_case_insensitively() {
        let config = config_with(vec![
            automation(
                "a",
                Trigger::TextExpansion {
                    keyword: "gracias".into(),
                },
            ),
            automation(
                "b",
                Trigger::TextExpansion {
                    keyword: "GRACIAS".into(),
                },
            ),
        ]);
        let report = validate(&config);
        assert_eq!(fields(&report), vec!["trigger.keyword"]);
    }

    #[test]
    fn rejects_invalid_keyword() {
        let config = config_with(vec![automation(
            "a",
            Trigger::TextExpansion {
                keyword: "dos palabras".into(),
            },
        )]);
        assert_eq!(fields(&validate(&config)), vec!["trigger.keyword"]);
    }

    #[test]
    fn requires_at_least_one_action() {
        let mut item = automation("a", Trigger::Manual);
        item.actions.clear();
        assert_eq!(fields(&validate(&config_with(vec![item]))), vec!["actions"]);
    }

    #[test]
    fn validates_every_action_kind() {
        let mut item = automation("a", Trigger::Manual);
        item.actions = vec![
            Action::TypeText {
                text: String::new(),
            },
            Action::SendKeys {
                keys: "Ctrl+Nope".into(),
            },
            Action::RunProgram {
                program: "  ".into(),
                args: String::new(),
            },
            Action::OpenUrl {
                url: "ftp://ejemplo.com".into(),
            },
            Action::Wait { ms: 0 },
            Action::PasteText {
                text: String::new(),
            },
            Action::TransformSelection {
                mode: TextTransform::Upper,
            },
        ];
        let report = validate(&config_with(vec![item]));
        assert_eq!(
            fields(&report),
            vec![
                "actions.0.text",
                "actions.1.keys",
                "actions.2.program",
                "actions.3.url",
                "actions.4.ms",
                "actions.5.text",
            ]
        );
    }

    #[test]
    fn accepts_well_formed_actions() {
        let mut item = automation("a", Trigger::Manual);
        item.actions = vec![
            Action::TypeText {
                text: "Hola".into(),
            },
            Action::SendKeys {
                keys: "Ctrl+C".into(),
            },
            Action::RunProgram {
                program: "notepad.exe".into(),
                args: String::new(),
            },
            Action::OpenUrl {
                url: "https://example.com/ruta?x=1".into(),
            },
            Action::Wait { ms: 1500 },
            Action::PasteText {
                text: "pegado".into(),
            },
            Action::TransformSelection {
                mode: TextTransform::Lower,
            },
            Action::SpellCheck {
                mode: crate::model::SpellCheckMode::Review,
            },
        ];
        assert!(validate(&config_with(vec![item])).is_valid());
    }

    #[test]
    fn validates_script_references_and_scripts() {
        let mut item = automation("a", Trigger::Manual);
        item.actions = vec![Action::RunScript {
            script_id: "s1".into(),
        }];
        let mut config = config_with(vec![item]);
        assert_eq!(fields(&validate(&config)), vec!["actions.0.scriptId"]);

        config.scripts = vec![
            Script {
                id: "s1".into(),
                name: "Mayúsculas".into(),
                code: String::new(),
            },
            Script {
                id: "s1".into(),
                name: " ".into(),
                code: String::new(),
            },
        ];
        let report = validate(&config);
        assert_eq!(fields(&report), vec!["scripts", "scripts"]);

        config.scripts.truncate(1);
        assert!(validate(&config).is_valid());
    }

    #[test]
    fn accepts_special_key_hotkeys() {
        let config = config_with(vec![automation(
            "a",
            Trigger::Hotkey {
                combo: "Ctrl+Alt+Play/Pause".into(),
            },
        )]);
        assert!(validate(&config).is_valid());
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let config = Config {
            schema_version: SCHEMA_VERSION + 1,
            ..Config::default()
        };
        let report = validate(&config);
        assert_eq!(fields(&report), vec!["schemaVersion"]);
        assert_eq!(report.issues[0].automation_id, None);
    }

    #[test]
    fn rejects_duplicate_ids() {
        let config = config_with(vec![
            automation("a", Trigger::Manual),
            automation("a", Trigger::Manual),
        ]);
        assert_eq!(fields(&validate(&config)), vec!["id"]);
    }
}
