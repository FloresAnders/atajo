use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use atajo_core::keys::KeyCombo;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT, VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostQuitMessage, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::input::ATAJO_INPUT_TAG;

const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureOutcome {
    Captured(String),
    Cancelled,
    Unsupported,
    Timeout,
    Failed(String),
}

static CAPTURING: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static SESSION: Mutex<Option<Sender<CaptureOutcome>>> = Mutex::new(None);
static MODIFIERS: Mutex<ModifierState> = Mutex::new(ModifierState::NONE);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

fn session() -> MutexGuard<'static, Option<Sender<CaptureOutcome>>> {
    lock(&SESSION)
}

pub(crate) fn is_capturing() -> bool {
    CAPTURING.load(Ordering::SeqCst)
}

struct CaptureGuard;

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        CAPTURING.store(false, Ordering::SeqCst);
        *session() = None;
        HOOK_THREAD.store(0, Ordering::SeqCst);
    }
}

fn finish(outcome: CaptureOutcome) {
    let sender = session().take();
    if let Some(sender) = sender {
        let _ = sender.send(outcome);
    }
    unsafe { PostQuitMessage(0) };
}

pub fn cancel_capture() {
    let sender = session().take();
    if let Some(sender) = sender {
        let _ = sender.send(CaptureOutcome::Cancelled);
    }
    let thread_id = HOOK_THREAD.load(Ordering::SeqCst);
    if thread_id != 0 {
        unsafe {
            let _ = PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn capture_hotkey() -> CaptureOutcome {
    if CAPTURING.swap(true, Ordering::SeqCst) {
        return CaptureOutcome::Failed("Ya hay una captura de teclas en curso".into());
    }
    let _guard = CaptureGuard;
    *lock(&MODIFIERS) = ModifierState::current();

    let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
    let (outcome_tx, outcome_rx) = mpsc::channel::<CaptureOutcome>();
    *session() = Some(outcome_tx);

    let spawned = thread::Builder::new()
        .name("atajo-capture".into())
        .spawn(move || hook_thread(ready_tx));
    if spawned.is_err() {
        return CaptureOutcome::Failed("No pude iniciar la captura de teclas".into());
    }

    let thread_id = match ready_rx.recv_timeout(Duration::from_secs(2)) {
        Ok(Ok(thread_id)) => thread_id,
        Ok(Err(message)) => return CaptureOutcome::Failed(message),
        Err(_) => return CaptureOutcome::Failed("La captura de teclas no respondió".into()),
    };
    HOOK_THREAD.store(thread_id, Ordering::SeqCst);

    match outcome_rx.recv_timeout(CAPTURE_TIMEOUT) {
        Ok(outcome) => outcome,
        Err(_) => {
            cancel_capture();
            CaptureOutcome::Timeout
        }
    }
}

struct HookHandle(HHOOK);

impl Drop for HookHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}

fn hook_thread(ready: Sender<Result<u32, String>>) {
    let thread_id = unsafe { GetCurrentThreadId() };
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) };
    match hook {
        Ok(installed) => {
            let _guard = HookHandle(installed);
            let _ = ready.send(Ok(thread_id));
            let mut message = MSG::default();
            unsafe {
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
        Err(err) => {
            let _ = ready.send(Err(format!(
                "No pude instalar el detector de teclas: {err}"
            )));
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    if code == HC_ACTION as i32 && should_suppress(is_capturing(), message) {
        let info = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if !is_own_input(info.dwExtraInfo) {
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let outcome = {
                let mut state = lock(&MODIFIERS);
                handle_event(&mut state, info.vkCode, down)
            };
            if let Some(outcome) = outcome {
                finish(outcome);
            }
        }
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn should_suppress(capturing: bool, message: u32) -> bool {
    capturing && matches!(message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP)
}

fn is_own_input(dw_extra_info: usize) -> bool {
    dw_extra_info == ATAJO_INPUT_TAG
}

fn handle_event(state: &mut ModifierState, vk_code: u32, down: bool) -> Option<CaptureOutcome> {
    if state.observe(vk_code, down) {
        return None;
    }
    if !down {
        return None;
    }
    interpret(vk_code, *state)
}

fn interpret(vk_code: u32, modifiers: ModifierState) -> Option<CaptureOutcome> {
    if vk_code == 0x1B && !modifiers.any() {
        return Some(CaptureOutcome::Cancelled);
    }
    let Some(token) = token_for_vk(vk_code) else {
        return Some(CaptureOutcome::Unsupported);
    };
    let prefix = modifiers.prefix();
    let raw = if prefix.is_empty() {
        token.to_string()
    } else {
        format!("{prefix}+{token}")
    };
    match KeyCombo::hotkey(&raw) {
        Ok(combo) => Some(CaptureOutcome::Captured(combo.to_string())),
        Err(_) => Some(CaptureOutcome::Unsupported),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ModifierState {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
}

impl ModifierState {
    const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };

    fn current() -> Self {
        Self {
            ctrl: key_down(VK_LCONTROL) || key_down(VK_RCONTROL),
            alt: key_down(VK_LMENU) || key_down(VK_RMENU),
            shift: key_down(VK_LSHIFT) || key_down(VK_RSHIFT),
            win: key_down(VK_LWIN) || key_down(VK_RWIN),
        }
    }

    fn observe(&mut self, vk_code: u32, down: bool) -> bool {
        match vk_code {
            0x11 | 0xA2 | 0xA3 => self.ctrl = down,
            0x12 | 0xA4 | 0xA5 => self.alt = down,
            0x10 | 0xA0 | 0xA1 => self.shift = down,
            0x5B | 0x5C => self.win = down,
            _ => return false,
        }
        true
    }

    fn any(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    fn prefix(&self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.win {
            parts.push("Win");
        }
        parts.join("+")
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const FUNCTIONS: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];

fn token_for_vk(vk_code: u32) -> Option<&'static str> {
    let token = match vk_code {
        0x41..=0x5A => return Some(LETTERS[(vk_code - 0x41) as usize]),
        0x30..=0x39 => return Some(DIGITS[(vk_code - 0x30) as usize]),
        0x70..=0x87 => return Some(FUNCTIONS[(vk_code - 0x70) as usize]),
        0x20 => "Space",
        0x0D => "Enter",
        0x09 => "Tab",
        0x1B => "Esc",
        0x08 => "Backspace",
        0x2E => "Delete",
        0x2D => "Insert",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x26 => "Up",
        0x28 => "Down",
        0x25 => "Left",
        0x27 => "Right",
        0xB4 => "Start Mail",
        0xB6 => "Start App 1",
        0xB7 => "Calculator",
        0xA6 => "Browser Back",
        0xA7 => "Browser Forward",
        0xA8 => "Browser Refresh",
        0xA9 => "Browser Stop",
        0xAA => "Browser Search",
        0xAB => "Browser Favorites",
        0xAC => "Browser Home",
        0xB3 => "Play/Pause",
        0xB0 => "Media Next",
        0xB1 => "Media Previous",
        0xB2 => "Media Stop",
        0xAD => "Mute",
        0xAE => "Volume Down",
        0xAF => "Volume Up",
        _ => return None,
    };
    Some(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(state: &mut ModifierState, vk: u32) -> Option<CaptureOutcome> {
        handle_event(state, vk, true)
    }

    fn release(state: &mut ModifierState, vk: u32) -> Option<CaptureOutcome> {
        handle_event(state, vk, false)
    }

    #[test]
    fn suppression_is_only_active_while_capturing() {
        for message in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP] {
            assert!(should_suppress(true, message));
            assert!(!should_suppress(false, message));
        }
        assert!(!should_suppress(true, 0x0200));
    }

    #[test]
    fn capture_flag_turns_suppression_on_and_off() {
        assert!(!is_capturing());
        assert!(!should_suppress(is_capturing(), WM_KEYDOWN));
        CAPTURING.store(true, Ordering::SeqCst);
        assert!(should_suppress(is_capturing(), WM_KEYDOWN));
        assert!(should_suppress(is_capturing(), WM_KEYUP));
        CAPTURING.store(false, Ordering::SeqCst);
        assert!(!should_suppress(is_capturing(), WM_KEYDOWN));
    }

    #[test]
    fn captures_ctrl_e_from_modifier_and_key_events() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA2), None);
        assert_eq!(
            press(&mut state, 0x45),
            Some(CaptureOutcome::Captured("Ctrl+E".into()))
        );
        assert_eq!(release(&mut state, 0x45), None);
        assert_eq!(release(&mut state, 0xA2), None);
        assert!(!state.any());
    }

    #[test]
    fn captures_alt_r_from_modifier_and_key_events() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA4), None);
        assert_eq!(
            press(&mut state, 0x52),
            Some(CaptureOutcome::Captured("Alt+R".into()))
        );
    }

    #[test]
    fn captures_ctrl_alt_u_from_modifier_and_key_events() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA2), None);
        assert_eq!(press(&mut state, 0xA4), None);
        assert_eq!(
            press(&mut state, 0x55),
            Some(CaptureOutcome::Captured("Ctrl+Alt+U".into()))
        );
    }

    #[test]
    fn captures_single_key_without_modifiers() {
        let mut state = ModifierState::NONE;
        assert_eq!(
            press(&mut state, 0x45),
            Some(CaptureOutcome::Captured("E".into()))
        );
    }

    #[test]
    fn releasing_a_modifier_clears_it() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA2), None);
        assert_eq!(release(&mut state, 0xA2), None);
        assert_eq!(
            press(&mut state, 0x45),
            Some(CaptureOutcome::Captured("E".into()))
        );
    }

    #[test]
    fn right_side_modifiers_are_tracked() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA3), None);
        assert_eq!(
            press(&mut state, 0x45),
            Some(CaptureOutcome::Captured("Ctrl+E".into()))
        );
    }

    #[test]
    fn escape_cancels_only_without_modifiers() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0x1B), Some(CaptureOutcome::Cancelled));
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0xA2), None);
        assert_eq!(
            press(&mut state, 0x1B),
            Some(CaptureOutcome::Captured("Ctrl+Esc".into()))
        );
    }

    #[test]
    fn unknown_keys_are_unsupported() {
        let mut state = ModifierState::NONE;
        assert_eq!(press(&mut state, 0x2C), Some(CaptureOutcome::Unsupported));
    }

    #[test]
    fn own_injected_input_is_ignored() {
        assert!(is_own_input(ATAJO_INPUT_TAG));
        assert!(!is_own_input(0));
    }

    #[test]
    fn maps_special_keys_to_the_same_tokens_as_the_core() {
        let special = [
            (0xB4, "Start Mail"),
            (0xB6, "Start App 1"),
            (0xB7, "Calculator"),
            (0xA6, "Browser Back"),
            (0xA7, "Browser Forward"),
            (0xA8, "Browser Refresh"),
            (0xA9, "Browser Stop"),
            (0xAA, "Browser Search"),
            (0xAB, "Browser Favorites"),
            (0xAC, "Browser Home"),
            (0xB3, "Play/Pause"),
            (0xB0, "Media Next"),
            (0xB1, "Media Previous"),
            (0xB2, "Media Stop"),
            (0xAD, "Mute"),
            (0xAE, "Volume Down"),
            (0xAF, "Volume Up"),
            (0x09, "Tab"),
            (0x1B, "Esc"),
            (0x87, "F24"),
        ];
        for (vk, token) in special {
            assert_eq!(token_for_vk(vk), Some(token));
            let combo = KeyCombo::hotkey(&format!("Ctrl+{token}")).unwrap();
            assert_eq!(combo.to_string(), format!("Ctrl+{token}"));
        }
    }

    #[test]
    fn standard_keys_roundtrip() {
        for vk in [0x41, 0x5A, 0x30, 0x39, 0x70, 0x87, 0x20, 0x0D, 0x26] {
            let token = token_for_vk(vk).unwrap();
            let combo = KeyCombo::hotkey(&format!("Alt+{token}")).unwrap();
            assert!(combo.to_string().starts_with("Alt+"));
        }
    }

    #[test]
    fn single_keys_parse_without_modifiers() {
        assert_eq!(
            KeyCombo::hotkey("Start Mail").unwrap().to_string(),
            "Start Mail"
        );
        assert_eq!(KeyCombo::hotkey("Tab").unwrap().to_string(), "Tab");
        assert_eq!(KeyCombo::hotkey("F24").unwrap().to_string(), "F24");
    }
}
