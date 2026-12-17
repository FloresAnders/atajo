use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use arboard::Clipboard;
use atajo_core::keys::{Key, KeyCombo, Modifiers};
use atajo_core::model::Automation;
use atajo_core::transform::TextTransform;
use atajo_platform::{
    HotkeyBinding, HotkeyConflict, Platform, PlatformError, PlatformResult, SpellIssueView,
    TriggerSink, WordCheck,
};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SetForegroundWindow, SW_SHOWNORMAL,
};

use crate::autostart;
use crate::clipboard;
use crate::expansion_hook::ExpansionHook;
use crate::hotkeys::HotkeyService;
use crate::input;

const MODIFIER_WAIT: Duration = Duration::from_secs(2);
const SELECTION_WAIT: Duration = Duration::from_secs(2);
const PASTE_SETTLE: Duration = Duration::from_millis(200);
const SELECTION_POLL: Duration = Duration::from_millis(25);
const FOCUS_SETTLE: Duration = Duration::from_millis(120);

pub struct WindowsPlatform {
    hotkeys: HotkeyService,
    expansion: ExpansionHook,
    clipboard: Mutex<()>,
    snapshots: Mutex<HashMap<u64, clipboard::ClipboardSnapshot>>,
    next_snapshot: AtomicU64,
    focus_target: Mutex<Option<isize>>,
    reviewer: Mutex<Option<SpellReviewer>>,
    predictor: Mutex<Option<SpellPredictor>>,
}

type SpellReviewer = Arc<
    dyn Fn(&[SpellIssueView]) -> Result<Option<Vec<Option<String>>>, PlatformError> + Send + Sync,
>;
type SpellPredictor =
    Arc<dyn Fn(&str, &[String]) -> Result<Option<String>, PlatformError> + Send + Sync>;

impl WindowsPlatform {
    pub fn new(sink: TriggerSink) -> Result<Self, PlatformError> {
        let hotkeys = HotkeyService::start(sink.clone())?;
        let expansion = ExpansionHook::start(sink)?;
        Ok(Self {
            hotkeys,
            expansion,
            clipboard: Mutex::new(()),
            snapshots: Mutex::new(HashMap::new()),
            next_snapshot: AtomicU64::new(0),
            focus_target: Mutex::new(None),
            reviewer: Mutex::new(None),
            predictor: Mutex::new(None),
        })
    }

    pub fn bind_hotkeys(&self, bindings: &[HotkeyBinding]) -> Vec<HotkeyConflict> {
        self.hotkeys.bind(bindings)
    }

    pub fn set_spell_reviewer(&self, reviewer: SpellReviewer) {
        *lock(&self.reviewer) = Some(reviewer);
    }

    pub fn set_spell_predictor(&self, predictor: SpellPredictor) {
        *lock(&self.predictor) = Some(predictor);
    }

    pub fn set_expansion_rules(&self, automations: Vec<Automation>) {
        self.expansion.set_rules(automations);
    }

    pub fn set_autostart(&self, enabled: bool) -> PlatformResult {
        autostart::set(enabled)
    }

    fn clipboard_guard(&self) -> MutexGuard<'_, ()> {
        self.clipboard.lock().unwrap_or_else(|err| err.into_inner())
    }

    fn snapshot_guard(&self) -> MutexGuard<'_, HashMap<u64, clipboard::ClipboardSnapshot>> {
        lock(&self.snapshots)
    }

    fn focus_guard(&self) -> MutexGuard<'_, Option<isize>> {
        lock(&self.focus_target)
    }

    fn restore_focus(&self) -> PlatformResult {
        let Some(target) = *self.focus_guard() else {
            return Ok(());
        };
        if unsafe { GetForegroundWindow() }.0 as isize == target {
            return Ok(());
        }
        if unsafe { SetForegroundWindow(HWND(target as *mut c_void)) }.as_bool() {
            thread::sleep(FOCUS_SETTLE);
            Ok(())
        } else {
            Err(PlatformError::new(
                "No pude volver a la ventana donde estaba el texto seleccionado.",
            ))
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

impl Platform for WindowsPlatform {
    fn type_text(&self, text: &str) -> PlatformResult {
        input::type_text(text)
    }

    fn press_keys(&self, combo: &KeyCombo) -> PlatformResult {
        input::press_keys(combo)
    }

    fn paste_text(&self, text: &str) -> PlatformResult {
        let _guard = self.clipboard_guard();
        set_clipboard_text(text)?;
        input::press_keys(&ctrl_letter('V'))
    }

    fn transform_selection(&self, mode: TextTransform) -> PlatformResult {
        let _guard = self.clipboard_guard();
        input::wait_modifiers_released(MODIFIER_WAIT);
        let snapshot = clipboard::ClipboardSnapshot::capture()?;
        let outcome = transform_selection_inner(mode);
        outcome.and(snapshot.restore())
    }

    fn wait_key_up(&self, key: &str) -> PlatformResult {
        input::wait_key_up(key)
    }

    fn clipboard_save(&self) -> Result<String, PlatformError> {
        let _guard = self.clipboard_guard();
        let snapshot = clipboard::ClipboardSnapshot::capture()?;
        let id = self.next_snapshot.fetch_add(1, Ordering::SeqCst) + 1;
        self.snapshot_guard().insert(id, snapshot);
        Ok(id.to_string())
    }

    fn clipboard_restore(&self, id: &str) -> PlatformResult {
        let parsed = id.trim().parse::<u64>().map_err(|_| {
            PlatformError::new(format!("No conozco el portapapeles guardado «{id}»"))
        })?;
        let _guard = self.clipboard_guard();
        let snapshot = self.snapshot_guard().remove(&parsed).ok_or_else(|| {
            PlatformError::new(format!(
                "El portapapeles guardado «{id}» ya no está disponible"
            ))
        })?;
        snapshot.restore()
    }

    fn clipboard_set(&self, text: &str) -> PlatformResult {
        let _guard = self.clipboard_guard();
        set_clipboard_text(text)
    }

    fn clipboard_get(&self) -> Option<String> {
        clipboard::read_text()
    }

    fn copy_selection(&self) -> Result<Option<String>, PlatformError> {
        let _guard = self.clipboard_guard();
        input::wait_modifiers_released(MODIFIER_WAIT);
        let foreground = unsafe { GetForegroundWindow() };
        *self.focus_guard() = (!foreground.0.is_null()).then_some(foreground.0 as isize);
        clipboard::clear()?;
        input::press_keys(&ctrl_letter('C'))?;
        Ok(wait_for_selected_text())
    }

    fn replace_selection(&self, text: &str) -> PlatformResult {
        let _guard = self.clipboard_guard();
        self.restore_focus()?;
        set_clipboard_text(text)?;
        input::press_keys(&ctrl_letter('V'))?;
        thread::sleep(PASTE_SETTLE);
        Ok(())
    }

    fn check_word(&self, word: &str) -> Result<WordCheck, PlatformError> {
        crate::spell::check_word(word)
    }

    fn review_spell(
        &self,
        issues: &[SpellIssueView],
    ) -> Result<Option<Vec<Option<String>>>, PlatformError> {
        let reviewer = lock(&self.reviewer).clone();
        match reviewer {
            Some(reviewer) => reviewer(issues),
            None => Err(PlatformError::new(
                "La revisión de ortografía no está disponible.",
            )),
        }
    }

    fn choose_prediction(
        &self,
        prefix: &str,
        options: &[String],
    ) -> Result<Option<String>, PlatformError> {
        let predictor = lock(&self.predictor).clone();
        match predictor {
            Some(predictor) => predictor(prefix, options),
            None => Err(PlatformError::new(
                "La predicción de palabras no está disponible.",
            )),
        }
    }

    fn open_url(&self, url: &str) -> PlatformResult {
        let url = HSTRING::from(url);
        let result =
            unsafe { ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL) }.0 as isize;
        if result > 32 {
            Ok(())
        } else {
            Err(PlatformError::new(format!(
                "Windows no pudo abrir la URL (código {result})"
            )))
        }
    }

    fn launch_program(&self, program: &str, args: &str) -> PlatformResult {
        let mut command = Command::new(program);
        if !args.trim().is_empty() {
            command.raw_arg(args);
        }
        command
            .spawn()
            .map_err(|err| PlatformError::new(format!("No pude ejecutar «{program}»: {err}")))?;
        Ok(())
    }
}

fn ctrl_letter(letter: char) -> KeyCombo {
    KeyCombo {
        modifiers: Modifiers::CTRL,
        key: Key::Letter(letter),
    }
}

fn set_clipboard_text(text: &str) -> PlatformResult {
    let mut clipboard = Clipboard::new()
        .map_err(|err| PlatformError::new(format!("No pude abrir el portapapeles: {err}")))?;
    clipboard
        .set_text(text.to_owned())
        .map_err(|err| PlatformError::new(format!("No pude copiar el texto: {err}")))?;
    Ok(())
}

fn transform_selection_inner(mode: TextTransform) -> PlatformResult {
    clipboard::clear()?;
    input::press_keys(&ctrl_letter('C'))?;
    let Some(selected) = wait_for_selected_text() else {
        return Ok(());
    };
    set_clipboard_text(&mode.apply(&selected))?;
    input::press_keys(&ctrl_letter('V'))?;
    thread::sleep(PASTE_SETTLE);
    Ok(())
}

fn wait_for_selected_text() -> Option<String> {
    let deadline = Instant::now() + SELECTION_WAIT;
    loop {
        if let Some(text) = clipboard::read_text() {
            return Some(text);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(SELECTION_POLL);
    }
}
