#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod engine;
mod spell_review;
mod state;
mod tray;

use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};

use atajo_core::model::Config;
use atajo_core::store::ConfigStore;
use atajo_platform::{Platform, TriggerSink};
use atajo_platform_windows::WindowsPlatform;
use tauri::Manager;

use crate::engine::{ChangeHook, Command, Engine};
use crate::spell_review::SpellReviews;
use crate::state::{lock, publish, sync_platform, AppState};

fn main() {
    tauri::Builder::default()
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            let store = ConfigStore::new(data_dir.join("config.json"));

            let mut startup_warning = None;
            let loaded = match store.load() {
                Ok(Some(config)) => config,
                Ok(None) => Config::default(),
                Err(err) => {
                    startup_warning = Some(match store.quarantine() {
                        Ok(backup) => format!(
                            "{err}. Guardé el archivo anterior en {} y empecé de cero.",
                            backup.display()
                        ),
                        Err(_) => format!("{err}. Empecé con una configuración vacía."),
                    });
                    Config::default()
                }
            };

            let config = Arc::new(RwLock::new(loaded));
            let (commands_tx, commands_rx) = mpsc::channel::<Command>();
            let relay = Mutex::new(commands_tx.clone());
            let sink: TriggerSink = Arc::new(move |event| {
                let _ = lock(&relay).send(Command::Trigger(event));
            });
            let platform = Arc::new(WindowsPlatform::new(sink)?);
            let spell_reviews = Arc::new(SpellReviews::default());
            {
                let reviews = spell_reviews.clone();
                let review_handle = handle.clone();
                platform.set_spell_reviewer(Arc::new(move |issues| {
                    reviews.present(&review_handle, issues)
                }));
            }
            {
                let reviews = spell_reviews.clone();
                let prediction_handle = handle.clone();
                platform.set_spell_predictor(Arc::new(move |prefix, options| {
                    reviews.present_prediction(&prediction_handle, prefix, options)
                }));
            }

            let publisher = handle.clone();
            let notify: ChangeHook = Arc::new(move || {
                if let Some(state) = publisher.try_state::<AppState>() {
                    publish(&publisher, &state);
                }
            });
            let action_platform: Arc<dyn Platform> = platform.clone();
            let engine = Arc::new(Engine::start(
                config.clone(),
                action_platform,
                commands_tx,
                commands_rx,
                notify,
            )?);

            app.manage(AppState {
                store,
                config,
                platform: platform.clone(),
                engine,
                spell_reviews,
                hotkey_errors: Mutex::new(HashMap::new()),
                startup_warning: Mutex::new(startup_warning),
            });
            tray::build(&handle)?;

            let state = handle.state::<AppState>();
            sync_platform(&state);
            let launch_at_startup = state
                .config
                .read()
                .unwrap_or_else(|err| err.into_inner())
                .settings
                .launch_at_startup;
            if let Err(err) = platform.set_autostart(launch_at_startup) {
                let mut warning = lock(&state.startup_warning);
                *warning = Some(match warning.take() {
                    Some(previous) => format!("{previous} {err}"),
                    None => err.to_string(),
                });
            }
            publish(&handle, &state);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::validate_config,
            commands::save_config,
            commands::save_scripts,
            commands::capture_hotkey,
            commands::cancel_capture,
            commands::set_automation_enabled,
            commands::run_automation,
            commands::resolve_spell_review,
            commands::resolve_prediction,
            commands::set_paused,
            commands::set_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("no pude iniciar Atajo");
}
