use std::sync::Arc;
use std::time::Duration;

use atajo_core::expansion::ExpansionMatch;
use atajo_core::keys::{Key, KeyCombo};
use atajo_core::model::{Action, Script, SpellCheckMode};

use crate::cancel::CancelFlag;
use crate::platform::{Platform, PlatformError};
use crate::predict::plan_prediction;
use crate::script;
use crate::spell::{analyze_text, correct_text};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum RunError {
    #[error("{0}")]
    Platform(#[from] PlatformError),
    #[error("Ejecución cancelada")]
    Cancelled,
    #[error("{0}")]
    Notice(String),
}

pub fn run_actions(
    actions: &[Action],
    scripts: &[Script],
    platform: &Arc<dyn Platform>,
    cancel: &Arc<CancelFlag>,
) -> Result<(), RunError> {
    for action in actions {
        if cancel.is_cancelled() {
            return Err(RunError::Cancelled);
        }
        execute(action, scripts, platform, cancel)?;
    }
    Ok(())
}

pub fn run_expansion(
    expanded: &ExpansionMatch,
    actions: &[Action],
    scripts: &[Script],
    platform: &Arc<dyn Platform>,
    cancel: &Arc<CancelFlag>,
) -> Result<(), RunError> {
    let backspace = KeyCombo::key_only(Key::Backspace);
    for _ in 0..expanded.erase {
        platform.press_keys(&backspace)?;
    }
    run_actions(actions, scripts, platform, cancel)?;
    send_terminator(expanded.terminator, platform.as_ref())?;
    Ok(())
}

fn execute(
    action: &Action,
    scripts: &[Script],
    platform: &Arc<dyn Platform>,
    cancel: &Arc<CancelFlag>,
) -> Result<(), RunError> {
    match action {
        Action::TypeText { text } => platform.type_text(text)?,
        Action::SendKeys { keys } => {
            let combo = KeyCombo::keys(keys)
                .map_err(|err| PlatformError::new(format!("Teclas inválidas: {err}")))?;
            platform.press_keys(&combo)?;
        }
        Action::RunProgram { program, args } => platform.launch_program(program, args)?,
        Action::OpenUrl { url } => platform.open_url(url)?,
        Action::Wait { ms } => {
            if cancel.sleep_interruptible(Duration::from_millis(*ms)) {
                return Err(RunError::Cancelled);
            }
        }
        Action::PasteText { text } => platform.paste_text(text)?,
        Action::TransformSelection { mode } => platform.transform_selection(*mode)?,
        Action::SpellCheck { mode } => run_spell_check(*mode, platform.as_ref())?,
        Action::RunScript { script_id } => {
            let script = scripts
                .iter()
                .find(|script| script.id == *script_id)
                .ok_or_else(|| PlatformError::new("El script elegido ya no existe"))?;
            script::run_script(&script.code, Arc::clone(platform), Arc::clone(cancel))
                .map_err(|err| PlatformError::new(format!("Script «{}»: {err}", script.name)))?;
        }
    }
    Ok(())
}

fn run_spell_check(mode: SpellCheckMode, platform: &dyn Platform) -> Result<(), RunError> {
    let saved = platform.clipboard_save()?;
    let outcome = spell_selection(mode, platform);
    let restored = platform.clipboard_restore(&saved);
    match outcome {
        Ok(()) => restored.map_err(RunError::Platform),
        Err(err) => Err(err),
    }
}

fn spell_selection(mode: SpellCheckMode, platform: &dyn Platform) -> Result<(), RunError> {
    let Some(selected) = platform.copy_selection()? else {
        return Err(RunError::Notice(
            "No hay texto seleccionado. Seleccioná el texto y probá de nuevo.".into(),
        ));
    };
    match mode {
        SpellCheckMode::Auto => {
            let corrected = correct_text(platform, &selected)?;
            if corrected != selected {
                platform.replace_selection(&corrected)?;
            }
            Ok(())
        }
        SpellCheckMode::Review => {
            let analysis = analyze_text(platform, &selected)?;
            if analysis.issues.is_empty() {
                return Err(RunError::Notice(
                    "No encontré palabras dudosas en el texto seleccionado.".into(),
                ));
            }
            let Some(choices) = platform.review_spell(&analysis.views())? else {
                return Err(RunError::Notice(
                    "Cancelaste la revisión. No cambié el texto.".into(),
                ));
            };
            let corrected = analysis.apply(&choices);
            if corrected != selected {
                platform.replace_selection(&corrected)?;
            }
            Ok(())
        }
        SpellCheckMode::Predict => {
            let plan =
                plan_prediction(&selected).map_err(|err| RunError::Notice(err.to_string()))?;
            let chosen = if plan.requires_choice() {
                let Some(choice) = platform.choose_prediction(&plan.prefix, &plan.options)? else {
                    return Err(RunError::Notice(
                        "Cancelaste la predicción. No cambié el texto.".into(),
                    ));
                };
                choice
            } else {
                plan.options[0].clone()
            };
            let completed = plan.complete_with(&chosen);
            if completed != selected {
                platform.replace_selection(&completed)?;
            }
            Ok(())
        }
    }
}

fn send_terminator(terminator: char, platform: &dyn Platform) -> Result<(), RunError> {
    match terminator {
        '\n' => platform.press_keys(&KeyCombo::key_only(Key::Enter))?,
        '\t' => platform.press_keys(&KeyCombo::key_only(Key::Tab))?,
        other => platform.type_text(&other.to_string())?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use atajo_core::transform::TextTransform;
    use std::sync::Mutex;
    use std::thread;
    use std::time::Instant;

    use crate::platform::PlatformResult;

    #[derive(Default)]
    struct FakePlatform {
        calls: Mutex<Vec<String>>,
        fail_on: Option<&'static str>,
        selection: Option<String>,
        spell_words: Vec<(&'static str, Vec<&'static str>)>,
        review_choices: Option<Vec<Option<String>>>,
        prediction_choice: Option<String>,
    }

    impl FakePlatform {
        fn record(&self, call: &str, detail: &str) -> Result<(), PlatformError> {
            self.calls.lock().unwrap().push(format!("{call}:{detail}"));
            if self.fail_on == Some(call) {
                Err(PlatformError::new("fallo simulado"))
            } else {
                Ok(())
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Platform for FakePlatform {
        fn type_text(&self, text: &str) -> PlatformResult {
            self.record("type", text)
        }
        fn press_keys(&self, combo: &KeyCombo) -> PlatformResult {
            self.record("keys", &combo.to_string())
        }
        fn paste_text(&self, text: &str) -> PlatformResult {
            self.record("paste", text)
        }
        fn transform_selection(&self, mode: TextTransform) -> PlatformResult {
            self.record("transform", &format!("{mode:?}"))
        }
        fn open_url(&self, url: &str) -> PlatformResult {
            self.record("url", url)
        }
        fn launch_program(&self, program: &str, args: &str) -> PlatformResult {
            self.record("run", &format!("{program} {args}"))
        }
        fn wait_key_up(&self, key: &str) -> PlatformResult {
            self.record("waitKeyUp", key)
        }
        fn clipboard_save(&self) -> Result<String, PlatformError> {
            self.record("clipboardSave", "")?;
            Ok("1".into())
        }
        fn clipboard_restore(&self, id: &str) -> PlatformResult {
            self.record("clipboardRestore", id)
        }
        fn clipboard_set(&self, text: &str) -> PlatformResult {
            self.record("clipboardSet", text)
        }
        fn clipboard_get(&self) -> Option<String> {
            None
        }
        fn copy_selection(&self) -> Result<Option<String>, PlatformError> {
            self.record("copySelection", "")?;
            Ok(self.selection.clone())
        }
        fn replace_selection(&self, text: &str) -> PlatformResult {
            self.record("replaceSelection", text)
        }
        fn check_word(&self, word: &str) -> Result<crate::WordCheck, PlatformError> {
            match self.spell_words.iter().find(|(bad, _)| *bad == word) {
                Some((_, suggestions)) => Ok(crate::WordCheck {
                    misspelled: true,
                    suggestions: suggestions.iter().map(|item| item.to_string()).collect(),
                }),
                None => Ok(crate::WordCheck {
                    misspelled: false,
                    suggestions: Vec::new(),
                }),
            }
        }
        fn review_spell(
            &self,
            issues: &[crate::SpellIssueView],
        ) -> Result<Option<Vec<Option<String>>>, PlatformError> {
            let words: Vec<&str> = issues.iter().map(|issue| issue.word.as_str()).collect();
            self.record("review", &words.join(","))?;
            Ok(self.review_choices.clone())
        }
        fn choose_prediction(
            &self,
            prefix: &str,
            options: &[String],
        ) -> Result<Option<String>, PlatformError> {
            self.record("prediction", &format!("{prefix}:{}", options.join(",")))?;
            Ok(self.prediction_choice.clone())
        }
    }

    fn fake() -> Arc<FakePlatform> {
        Arc::new(FakePlatform::default())
    }

    fn as_platform(platform: &Arc<FakePlatform>) -> Arc<dyn Platform> {
        platform.clone()
    }

    fn cancel() -> Arc<CancelFlag> {
        Arc::new(CancelFlag::new())
    }

    #[test]
    fn runs_actions_in_order() {
        let platform = fake();
        let actions = vec![
            Action::TypeText {
                text: "hola".into(),
            },
            Action::SendKeys {
                keys: "Ctrl+S".into(),
            },
            Action::Wait { ms: 5 },
            Action::OpenUrl {
                url: "https://example.com".into(),
            },
            Action::RunProgram {
                program: "notepad.exe".into(),
                args: "nota.txt".into(),
            },
            Action::TransformSelection {
                mode: TextTransform::Upper,
            },
            Action::PasteText { text: "fin".into() },
        ];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "type:hola",
                "keys:Ctrl+S",
                "url:https://example.com",
                "run:notepad.exe nota.txt",
                "transform:Upper",
                "paste:fin",
            ]
        );
    }

    #[test]
    fn stops_at_the_first_platform_error() {
        let platform = Arc::new(FakePlatform {
            fail_on: Some("type"),
            ..FakePlatform::default()
        });
        let actions = vec![
            Action::TypeText {
                text: "hola".into(),
            },
            Action::OpenUrl {
                url: "https://example.com".into(),
            },
        ];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        assert!(matches!(error, RunError::Platform(_)));
        assert_eq!(platform.calls(), vec!["type:hola"]);
    }

    #[test]
    fn invalid_keys_are_reported_before_touching_the_system() {
        let platform = fake();
        let actions = vec![Action::SendKeys {
            keys: "Nope".into(),
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        assert!(error.to_string().contains("Teclas inválidas"));
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn run_script_action_reports_missing_scripts() {
        let platform = fake();
        let actions = vec![Action::RunScript {
            script_id: "s1".into(),
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        assert!(error.to_string().contains("ya no existe"));
    }

    #[test]
    fn run_script_action_runs_and_reports_errors_with_script_name() {
        let platform = fake();
        let scripts = vec![Script {
            id: "s1".into(),
            name: "Ejemplo".into(),
            code: "sendText(\"hola\");".into(),
        }];
        let actions = vec![Action::RunScript {
            script_id: "s1".into(),
        }];
        run_actions(&actions, &scripts, &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(platform.calls(), vec!["type:hola"]);

        let broken = vec![Script {
            id: "s2".into(),
            name: "Roto".into(),
            code: "noExiste();".into(),
        }];
        let error = run_actions(
            &[Action::RunScript {
                script_id: "s2".into(),
            }],
            &broken,
            &as_platform(&platform),
            &cancel(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Script «Roto»"));
        assert!(error.to_string().contains("línea 1"));
    }

    #[test]
    fn cancel_interrupts_a_wait() {
        let platform = fake();
        let cancel = Arc::new(CancelFlag::new());
        let waker = cancel.clone();
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            waker.cancel();
        });
        let actions = vec![
            Action::Wait { ms: 20_000 },
            Action::TypeText {
                text: "nunca".into(),
            },
        ];
        let started = Instant::now();
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel).unwrap_err();
        handle.join().unwrap();
        assert_eq!(error, RunError::Cancelled);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(platform.calls().is_empty());
    }

    #[test]
    fn spell_check_auto_replaces_with_first_suggestion_and_restores_clipboard() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Hola holaa.".into()),
            spell_words: vec![("holaa", vec!["hola", "holaaa"])],
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Auto,
        }];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "replaceSelection:Hola hola.",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_auto_skips_replace_when_text_is_clean() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Hola mundo".into()),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Auto,
        }];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );
    }

    #[test]
    fn spell_check_without_selection_restores_clipboard_and_shows_notice() {
        let platform = fake();
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Auto,
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("seleccionado")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            platform.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );
    }

    #[test]
    fn spell_check_restores_clipboard_when_copy_fails() {
        let platform = Arc::new(FakePlatform {
            fail_on: Some("copySelection"),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Auto,
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        assert!(matches!(error, RunError::Platform(_)));
        assert_eq!(
            platform.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );
    }

    #[test]
    fn spell_check_review_applies_choices_and_restores_clipboard() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Una palbra.".into()),
            spell_words: vec![("palbra", vec!["palabra"])],
            review_choices: Some(vec![Some("palabra".into())]),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Review,
        }];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "review:palbra",
                "replaceSelection:Una palabra.",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_review_cancel_keeps_text_and_restores_clipboard() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Una palbra.".into()),
            spell_words: vec![("palbra", vec!["palabra"])],
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Review,
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("Cancelaste")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "review:palbra",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_review_without_issues_shows_notice() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Hola mundo".into()),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Review,
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("No encontré")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            platform.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );
    }

    #[test]
    fn spell_check_predict_completes_last_word_and_restores_clipboard() {
        let platform = Arc::new(FakePlatform {
            selection: Some("Quiero plasti, ".into()),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Predict,
        }];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "replaceSelection:Quiero plástico, ",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_predict_opens_choices_and_applies_the_selected_option() {
        let platform = Arc::new(FakePlatform {
            selection: Some("plas".into()),
            prediction_choice: Some("plasma".into()),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Predict,
        }];
        run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "prediction:plas:plástico,plasma",
                "replaceSelection:plasma",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_predict_cancel_keeps_text_and_restores_clipboard() {
        let platform = Arc::new(FakePlatform {
            selection: Some("plas".into()),
            ..FakePlatform::default()
        });
        let actions = vec![Action::SpellCheck {
            mode: SpellCheckMode::Predict,
        }];
        let error = run_actions(&actions, &[], &as_platform(&platform), &cancel()).unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("Cancelaste")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            platform.calls(),
            vec![
                "clipboardSave:",
                "copySelection:",
                "prediction:plas:plástico,plasma",
                "clipboardRestore:1",
            ]
        );
    }

    #[test]
    fn spell_check_predict_explains_complete_words_and_missing_matches() {
        let complete = Arc::new(FakePlatform {
            selection: Some("casa".into()),
            ..FakePlatform::default()
        });
        let error = run_actions(
            &[Action::SpellCheck {
                mode: SpellCheckMode::Predict,
            }],
            &[],
            &as_platform(&complete),
            &cancel(),
        )
        .unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("completa")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            complete.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );

        let missing = Arc::new(FakePlatform {
            selection: Some("zzzz".into()),
            ..FakePlatform::default()
        });
        let error = run_actions(
            &[Action::SpellCheck {
                mode: SpellCheckMode::Predict,
            }],
            &[],
            &as_platform(&missing),
            &cancel(),
        )
        .unwrap_err();
        match error {
            RunError::Notice(message) => assert!(message.contains("No encontré")),
            other => panic!("esperaba aviso, llegó {other:?}"),
        }
        assert_eq!(
            missing.calls(),
            vec!["clipboardSave:", "copySelection:", "clipboardRestore:1"]
        );
    }

    #[test]
    fn expansion_erases_types_and_restores_space() {
        let platform = fake();
        let found = ExpansionMatch {
            automation_id: "a1".into(),
            erase: 3,
            terminator: ' ',
        };
        let actions = vec![Action::TypeText {
            text: "Gracias".into(),
        }];
        run_expansion(&found, &actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "keys:Backspace",
                "keys:Backspace",
                "keys:Backspace",
                "type:Gracias",
                "type: ",
            ]
        );
    }

    #[test]
    fn expansion_with_enter_terminator_presses_enter() {
        let platform = fake();
        let found = ExpansionMatch {
            automation_id: "a1".into(),
            erase: 2,
            terminator: '\n',
        };
        let actions = vec![Action::TypeText {
            text: "Listo".into(),
        }];
        run_expansion(&found, &actions, &[], &as_platform(&platform), &cancel()).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "keys:Backspace",
                "keys:Backspace",
                "type:Listo",
                "keys:Enter",
            ]
        );
    }
}
