use std::sync::Arc;
use std::time::{Duration, Instant};

use atajo_core::keys::KeyCombo;
use atajo_core::transform::TextTransform;
use rhai::{Dynamic, Engine, EvalAltResult, Position};

use crate::cancel::CancelFlag;
use crate::platform::Platform;

const MAX_OPERATIONS: u64 = 100_000;
const MAX_CALL_LEVELS: usize = 32;
const MAX_EXPR_DEPTH: usize = 32;
const MAX_SCRIPT_TIME: Duration = Duration::from_secs(30);
const CLIPBOARD_POLL: Duration = Duration::from_millis(25);

pub fn run_script(
    source: &str,
    platform: Arc<dyn Platform>,
    cancel: Arc<CancelFlag>,
) -> Result<(), String> {
    let mut engine = Engine::new();
    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(MAX_CALL_LEVELS);
    engine.set_max_expr_depths(MAX_EXPR_DEPTH, MAX_EXPR_DEPTH);
    engine.set_max_string_size(100_000);
    engine.set_max_array_size(10_000);
    engine.set_max_map_size(1_000);

    let deadline = Instant::now() + MAX_SCRIPT_TIME;
    engine.on_progress(move |_| {
        (Instant::now() > deadline)
            .then(|| Dynamic::from("El script tardó demasiado y lo detuve".to_string()))
    });

    register_api(&mut engine, platform, cancel, deadline);

    let ast = engine.compile(source).map_err(|err| {
        let line = err.position().line().unwrap_or(0);
        format!("Error de sintaxis en la línea {line}: {err}")
    })?;
    engine
        .eval_ast::<Dynamic>(&ast)
        .map(|_| ())
        .map_err(format_runtime_error)
}

fn format_runtime_error(err: Box<EvalAltResult>) -> String {
    match err.position().line() {
        Some(line) => format!("línea {line}: {err}"),
        None => err.to_string(),
    }
}

fn runtime_error(message: impl Into<String>) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(
        Dynamic::from(message.into()),
        Position::NONE,
    ))
}

fn register_api(
    engine: &mut Engine,
    platform: Arc<dyn Platform>,
    cancel: Arc<CancelFlag>,
    deadline: Instant,
) {
    let platform_for_wait = platform.clone();
    engine.register_fn(
        "waitKeyUp",
        move |key: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_wait
                .wait_key_up(&key)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_keys = platform.clone();
    engine.register_fn(
        "sendKeys",
        move |combo: String| -> Result<(), Box<EvalAltResult>> {
            let parsed = KeyCombo::keys(&combo)
                .map_err(|err| runtime_error(format!("Teclas inválidas: {err}")))?;
            platform_for_keys
                .press_keys(&parsed)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_text = platform.clone();
    engine.register_fn(
        "sendText",
        move |text: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_text
                .type_text(&text)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let cancel_for_sleep = cancel.clone();
    engine.register_fn("sleep", move |ms: i64| -> Result<(), Box<EvalAltResult>> {
        sleep_checked(ms, deadline, &cancel_for_sleep).map_err(runtime_error)
    });

    let platform_for_save = platform.clone();
    engine.register_fn(
        "clipboardSave",
        move || -> Result<String, Box<EvalAltResult>> {
            platform_for_save
                .clipboard_save()
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_restore = platform.clone();
    engine.register_fn(
        "clipboardRestore",
        move |id: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_restore
                .clipboard_restore(&id)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_set = platform.clone();
    engine.register_fn(
        "clipboardSet",
        move |text: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_set
                .clipboard_set(&text)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_get = platform.clone();
    engine.register_fn("clipboardGet", move || -> String {
        platform_for_get.clipboard_get().unwrap_or_default()
    });

    let platform_for_clipboard_wait = platform.clone();
    let cancel_for_clipboard_wait = cancel.clone();
    engine.register_fn(
        "clipboardWait",
        move |ms: i64| -> Result<String, Box<EvalAltResult>> {
            clipboard_wait(
                ms,
                deadline,
                platform_for_clipboard_wait.as_ref(),
                &cancel_for_clipboard_wait,
            )
            .map_err(runtime_error)
        },
    );

    engine.register_fn("upper", |text: String| TextTransform::Upper.apply(&text));
    engine.register_fn("lower", |text: String| TextTransform::Lower.apply(&text));

    let platform_for_url = platform.clone();
    engine.register_fn(
        "openUrl",
        move |url: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_url
                .open_url(&url)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_program = platform.clone();
    engine.register_fn(
        "runProgram",
        move |program: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_program
                .launch_program(&program, "")
                .map_err(|err| runtime_error(err.to_string()))
        },
    );

    let platform_for_program_args = platform;
    engine.register_fn(
        "runProgram",
        move |program: String, args: String| -> Result<(), Box<EvalAltResult>> {
            platform_for_program_args
                .launch_program(&program, &args)
                .map_err(|err| runtime_error(err.to_string()))
        },
    );
}

fn duration_from_ms(ms: i64) -> Result<Duration, String> {
    u64::try_from(ms)
        .map(Duration::from_millis)
        .map_err(|_| "Los milisegundos no pueden ser negativos".to_string())
}

fn sleep_checked(ms: i64, deadline: Instant, cancel: &CancelFlag) -> Result<(), String> {
    let duration = duration_from_ms(ms)?;
    if Instant::now() + duration > deadline {
        return Err("El script supera el tiempo máximo permitido".to_string());
    }
    if cancel.sleep_interruptible(duration) {
        return Err("Ejecución cancelada".to_string());
    }
    Ok(())
}

fn clipboard_wait(
    ms: i64,
    deadline: Instant,
    platform: &dyn Platform,
    cancel: &CancelFlag,
) -> Result<String, String> {
    let until = (Instant::now() + duration_from_ms(ms)?).min(deadline);
    loop {
        if let Some(text) = platform.clipboard_get() {
            return Ok(text);
        }
        let now = Instant::now();
        if now >= until {
            return Ok(String::new());
        }
        let step = (until - now).min(CLIPBOARD_POLL);
        if cancel.sleep_interruptible(step) {
            return Err("Ejecución cancelada".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    use atajo_core::keys::Key;

    use crate::platform::{PlatformError, PlatformResult};

    #[derive(Default)]
    struct FakePlatform {
        calls: Mutex<Vec<String>>,
        clipboard: Mutex<Option<String>>,
        copied: Option<String>,
        saved: Mutex<HashMap<String, Option<String>>>,
    }

    impl FakePlatform {
        fn with_copy(text: Option<&str>) -> Self {
            Self {
                copied: text.map(str::to_string),
                clipboard: Mutex::new(Some("original".to_string())),
                ..Self::default()
            }
        }

        fn record(&self, call: String) {
            self.calls.lock().unwrap().push(call);
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Platform for FakePlatform {
        fn type_text(&self, text: &str) -> PlatformResult {
            self.record(format!("type:{text}"));
            Ok(())
        }

        fn press_keys(&self, combo: &KeyCombo) -> PlatformResult {
            let label = combo.to_string();
            self.record(format!("keys:{label}"));
            if label == "Ctrl+C" {
                if let Some(text) = &self.copied {
                    *self.clipboard.lock().unwrap() = Some(text.clone());
                }
            }
            Ok(())
        }

        fn paste_text(&self, text: &str) -> PlatformResult {
            self.record(format!("paste:{text}"));
            Ok(())
        }

        fn transform_selection(&self, mode: TextTransform) -> PlatformResult {
            self.record(format!("transform:{mode:?}"));
            Ok(())
        }

        fn open_url(&self, url: &str) -> PlatformResult {
            self.record(format!("url:{url}"));
            Ok(())
        }

        fn launch_program(&self, program: &str, args: &str) -> PlatformResult {
            self.record(format!("run:{program} {args}"));
            Ok(())
        }

        fn wait_key_up(&self, key: &str) -> PlatformResult {
            self.record(format!("waitKeyUp:{key}"));
            Ok(())
        }

        fn clipboard_save(&self) -> Result<String, PlatformError> {
            self.record("clipboardSave".into());
            let id = format!("saved-{}", self.saved.lock().unwrap().len() + 1);
            let current = self.clipboard.lock().unwrap().clone();
            self.saved.lock().unwrap().insert(id.clone(), current);
            Ok(id)
        }

        fn clipboard_restore(&self, id: &str) -> PlatformResult {
            self.record(format!("clipboardRestore:{id}"));
            let saved = self.saved.lock().unwrap().remove(id);
            match saved {
                Some(value) => {
                    *self.clipboard.lock().unwrap() = value;
                    Ok(())
                }
                None => Err(PlatformError::new("portapapeles desconocido")),
            }
        }

        fn clipboard_set(&self, text: &str) -> PlatformResult {
            self.record(format!("clipboardSet:{text}"));
            *self.clipboard.lock().unwrap() = (!text.is_empty()).then(|| text.to_string());
            Ok(())
        }

        fn clipboard_get(&self) -> Option<String> {
            self.clipboard.lock().unwrap().clone()
        }

        fn copy_selection(&self) -> Result<Option<String>, PlatformError> {
            self.record("copySelection".into());
            Ok(self.copied.clone())
        }

        fn replace_selection(&self, text: &str) -> PlatformResult {
            self.record(format!("replaceSelection:{text}"));
            Ok(())
        }

        fn check_word(&self, _word: &str) -> Result<crate::WordCheck, PlatformError> {
            Ok(crate::WordCheck {
                misspelled: false,
                suggestions: Vec::new(),
            })
        }

        fn review_spell(
            &self,
            _issues: &[crate::SpellIssueView],
        ) -> Result<Option<Vec<Option<String>>>, PlatformError> {
            Ok(None)
        }
        fn choose_prediction(
            &self,
            _prefix: &str,
            _options: &[String],
        ) -> Result<Option<String>, PlatformError> {
            Ok(None)
        }
    }

    fn run(source: &str, platform: &Arc<FakePlatform>) -> Result<(), String> {
        let platform: Arc<dyn Platform> = platform.clone();
        run_script(source, platform, Arc::new(CancelFlag::new()))
    }

    const UPPER_SCRIPT: &str = r#"// Copia el texto seleccionado, lo pasa a MAYÚSCULAS y lo reemplaza.
// Devuelve tu portapapeles original al terminar.

waitKeyUp("Ctrl");
waitKeyUp("Alt");

let guardado = clipboardSave();
clipboardSet("");
sendKeys("Ctrl+C");

let texto = clipboardWait(2000);
if texto != "" {
    sendText(upper(texto));
    sleep(200);
}

clipboardRestore(guardado);
"#;

    #[test]
    fn runs_selection_uppercase_script() {
        let platform = Arc::new(FakePlatform::with_copy(Some("hola ñandú")));
        run(UPPER_SCRIPT, &platform).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "waitKeyUp:Ctrl",
                "waitKeyUp:Alt",
                "clipboardSave",
                "clipboardSet:",
                "keys:Ctrl+C",
                "type:HOLA ÑANDÚ",
                "clipboardRestore:saved-1",
            ]
        );
        assert_eq!(
            platform.clipboard_get().as_deref(),
            Some("original"),
            "el portapapeles original debe quedar restaurado"
        );
    }

    #[test]
    fn restores_clipboard_and_skips_writing_when_nothing_was_copied() {
        let platform = Arc::new(FakePlatform::with_copy(None));
        let source = r#"
let guardado = clipboardSave();
clipboardSet("");
sendKeys("Ctrl+C");
let texto = clipboardWait(40);
if texto != "" {
    sendText(upper(texto));
}
clipboardRestore(guardado);
"#;
        run(source, &platform).unwrap();
        let calls = platform.calls();
        assert!(calls.contains(&"clipboardRestore:saved-1".to_string()));
        assert!(!calls.iter().any(|call| call.starts_with("type:")));
    }

    #[test]
    fn exposes_lower_open_url_and_program_helpers() {
        let platform = Arc::new(FakePlatform::default());
        let source = r#"
sendText(lower("HOLA"));
openUrl("https://example.com");
runProgram("notepad.exe", "notas.txt");
runProgram("calc.exe");
"#;
        run(source, &platform).unwrap();
        assert_eq!(
            platform.calls(),
            vec![
                "type:hola",
                "url:https://example.com",
                "run:notepad.exe notas.txt",
                "run:calc.exe ",
            ]
        );
    }

    #[test]
    fn reports_syntax_errors_with_line() {
        let platform = Arc::new(FakePlatform::default());
        let error = run("let x = ;", &platform).unwrap_err();
        assert!(error.contains("línea 1"), "{error}");
    }

    #[test]
    fn reports_runtime_errors_with_line() {
        let platform = Arc::new(FakePlatform::default());
        let error = run("sendText(\"a\");\nnoExiste();", &platform).unwrap_err();
        assert!(error.contains("línea 2"), "{error}");
    }

    #[test]
    fn stops_infinite_loops() {
        let platform = Arc::new(FakePlatform::default());
        let error = run("loop { }", &platform).unwrap_err();
        assert!(
            error.contains("operaciones") || error.contains("operation"),
            "{error}"
        );
    }

    #[test]
    fn sends_keys_and_waits_with_errors() {
        let platform = Arc::new(FakePlatform::default());
        let error = run("sendKeys(\"Nope\");", &platform).unwrap_err();
        assert!(error.contains("Teclas inválidas"), "{error}");
        let error = run("sleep(-5);", &platform).unwrap_err();
        assert!(error.contains("negativos"), "{error}");
        let combo = KeyCombo::key_only(Key::Enter);
        assert_eq!(combo.to_string(), "Enter");
    }
}
