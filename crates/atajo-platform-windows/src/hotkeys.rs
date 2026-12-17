use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread;
use std::time::Duration;

use atajo_core::keys::{Key, KeyCombo, Modifiers};
use atajo_platform::{HotkeyBinding, HotkeyConflict, PlatformError, TriggerEvent, TriggerSink};
use global_hotkey::hotkey::{Code, HotKey, Modifiers as GlobalModifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

const LETTER_CODES: [Code; 26] = [
    Code::KeyA,
    Code::KeyB,
    Code::KeyC,
    Code::KeyD,
    Code::KeyE,
    Code::KeyF,
    Code::KeyG,
    Code::KeyH,
    Code::KeyI,
    Code::KeyJ,
    Code::KeyK,
    Code::KeyL,
    Code::KeyM,
    Code::KeyN,
    Code::KeyO,
    Code::KeyP,
    Code::KeyQ,
    Code::KeyR,
    Code::KeyS,
    Code::KeyT,
    Code::KeyU,
    Code::KeyV,
    Code::KeyW,
    Code::KeyX,
    Code::KeyY,
    Code::KeyZ,
];

const DIGIT_CODES: [Code; 10] = [
    Code::Digit0,
    Code::Digit1,
    Code::Digit2,
    Code::Digit3,
    Code::Digit4,
    Code::Digit5,
    Code::Digit6,
    Code::Digit7,
    Code::Digit8,
    Code::Digit9,
];

const FUNCTION_CODES: [Code; 24] = [
    Code::F1,
    Code::F2,
    Code::F3,
    Code::F4,
    Code::F5,
    Code::F6,
    Code::F7,
    Code::F8,
    Code::F9,
    Code::F10,
    Code::F11,
    Code::F12,
    Code::F13,
    Code::F14,
    Code::F15,
    Code::F16,
    Code::F17,
    Code::F18,
    Code::F19,
    Code::F20,
    Code::F21,
    Code::F22,
    Code::F23,
    Code::F24,
];

struct BindRequest {
    bindings: Vec<HotkeyBinding>,
    reply: SyncSender<Vec<HotkeyConflict>>,
}

pub struct HotkeyService {
    requests: Sender<BindRequest>,
}

impl HotkeyService {
    pub fn start(sink: TriggerSink) -> Result<Self, PlatformError> {
        let (requests, inbox) = mpsc::channel();
        thread::Builder::new()
            .name("atajo-hotkeys".into())
            .spawn(move || run(inbox, sink))
            .map_err(|err| {
                PlatformError::new(format!("No pude iniciar los atajos globales: {err}"))
            })?;
        Ok(Self { requests })
    }

    pub fn bind(&self, bindings: &[HotkeyBinding]) -> Vec<HotkeyConflict> {
        let (reply, answer) = mpsc::sync_channel(1);
        let request = BindRequest {
            bindings: bindings.to_vec(),
            reply,
        };
        if self.requests.send(request).is_err() {
            return unavailable(
                bindings,
                "El servicio de atajos globales no está disponible",
            );
        }
        answer.recv().unwrap_or_default()
    }
}

fn unavailable(bindings: &[HotkeyBinding], message: &str) -> Vec<HotkeyConflict> {
    bindings
        .iter()
        .map(|binding| HotkeyConflict {
            automation_id: binding.automation_id.clone(),
            message: message.to_string(),
        })
        .collect()
}

fn run(inbox: Receiver<BindRequest>, sink: TriggerSink) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(err) => {
            let message = format!("No pude iniciar los atajos globales: {err}");
            for request in inbox {
                let _ = request.reply.send(unavailable(&request.bindings, &message));
            }
            return;
        }
    };

    let mut active: Vec<(HotKey, String)> = Vec::new();

    loop {
        let request = match inbox.recv_timeout(Duration::from_millis(4)) {
            Ok(request) => Some(request),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(BindRequest { bindings, reply }) = request {
            for (hotkey, _) in active.drain(..) {
                let _ = manager.unregister(hotkey);
            }
            let mut conflicts = Vec::new();
            for binding in bindings {
                match register(&manager, &binding.combo) {
                    Ok(hotkey) => active.push((hotkey, binding.automation_id)),
                    Err(message) => conflicts.push(HotkeyConflict {
                        automation_id: binding.automation_id,
                        message,
                    }),
                }
            }
            let _ = reply.send(conflicts);
        }

        pump_messages();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if crate::capture::is_capturing() {
                continue;
            }
            if event.state() == HotKeyState::Pressed {
                if let Some((_, automation_id)) =
                    active.iter().find(|(hotkey, _)| hotkey.id() == event.id())
                {
                    sink(TriggerEvent::Hotkey {
                        automation_id: automation_id.clone(),
                    });
                }
            }
        }
    }
}

fn pump_messages() {
    let mut message = MSG::default();
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn register(manager: &GlobalHotKeyManager, combo: &str) -> Result<HotKey, String> {
    let parsed = KeyCombo::hotkey(combo).map_err(|err| format!("Atajo inválido: {err}"))?;
    let hotkey = HotKey::new(
        Some(global_modifiers(parsed.modifiers)),
        code_for(parsed.key),
    );
    manager.register(hotkey).map_err(|_| {
        format!(
            "Windows no deja usar {parsed}. Otro programa puede tenerlo ocupado o está reservado por el sistema."
        )
    })?;
    Ok(hotkey)
}

fn global_modifiers(modifiers: Modifiers) -> GlobalModifiers {
    let mut result = GlobalModifiers::empty();
    if modifiers.ctrl {
        result |= GlobalModifiers::CONTROL;
    }
    if modifiers.alt {
        result |= GlobalModifiers::ALT;
    }
    if modifiers.shift {
        result |= GlobalModifiers::SHIFT;
    }
    if modifiers.win {
        result |= GlobalModifiers::META;
    }
    result
}

fn code_for(key: Key) -> Code {
    match key {
        Key::Letter(letter) => {
            let index = (letter as u32).saturating_sub('A' as u32).min(25) as usize;
            LETTER_CODES[index]
        }
        Key::Digit(digit) => DIGIT_CODES[digit.min(9) as usize],
        Key::Function(number) => FUNCTION_CODES[(number.clamp(1, 24) - 1) as usize],
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        Key::Tab => Code::Tab,
        Key::Escape => Code::Escape,
        Key::Backspace => Code::Backspace,
        Key::Delete => Code::Delete,
        Key::Insert => Code::Insert,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Up => Code::ArrowUp,
        Key::Down => Code::ArrowDown,
        Key::Left => Code::ArrowLeft,
        Key::Right => Code::ArrowRight,
        Key::LaunchMail => Code::LaunchMail,
        Key::LaunchApp1 => Code::LaunchApp1,
        Key::LaunchApp2 => Code::LaunchApp2,
        Key::BrowserBack => Code::BrowserBack,
        Key::BrowserForward => Code::BrowserForward,
        Key::BrowserRefresh => Code::BrowserRefresh,
        Key::BrowserStop => Code::BrowserStop,
        Key::BrowserSearch => Code::BrowserSearch,
        Key::BrowserFavorites => Code::BrowserFavorites,
        Key::BrowserHome => Code::BrowserHome,
        Key::MediaPlayPause => Code::MediaPlayPause,
        Key::MediaNext => Code::MediaTrackNext,
        Key::MediaPrevious => Code::MediaTrackPrevious,
        Key::MediaStop => Code::MediaStop,
        Key::VolumeMute => Code::AudioVolumeMute,
        Key::VolumeDown => Code::AudioVolumeDown,
        Key::VolumeUp => Code::AudioVolumeUp,
    }
}
