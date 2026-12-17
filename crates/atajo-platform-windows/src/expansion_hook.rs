use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;

use atajo_core::expansion::ExpansionBuffer;
use atajo_core::model::Automation;
use atajo_platform::{PlatformError, TriggerEvent, TriggerSink};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, ToUnicodeEx, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    SetWindowsHookExW, TranslateMessage, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

struct HookState {
    rules: Mutex<Vec<Automation>>,
    buffer: Mutex<ExpansionBuffer>,
    sink: TriggerSink,
}

static STATE: OnceLock<Arc<HookState>> = OnceLock::new();

pub struct ExpansionHook {
    state: Arc<HookState>,
}

impl ExpansionHook {
    pub fn start(sink: TriggerSink) -> Result<Self, PlatformError> {
        let state = Arc::new(HookState {
            rules: Mutex::new(Vec::new()),
            buffer: Mutex::new(ExpansionBuffer::new()),
            sink,
        });
        STATE
            .set(state.clone())
            .map_err(|_| PlatformError::new("El detector de teclado ya está activo"))?;

        let (ready, started) = mpsc::channel::<Result<(), String>>();
        thread::Builder::new()
            .name("atajo-keyboard-hook".into())
            .spawn(move || hook_thread(ready))
            .map_err(|err| {
                PlatformError::new(format!("No pude iniciar el detector de teclado: {err}"))
            })?;

        match started.recv() {
            Ok(Ok(())) => Ok(Self { state }),
            Ok(Err(message)) => Err(PlatformError::new(message)),
            Err(_) => Err(PlatformError::new("El detector de teclado no respondió")),
        }
    }

    pub fn set_rules(&self, automations: Vec<Automation>) {
        *lock(&self.state.rules) = automations;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

fn hook_thread(ready: Sender<Result<(), String>>) {
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) };
    match hook {
        Ok(_installed) => {
            let _ = ready.send(Ok(()));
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
                "No pude instalar el detector de teclado: {err}"
            )));
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let message = wparam.0 as u32;
        if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
            if let Some(state) = STATE.get() {
                let info = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
                if info.flags.0 & LLKHF_INJECTED.0 == 0 {
                    handle_key(state, &info);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn handle_key(state: &HookState, info: &KBDLLHOOKSTRUCT) {
    let mut buffer = lock(&state.buffer);
    if info.vkCode == VK_BACK.0 as u32 {
        buffer.backspace();
        return;
    }
    if shortcut_modifier_down() {
        buffer.clear();
        return;
    }
    let Some(typed) = translate_key(info.vkCode, info.scanCode) else {
        buffer.clear();
        return;
    };
    let rules = lock(&state.rules);
    if let Some(found) = buffer.type_char(typed, &rules) {
        drop(rules);
        drop(buffer);
        (state.sink)(TriggerEvent::Expansion {
            automation_id: found.automation_id,
            erase: found.erase,
            terminator: found.terminator,
        });
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

fn shortcut_modifier_down() -> bool {
    let ctrl = key_down(VK_CONTROL);
    let alt = key_down(VK_MENU);
    let win = key_down(VK_LWIN);
    win || (ctrl && !alt) || (alt && !ctrl)
}

fn translate_key(vk: u32, scan: u32) -> Option<char> {
    let mut keyboard_state = [0u8; 256];
    let ctrl = key_down(VK_CONTROL);
    let alt = key_down(VK_MENU);
    if key_down(VK_SHIFT) {
        keyboard_state[VK_SHIFT.0 as usize] = 0x80;
    }
    if ctrl && alt {
        keyboard_state[VK_CONTROL.0 as usize] = 0x80;
        keyboard_state[VK_MENU.0 as usize] = 0x80;
    }
    if unsafe { GetAsyncKeyState(VK_CAPITAL.0 as i32) as u16 & 1 != 0 } {
        keyboard_state[VK_CAPITAL.0 as usize] = 0x01;
    }
    let layout = unsafe {
        let foreground = GetForegroundWindow();
        let thread_id = GetWindowThreadProcessId(foreground, None);
        GetKeyboardLayout(thread_id)
    };
    let mut utf16 = [0u16; 8];
    let count = unsafe { ToUnicodeEx(vk, scan, &keyboard_state, &mut utf16, 0, Some(layout)) };
    if count <= 0 {
        return None;
    }
    char::decode_utf16(utf16[..count as usize].iter().copied())
        .next()?
        .ok()
}
