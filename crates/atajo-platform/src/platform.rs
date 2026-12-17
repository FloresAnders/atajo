use atajo_core::keys::KeyCombo;
use atajo_core::transform::TextTransform;

use crate::spell::{SpellIssueView, WordCheck};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PlatformError(pub String);

impl PlatformError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

pub type PlatformResult = Result<(), PlatformError>;

pub trait Platform: Send + Sync {
    fn type_text(&self, text: &str) -> PlatformResult;
    fn press_keys(&self, combo: &KeyCombo) -> PlatformResult;
    fn paste_text(&self, text: &str) -> PlatformResult;
    fn transform_selection(&self, mode: TextTransform) -> PlatformResult;
    fn open_url(&self, url: &str) -> PlatformResult;
    fn launch_program(&self, program: &str, args: &str) -> PlatformResult;
    fn wait_key_up(&self, key: &str) -> PlatformResult;
    fn clipboard_save(&self) -> Result<String, PlatformError>;
    fn clipboard_restore(&self, id: &str) -> PlatformResult;
    fn clipboard_set(&self, text: &str) -> PlatformResult;
    fn clipboard_get(&self) -> Option<String>;
    fn copy_selection(&self) -> Result<Option<String>, PlatformError>;
    fn replace_selection(&self, text: &str) -> PlatformResult;
    fn check_word(&self, word: &str) -> Result<WordCheck, PlatformError>;
    fn review_spell(
        &self,
        issues: &[SpellIssueView],
    ) -> Result<Option<Vec<Option<String>>>, PlatformError>;
    fn choose_prediction(
        &self,
        prefix: &str,
        options: &[String],
    ) -> Result<Option<String>, PlatformError>;
}
