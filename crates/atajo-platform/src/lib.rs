pub mod cancel;
pub mod events;
pub mod lexicon;
pub mod platform;
pub mod predict;
pub mod runner;
pub mod script;
pub mod spell;

pub use cancel::CancelFlag;
pub use events::{HotkeyBinding, HotkeyConflict, TriggerEvent, TriggerSink};
pub use platform::{Platform, PlatformError, PlatformResult};
pub use predict::{plan_prediction, PredictionError, PredictionPlan};
pub use runner::{run_actions, run_expansion, RunError};
pub use spell::{SpellIssueView, WordCheck};
