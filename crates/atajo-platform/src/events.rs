use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerEvent {
    Hotkey {
        automation_id: String,
    },
    Expansion {
        automation_id: String,
        erase: usize,
        terminator: char,
    },
}

pub type TriggerSink = Arc<dyn Fn(TriggerEvent) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub automation_id: String,
    pub combo: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflict {
    pub automation_id: String,
    pub message: String,
}
