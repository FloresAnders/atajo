#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod expansion_hook;
#[cfg(windows)]
mod hotkeys;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod spell;

#[cfg(windows)]
pub use capture::{cancel_capture, capture_hotkey, CaptureOutcome};
#[cfg(windows)]
pub use platform::WindowsPlatform;
