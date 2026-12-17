use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

use atajo_core::model::{Config, Trigger};
use atajo_core::store::ConfigStore;
use atajo_platform::HotkeyBinding;
use atajo_platform_windows::WindowsPlatform;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::engine::{Engine, EngineStatus};
use crate::spell_review::SpellReviews;
use crate::tray;

pub struct AppState {
    pub store: ConfigStore,
    pub config: Arc<RwLock<Config>>,
    pub platform: Arc<WindowsPlatform>,
    pub engine: Arc<Engine>,
    pub spell_reviews: Arc<SpellReviews>,
    pub hotkey_errors: Mutex<HashMap<String, String>>,
    pub startup_warning: Mutex<Option<String>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub config: Config,
    pub status: EngineStatus,
    pub hotkey_errors: HashMap<String, String>,
    pub startup_warning: Option<String>,
    pub data_path: String,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn read_config(state: &AppState) -> RwLockReadGuard<'_, Config> {
    state.config.read().unwrap_or_else(|err| err.into_inner())
}

pub fn write_config(state: &AppState) -> RwLockWriteGuard<'_, Config> {
    state.config.write().unwrap_or_else(|err| err.into_inner())
}

pub fn snapshot(state: &AppState) -> Snapshot {
    Snapshot {
        config: read_config(state).clone(),
        status: state.engine.status(),
        hotkey_errors: lock(&state.hotkey_errors).clone(),
        startup_warning: lock(&state.startup_warning).clone(),
        data_path: state.store.path().display().to_string(),
    }
}

pub fn sync_platform(state: &AppState) {
    let (bindings, expansions) = {
        let config = read_config(state);
        let mut bindings = Vec::new();
        let mut expansions = Vec::new();
        for automation in &config.automations {
            if !automation.enabled {
                continue;
            }
            match &automation.trigger {
                Trigger::Hotkey { combo } => bindings.push(HotkeyBinding {
                    automation_id: automation.id.clone(),
                    combo: combo.clone(),
                }),
                Trigger::TextExpansion { .. } => expansions.push(automation.clone()),
                Trigger::Manual => {}
            }
        }
        (bindings, expansions)
    };

    let conflicts = state.platform.bind_hotkeys(&bindings);
    state.platform.set_expansion_rules(expansions);
    *lock(&state.hotkey_errors) = conflicts
        .into_iter()
        .map(|conflict| (conflict.automation_id, conflict.message))
        .collect();
}

pub fn publish(app: &AppHandle, state: &AppState) -> Snapshot {
    let snapshot = snapshot(state);
    let _ = app.emit("snapshot", &snapshot);
    tray::refresh(app, &snapshot);
    snapshot
}
