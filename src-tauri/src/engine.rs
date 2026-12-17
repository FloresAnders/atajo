use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::thread;

use atajo_core::expansion::ExpansionMatch;
use atajo_core::model::{Action, Config, Script, Trigger};
use atajo_platform::{run_actions, run_expansion, CancelFlag, Platform, RunError, TriggerEvent};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RunOutcome {
    Ok,
    Cancelled,
    Notice { message: String },
    Failed { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInfo {
    pub automation_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub automation_id: String,
    pub name: String,
    pub outcome: RunOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub paused: bool,
    pub running: Option<RunningInfo>,
    pub last_run: Option<RunSummary>,
}

#[derive(Debug, Clone)]
pub enum Command {
    Trigger(TriggerEvent),
    RunManual { automation_id: String },
}

pub type ChangeHook = Arc<dyn Fn() + Send + Sync>;

pub struct Engine {
    commands: Sender<Command>,
    paused: Arc<AtomicBool>,
    cancel: Arc<CancelFlag>,
    status: Arc<Mutex<EngineStatus>>,
    notify: ChangeHook,
}

impl Engine {
    pub fn start(
        config: Arc<RwLock<Config>>,
        platform: Arc<dyn Platform>,
        commands: Sender<Command>,
        inbox: Receiver<Command>,
        notify: ChangeHook,
    ) -> Result<Self, String> {
        let paused = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(CancelFlag::new());
        let status = Arc::new(Mutex::new(EngineStatus {
            paused: false,
            running: None,
            last_run: None,
        }));
        let worker = Worker {
            config,
            platform,
            cancel: cancel.clone(),
            paused: paused.clone(),
            status: status.clone(),
            notify: notify.clone(),
        };
        thread::Builder::new()
            .name("atajo-engine".into())
            .spawn(move || worker.run(inbox))
            .map_err(|err| format!("No pude iniciar el motor: {err}"))?;
        Ok(Self {
            commands,
            paused,
            cancel,
            status,
            notify,
        })
    }

    pub fn status(&self) -> EngineStatus {
        lock(&self.status).clone()
    }

    pub fn set_paused(&self, paused: bool) {
        if self.paused.swap(paused, Ordering::SeqCst) == paused {
            return;
        }
        if paused {
            self.cancel.cancel();
        } else {
            self.cancel.reset();
        }
        lock(&self.status).paused = paused;
        (self.notify)();
    }

    pub fn toggle_paused(&self) {
        self.set_paused(!self.paused.load(Ordering::SeqCst));
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn run_manual(&self, automation_id: &str) -> Result<(), String> {
        if self.is_paused() {
            return Err("El motor está en pausa. Reanudalo para probar automatizaciones.".into());
        }
        self.commands
            .send(Command::RunManual {
                automation_id: automation_id.to_string(),
            })
            .map_err(|_| "El motor no está disponible".to_string())
    }
}

struct Job {
    automation_id: String,
    name: String,
    actions: Vec<Action>,
    scripts: Vec<Script>,
    expansion: Option<ExpansionMatch>,
}

struct Worker {
    config: Arc<RwLock<Config>>,
    platform: Arc<dyn Platform>,
    cancel: Arc<CancelFlag>,
    paused: Arc<AtomicBool>,
    status: Arc<Mutex<EngineStatus>>,
    notify: ChangeHook,
}

impl Worker {
    fn run(self, inbox: Receiver<Command>) {
        while let Ok(command) = inbox.recv() {
            if self.paused.load(Ordering::SeqCst) {
                continue;
            }
            let Some(job) = self.prepare(command) else {
                continue;
            };
            self.execute(job);
        }
    }

    fn prepare(&self, command: Command) -> Option<Job> {
        let config = self.config.read().unwrap_or_else(|err| err.into_inner());
        match command {
            Command::RunManual { automation_id } => find_job(&config, &automation_id, |_| true),
            Command::Trigger(TriggerEvent::Hotkey { automation_id }) => {
                find_job(&config, &automation_id, |trigger| {
                    matches!(trigger, Trigger::Hotkey { .. })
                })
            }
            Command::Trigger(TriggerEvent::Expansion {
                automation_id,
                erase,
                terminator,
            }) => {
                let mut job = find_job(&config, &automation_id, |trigger| {
                    matches!(trigger, Trigger::TextExpansion { .. })
                })?;
                job.expansion = Some(ExpansionMatch {
                    automation_id,
                    erase,
                    terminator,
                });
                Some(job)
            }
        }
    }

    fn execute(&self, job: Job) {
        lock(&self.status).running = Some(RunningInfo {
            automation_id: job.automation_id.clone(),
            name: job.name.clone(),
        });
        (self.notify)();

        let result = match &job.expansion {
            Some(expansion) => run_expansion(
                expansion,
                &job.actions,
                &job.scripts,
                &self.platform,
                &self.cancel,
            ),
            None => run_actions(&job.actions, &job.scripts, &self.platform, &self.cancel),
        };
        let outcome = match result {
            Ok(()) => RunOutcome::Ok,
            Err(RunError::Cancelled) => RunOutcome::Cancelled,
            Err(RunError::Notice(message)) => RunOutcome::Notice { message },
            Err(RunError::Platform(err)) => RunOutcome::Failed {
                message: err.to_string(),
            },
        };

        {
            let mut status = lock(&self.status);
            status.running = None;
            status.last_run = Some(RunSummary {
                automation_id: job.automation_id,
                name: job.name,
                outcome,
            });
        }
        (self.notify)();
    }
}

fn find_job(config: &Config, id: &str, accepts: impl Fn(&Trigger) -> bool) -> Option<Job> {
    let scripts = config.scripts.clone();
    let automation = config
        .automations
        .iter()
        .find(|item| item.id == id && item.enabled && accepts(&item.trigger))?;
    let name = match automation.name.trim() {
        "" => "(sin nombre)".to_string(),
        trimmed => trimmed.to_string(),
    };
    Some(Job {
        automation_id: automation.id.clone(),
        name,
        actions: automation.actions.clone(),
        scripts,
        expansion: None,
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}
