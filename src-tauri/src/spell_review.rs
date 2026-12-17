use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use atajo_platform::{PlatformError, SpellIssueView};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

const REVIEW_TIMEOUT: Duration = Duration::from_secs(300);

type Choices = Vec<Option<String>>;
type PendingReviews = Mutex<HashMap<u64, Sender<Option<Choices>>>>;
type PendingPredictions = Mutex<HashMap<u64, Sender<Option<String>>>>;

#[derive(Default)]
pub struct SpellReviews {
    next: AtomicU64,
    pending: PendingReviews,
    pending_predictions: PendingPredictions,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewPayload {
    id: u64,
    issues: Vec<SpellIssueView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PredictionPayload {
    id: u64,
    prefix: String,
    options: Vec<String>,
}

impl SpellReviews {
    pub fn present(
        &self,
        app: &AppHandle,
        issues: &[SpellIssueView],
    ) -> Result<Option<Choices>, PlatformError> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (sender, receiver) = mpsc::channel();
        lock(&self.pending).insert(id, sender);
        let payload = ReviewPayload {
            id,
            issues: issues.to_vec(),
        };
        let handle = app.clone();
        let queued = app.run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let _ = handle.emit("spell-review", &payload);
        });
        if let Err(err) = queued {
            lock(&self.pending).remove(&id);
            return Err(PlatformError::new(format!(
                "No pude abrir la ventana de revisión: {err}"
            )));
        }
        let answer = receiver.recv_timeout(REVIEW_TIMEOUT);
        lock(&self.pending).remove(&id);
        match answer {
            Ok(choices) => Ok(choices),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(PlatformError::new(
                "La revisión ortográfica tardó demasiado y se canceló.",
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    pub fn present_prediction(
        &self,
        app: &AppHandle,
        prefix: &str,
        options: &[String],
    ) -> Result<Option<String>, PlatformError> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (sender, receiver) = mpsc::channel();
        lock(&self.pending_predictions).insert(id, sender);
        let payload = PredictionPayload {
            id,
            prefix: prefix.to_string(),
            options: options.to_vec(),
        };
        let handle = app.clone();
        let queued = app.run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let _ = handle.emit("prediction-choice", &payload);
        });
        if let Err(err) = queued {
            lock(&self.pending_predictions).remove(&id);
            return Err(PlatformError::new(format!(
                "No pude abrir la ventana de predicción: {err}"
            )));
        }
        let answer = receiver.recv_timeout(REVIEW_TIMEOUT);
        lock(&self.pending_predictions).remove(&id);
        match answer {
            Ok(choice) => Ok(choice),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(PlatformError::new(
                "La predicción de palabras tardó demasiado y se canceló.",
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    pub fn resolve(&self, id: u64, choices: Option<Choices>) {
        if let Some(sender) = lock(&self.pending).remove(&id) {
            let _ = sender.send(choices);
        }
    }

    pub fn resolve_prediction(&self, id: u64, choice: Option<String>) {
        if let Some(sender) = lock(&self.pending_predictions).remove(&id) {
            let _ = sender.send(choice);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}
