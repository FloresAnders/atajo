use std::mem::size_of;
use std::thread;
use std::time::{Duration, Instant};

use atajo_core::keys::{Key, KeyCombo};
use atajo_platform::{PlatformError, PlatformResult};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN,
    VK_END, VK_ESCAPE, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_NEXT, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};

const UP: KEYBD_EVENT_FLAGS = KEYEVENTF_KEYUP;
const NONE: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0);
pub const ATAJO_INPUT_TAG: usize = 0x4154_414A;

const MODIFIER_KEYS: [VIRTUAL_KEY; 8] = [
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LWIN,
    VK_RWIN,
];
const KEY_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

pub fn wait_modifiers_released(timeout: Duration) {
    wait_until_released(&MODIFIER_KEYS, timeout);
}

pub fn wait_key_up(key: &str) -> PlatformResult {
    let keys: &[VIRTUAL_KEY] = match key.trim().to_ascii_lowercase().as_str() {
        "ctrl" | "control" => &[VK_LCONTROL, VK_RCONTROL],
        "alt" => &[VK_LMENU, VK_RMENU],
        "shift" => &[VK_LSHIFT, VK_RSHIFT],
        "win" | "windows" | "meta" => &[VK_LWIN, VK_RWIN],
        other => {
            return Err(PlatformError::new(format!(
                "waitKeyUp no reconoce «{other}». Usá Ctrl, Alt, Shift o Win."
            )))
        }
    };
    wait_until_released(keys, KEY_WAIT_TIMEOUT);
    Ok(())
}

fn wait_until_released(keys: &[VIRTUAL_KEY], timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        if keys.iter().all(|vk| !key_down(*vk)) {
            return;
        }
        if Instant::now() >= deadline {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn press_keys(combo: &KeyCombo) -> PlatformResult {
    let modifiers = [
        (combo.modifiers.ctrl, VK_CONTROL),
        (combo.modifiers.alt, VK_MENU),
        (combo.modifiers.shift, VK_SHIFT),
        (combo.modifiers.win, VK_LWIN),
    ];
    let mut inputs = Vec::with_capacity(modifiers.len() * 2 + 2);
    for (pressed, vk) in modifiers {
        if pressed {
            inputs.push(virtual_key_input(vk, NONE));
        }
    }
    let key = virtual_key_for(combo.key);
    inputs.push(virtual_key_input(key, NONE));
    inputs.push(virtual_key_input(key, UP));
    for (pressed, vk) in modifiers.into_iter().rev() {
        if pressed {
            inputs.push(virtual_key_input(vk, UP));
        }
    }
    send(&inputs)
}

pub fn type_text(text: &str) -> PlatformResult {
    let mut inputs: Vec<INPUT> = Vec::new();
    for ch in text.chars() {
        match ch {
            '\r' => {}
            '\n' => push_tap(&mut inputs, VK_RETURN),
            '\t' => push_tap(&mut inputs, VK_TAB),
            other => {
                let mut units = [0u16; 2];
                for unit in other.encode_utf16(&mut units) {
                    inputs.push(unicode_input(*unit, KEYEVENTF_UNICODE));
                    inputs.push(unicode_input(*unit, KEYEVENTF_UNICODE | UP));
                }
            }
        }
        if inputs.len() >= 64 {
            send(&std::mem::take(&mut inputs))?;
        }
    }
    send(&inputs)
}

fn push_tap(inputs: &mut Vec<INPUT>, vk: VIRTUAL_KEY) {
    inputs.push(virtual_key_input(vk, NONE));
    inputs.push(virtual_key_input(vk, UP));
}

fn virtual_key_for(key: Key) -> VIRTUAL_KEY {
    match key {
        Key::Letter(letter) => {
            let offset = (letter as u32).saturating_sub('A' as u32).min(25) as u16;
            VIRTUAL_KEY(0x41 + offset)
        }
        Key::Digit(digit) => VIRTUAL_KEY(0x30 + digit.min(9) as u16),
        Key::Function(number) => VIRTUAL_KEY(0x70 + (number.clamp(1, 12) - 1) as u16),
        Key::Space => VK_SPACE,
        Key::Enter => VK_RETURN,
        Key::Tab => VK_TAB,
        Key::Escape => VK_ESCAPE,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Insert => VK_INSERT,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::LaunchMail => VIRTUAL_KEY(0xB4),
        Key::LaunchApp1 => VIRTUAL_KEY(0xB6),
        Key::LaunchApp2 => VIRTUAL_KEY(0xB7),
        Key::BrowserBack => VIRTUAL_KEY(0xA6),
        Key::BrowserForward => VIRTUAL_KEY(0xA7),
        Key::BrowserRefresh => VIRTUAL_KEY(0xA8),
        Key::BrowserStop => VIRTUAL_KEY(0xA9),
        Key::BrowserSearch => VIRTUAL_KEY(0xAA),
        Key::BrowserFavorites => VIRTUAL_KEY(0xAB),
        Key::BrowserHome => VIRTUAL_KEY(0xAC),
        Key::MediaPlayPause => VIRTUAL_KEY(0xB3),
        Key::MediaNext => VIRTUAL_KEY(0xB0),
        Key::MediaPrevious => VIRTUAL_KEY(0xB1),
        Key::MediaStop => VIRTUAL_KEY(0xB2),
        Key::VolumeMute => VIRTUAL_KEY(0xAD),
        Key::VolumeDown => VIRTUAL_KEY(0xAE),
        Key::VolumeUp => VIRTUAL_KEY(0xAF),
    }
}

fn virtual_key_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    keyboard_input(KEYBDINPUT {
        wVk: vk,
        wScan: 0,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: ATAJO_INPUT_TAG,
    })
}

fn unicode_input(unit: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    keyboard_input(KEYBDINPUT {
        wVk: VIRTUAL_KEY(0),
        wScan: unit,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: ATAJO_INPUT_TAG,
    })
}

fn keyboard_input(ki: KEYBDINPUT) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

fn send(inputs: &[INPUT]) -> PlatformResult {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(PlatformError::new(
            "Windows bloqueó la entrada simulada. Si la app de destino corre como administrador, abrí Atajo como administrador.",
        ))
    }
}
