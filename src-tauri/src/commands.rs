use atajo_core::model::{Config, Script};
use atajo_core::validation::{validate, Issue, ValidationReport};
use atajo_platform_windows::{
    cancel_capture as stop_capture, capture_hotkey as capture_next_hotkey, CaptureOutcome,
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::state::{
    publish, read_config, snapshot, sync_platform, write_config, AppState, Snapshot,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOutcome {
    pub saved: bool,
    pub issues: Vec<Issue>,
    pub snapshot: Snapshot,
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    snapshot(&state)
}

#[tauri::command]
pub fn validate_config(config: Config) -> ValidationReport {
    validate(&config)
}

#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: Config,
) -> Result<SaveOutcome, String> {
    persist(&app, &state, config)
}

#[tauri::command]
pub fn set_automation_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<SaveOutcome, String> {
    let mut config = read_config(&state).clone();
    let Some(automation) = config.automations.iter_mut().find(|item| item.id == id) else {
        return Err("La automatización ya no existe".into());
    };
    automation.enabled = enabled;
    persist(&app, &state, config)
}

#[tauri::command]
pub fn save_scripts(
    app: AppHandle,
    state: State<'_, AppState>,
    scripts: Vec<Script>,
) -> Result<SaveOutcome, String> {
    let mut config = read_config(&state).clone();
    config.scripts = scripts;
    persist(&app, &state, config)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureResponse {
    pub status: String,
    pub combo: Option<String>,
    pub message: Option<String>,
}

impl CaptureResponse {
    fn new(status: &str, combo: Option<String>, message: Option<String>) -> Self {
        Self {
            status: status.into(),
            combo,
            message,
        }
    }
}

#[tauri::command]
pub async fn capture_hotkey() -> CaptureResponse {
    let outcome = tauri::async_runtime::spawn_blocking(capture_next_hotkey).await;
    match outcome {
        Ok(CaptureOutcome::Captured(combo)) => CaptureResponse::new("ok", Some(combo), None),
        Ok(CaptureOutcome::Cancelled) => CaptureResponse::new("cancelled", None, None),
        Ok(CaptureOutcome::Unsupported) => CaptureResponse::new(
            "unsupported",
            None,
            Some("Esa tecla no se puede usar en un atajo.".into()),
        ),
        Ok(CaptureOutcome::Timeout) => CaptureResponse::new(
            "timeout",
            None,
            Some("No escuché ninguna tecla a tiempo. Intentá de nuevo.".into()),
        ),
        Ok(CaptureOutcome::Failed(message)) => CaptureResponse::new("failed", None, Some(message)),
        Err(err) => CaptureResponse::new(
            "failed",
            None,
            Some(format!("No pude capturar la tecla: {err}")),
        ),
    }
}

#[tauri::command]
pub fn cancel_capture() {
    stop_capture();
}

#[tauri::command]
pub fn run_automation(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.engine.run_manual(&id)
}

#[tauri::command]
pub fn resolve_spell_review(
    state: State<'_, AppState>,
    id: u64,
    choices: Option<Vec<Option<String>>>,
) {
    state.spell_reviews.resolve(id, choices);
}

#[tauri::command]
pub fn resolve_prediction(state: State<'_, AppState>, id: u64, choice: Option<String>) {
    state.spell_reviews.resolve_prediction(id, choice);
}

#[tauri::command]
pub fn set_paused(state: State<'_, AppState>, paused: bool) -> Snapshot {
    state.engine.set_paused(paused);
    snapshot(&state)
}

#[tauri::command]
pub fn set_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<Snapshot, String> {
    state
        .platform
        .set_autostart(enabled)
        .map_err(|err| err.to_string())?;
    let updated = {
        let mut config = write_config(&state);
        config.settings.launch_at_startup = enabled;
        config.clone()
    };
    state.store.save(&updated).map_err(|err| err.to_string())?;
    Ok(publish(&app, &state))
}

fn persist(app: &AppHandle, state: &AppState, config: Config) -> Result<SaveOutcome, String> {
    let report = validate(&config);
    if !report.is_valid() {
        return Ok(SaveOutcome {
            saved: false,
            issues: report.issues,
            snapshot: snapshot(state),
        });
    }
    state.store.save(&config).map_err(|err| err.to_string())?;
    *write_config(state) = config;
    sync_platform(state);
    let snapshot = publish(app, state);
    Ok(SaveOutcome {
        saved: true,
        issues: Vec::new(),
        snapshot,
    })
}
