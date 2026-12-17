use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };

    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };

    pub fn any(self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Letter(char),
    Digit(u8),
    Function(u8),
    Space,
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    LaunchMail,
    LaunchApp1,
    LaunchApp2,
    BrowserBack,
    BrowserForward,
    BrowserRefresh,
    BrowserStop,
    BrowserSearch,
    BrowserFavorites,
    BrowserHome,
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    MediaStop,
    VolumeMute,
    VolumeDown,
    VolumeUp,
}

impl Key {
    fn parse(token: &str) -> Option<Self> {
        let upper = token.to_ascii_uppercase();
        let mut chars = upper.chars();
        if let (Some(first), None) = (chars.next(), chars.next()) {
            if first.is_ascii_uppercase() {
                return Some(Self::Letter(first));
            }
            if let Some(digit) = first.to_digit(10) {
                return Some(Self::Digit(digit as u8));
            }
        }
        if let Some(number) = upper.strip_prefix('F') {
            if let Ok(n) = number.parse::<u8>() {
                if (1..=24).contains(&n) {
                    return Some(Self::Function(n));
                }
            }
        }
        let key = match upper.as_str() {
            "SPACE" => Self::Space,
            "ENTER" | "RETURN" => Self::Enter,
            "TAB" => Self::Tab,
            "ESC" | "ESCAPE" => Self::Escape,
            "BACKSPACE" | "BKSP" => Self::Backspace,
            "DEL" | "DELETE" => Self::Delete,
            "INS" | "INSERT" => Self::Insert,
            "HOME" => Self::Home,
            "END" => Self::End,
            "PGUP" | "PAGEUP" => Self::PageUp,
            "PGDN" | "PAGEDOWN" => Self::PageDown,
            "UP" | "ARROWUP" => Self::Up,
            "DOWN" | "ARROWDOWN" => Self::Down,
            "LEFT" | "ARROWLEFT" => Self::Left,
            "RIGHT" | "ARROWRIGHT" => Self::Right,
            "START MAIL" | "STARTMAIL" | "LAUNCHMAIL" | "MAIL" => Self::LaunchMail,
            "START APP 1" | "STARTAPP1" | "LAUNCHAPP1" => Self::LaunchApp1,
            "START APP 2" | "STARTAPP2" | "CALCULATOR" | "CALC" | "LAUNCHAPP2" => Self::LaunchApp2,
            "BROWSER BACK" | "BROWSERBACK" => Self::BrowserBack,
            "BROWSER FORWARD" | "BROWSERFORWARD" => Self::BrowserForward,
            "BROWSER REFRESH" | "BROWSERREFRESH" => Self::BrowserRefresh,
            "BROWSER STOP" | "BROWSERSTOP" => Self::BrowserStop,
            "BROWSER SEARCH" | "BROWSERSEARCH" => Self::BrowserSearch,
            "BROWSER FAVORITES" | "BROWSERFAVORITES" | "FAVORITES" => Self::BrowserFavorites,
            "BROWSER HOME" | "BROWSERHOME" => Self::BrowserHome,
            "PLAY/PAUSE" | "PLAYPAUSE" | "MEDIAPLAYPAUSE" => Self::MediaPlayPause,
            "MEDIA NEXT" | "MEDIANEXT" | "NEXT" => Self::MediaNext,
            "MEDIA PREVIOUS" | "MEDIAPREVIOUS" | "PREVIOUS" => Self::MediaPrevious,
            "MEDIA STOP" | "MEDIASTOP" | "STOP MEDIA" => Self::MediaStop,
            "MUTE" | "VOLUMEMUTE" => Self::VolumeMute,
            "VOLUME DOWN" | "VOLUMEDOWN" => Self::VolumeDown,
            "VOLUME UP" | "VOLUMEUP" => Self::VolumeUp,
            _ => return None,
        };
        Some(key)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Letter(c) => write!(f, "{c}"),
            Self::Digit(d) => write!(f, "{d}"),
            Self::Function(n) => write!(f, "F{n}"),
            Self::Space => f.write_str("Space"),
            Self::Enter => f.write_str("Enter"),
            Self::Tab => f.write_str("Tab"),
            Self::Escape => f.write_str("Esc"),
            Self::Backspace => f.write_str("Backspace"),
            Self::Delete => f.write_str("Delete"),
            Self::Insert => f.write_str("Insert"),
            Self::Home => f.write_str("Home"),
            Self::End => f.write_str("End"),
            Self::PageUp => f.write_str("PageUp"),
            Self::PageDown => f.write_str("PageDown"),
            Self::Up => f.write_str("Up"),
            Self::Down => f.write_str("Down"),
            Self::Left => f.write_str("Left"),
            Self::Right => f.write_str("Right"),
            Self::LaunchMail => f.write_str("Start Mail"),
            Self::LaunchApp1 => f.write_str("Start App 1"),
            Self::LaunchApp2 => f.write_str("Calculator"),
            Self::BrowserBack => f.write_str("Browser Back"),
            Self::BrowserForward => f.write_str("Browser Forward"),
            Self::BrowserRefresh => f.write_str("Browser Refresh"),
            Self::BrowserStop => f.write_str("Browser Stop"),
            Self::BrowserSearch => f.write_str("Browser Search"),
            Self::BrowserFavorites => f.write_str("Browser Favorites"),
            Self::BrowserHome => f.write_str("Browser Home"),
            Self::MediaPlayPause => f.write_str("Play/Pause"),
            Self::MediaNext => f.write_str("Media Next"),
            Self::MediaPrevious => f.write_str("Media Previous"),
            Self::MediaStop => f.write_str("Media Stop"),
            Self::VolumeMute => f.write_str("Mute"),
            Self::VolumeDown => f.write_str("Volume Down"),
            Self::VolumeUp => f.write_str("Volume Up"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCombo {
    pub modifiers: Modifiers,
    pub key: Key,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("La combinación está vacía")]
    Empty,
    #[error("No reconozco «{0}» dentro de la combinación")]
    UnknownToken(String),
    #[error("Falta la tecla principal de la combinación")]
    MissingKey,
    #[error("La combinación tiene más de una tecla principal")]
    TooManyKeys,
}

impl KeyCombo {
    pub fn hotkey(input: &str) -> Result<Self, KeyError> {
        Self::parse(input)
    }

    pub fn keys(input: &str) -> Result<Self, KeyError> {
        Self::parse(input)
    }

    pub fn key_only(key: Key) -> Self {
        Self {
            modifiers: Modifiers::NONE,
            key,
        }
    }

    fn parse(input: &str) -> Result<Self, KeyError> {
        let mut modifiers = Modifiers::NONE;
        let mut key: Option<Key> = None;
        let mut saw_token = false;

        for raw in input.split('+') {
            let token = raw.trim();
            if token.is_empty() {
                continue;
            }
            saw_token = true;
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "win" | "windows" | "super" | "meta" => modifiers.win = true,
                _ => match Key::parse(token) {
                    Some(parsed) => {
                        if key.replace(parsed).is_some() {
                            return Err(KeyError::TooManyKeys);
                        }
                    }
                    None => return Err(KeyError::UnknownToken(token.to_string())),
                },
            }
        }

        if !saw_token {
            return Err(KeyError::Empty);
        }
        let key = key.ok_or(KeyError::MissingKey)?;
        Ok(Self { modifiers, key })
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = Vec::with_capacity(5);
        if self.modifiers.ctrl {
            parts.push("Ctrl".into());
        }
        if self.modifiers.alt {
            parts.push("Alt".into());
        }
        if self.modifiers.shift {
            parts.push("Shift".into());
        }
        if self.modifiers.win {
            parts.push("Win".into());
        }
        parts.push(self.key.to_string());
        f.write_str(&parts.join("+"))
    }
}

impl FromStr for KeyCombo {
    type Err = KeyError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::hotkey(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_normalizes_order_and_aliases() {
        let combo = KeyCombo::hotkey("shift + control + alt + k").unwrap();
        assert_eq!(combo.to_string(), "Ctrl+Alt+Shift+K");
        assert_eq!(combo.key, Key::Letter('K'));
    }

    #[test]
    fn windows_key_alias_maps_to_win() {
        let combo = KeyCombo::hotkey("windows+space").unwrap();
        assert_eq!(combo.to_string(), "Win+Space");
    }

    #[test]
    fn hotkey_accepts_a_single_key_without_modifiers() {
        for (input, expected) in [
            ("K", "K"),
            ("start mail", "Start Mail"),
            ("Tab", "Tab"),
            ("calculator", "Calculator"),
            ("f24", "F24"),
            ("Ctrl+start app 1", "Ctrl+Start App 1"),
            ("Alt+stop media", "Alt+Media Stop"),
            ("Shift+Start App 2", "Shift+Calculator"),
        ] {
            let combo = KeyCombo::hotkey(input).unwrap();
            assert_eq!(combo.to_string(), expected, "entrada: {input}");
            assert_eq!(KeyCombo::hotkey(&combo.to_string()).unwrap(), combo);
        }
    }

    #[test]
    fn old_aliases_still_parse() {
        assert_eq!(
            KeyCombo::hotkey("Ctrl+LaunchApp1").unwrap().to_string(),
            "Ctrl+Start App 1"
        );
        assert_eq!(KeyCombo::keys("F13").unwrap().to_string(), "F13");
    }

    #[test]
    fn single_key_is_valid_for_send_keys() {
        assert_eq!(KeyCombo::keys("enter").unwrap().to_string(), "Enter");
        assert_eq!(KeyCombo::keys("Ctrl+C").unwrap().to_string(), "Ctrl+C");
    }

    #[test]
    fn rejects_unknown_tokens() {
        assert_eq!(
            KeyCombo::hotkey("Ctrl+Nope"),
            Err(KeyError::UnknownToken("Nope".into()))
        );
    }

    #[test]
    fn rejects_empty_and_incomplete_combos() {
        assert_eq!(KeyCombo::hotkey("   "), Err(KeyError::Empty));
        assert_eq!(KeyCombo::hotkey("Ctrl+Alt"), Err(KeyError::MissingKey));
    }

    #[test]
    fn rejects_two_main_keys() {
        assert_eq!(KeyCombo::hotkey("Ctrl+A+B"), Err(KeyError::TooManyKeys));
    }

    #[test]
    fn special_keys_normalize_and_roundtrip() {
        let cases = [
            ("ctrl+start mail", "Ctrl+Start Mail"),
            ("Alt+Calculator", "Alt+Calculator"),
            ("shift+launchapp2", "Shift+Calculator"),
            ("ctrl+launchapp1", "Ctrl+Start App 1"),
            ("ctrl+alt+browser home", "Ctrl+Alt+Browser Home"),
            ("ctrl+browserback", "Ctrl+Browser Back"),
            ("ctrl+browserforward", "Ctrl+Browser Forward"),
            ("ctrl+browserrefresh", "Ctrl+Browser Refresh"),
            ("ctrl+browserstop", "Ctrl+Browser Stop"),
            ("ctrl+browsersearch", "Ctrl+Browser Search"),
            ("ctrl+browserfavorites", "Ctrl+Browser Favorites"),
            ("alt+play/pause", "Alt+Play/Pause"),
            ("alt+medianext", "Alt+Media Next"),
            ("alt+media previous", "Alt+Media Previous"),
            ("alt+mediastop", "Alt+Media Stop"),
            ("alt+volumeup", "Alt+Volume Up"),
            ("alt+volume down", "Alt+Volume Down"),
            ("alt+mute", "Alt+Mute"),
            ("alt+tab", "Alt+Tab"),
        ];
        for (input, expected) in cases {
            let combo = KeyCombo::hotkey(input).unwrap();
            assert_eq!(combo.to_string(), expected, "entrada: {input}");
            let reparsed = KeyCombo::hotkey(&combo.to_string()).unwrap();
            assert_eq!(reparsed, combo, "releer: {expected}");
        }
    }

    #[test]
    fn parses_function_and_navigation_keys() {
        assert_eq!(KeyCombo::keys("F12").unwrap().to_string(), "F12");
        assert_eq!(KeyCombo::keys("arrowup").unwrap().to_string(), "Up");
        assert_eq!(
            KeyCombo::keys("F25"),
            Err(KeyError::UnknownToken("F25".into()))
        );
    }
}
