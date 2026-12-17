use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextTransform {
    #[default]
    Upper,
    Lower,
}

impl TextTransform {
    pub fn apply(self, text: &str) -> String {
        match self {
            Self::Upper => text.to_uppercase(),
            Self::Lower => text.to_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_handles_accents_and_unicode() {
        assert_eq!(
            TextTransform::Upper.apply("hola ñandú, ¿qué tal? über"),
            "HOLA ÑANDÚ, ¿QUÉ TAL? ÜBER"
        );
    }

    #[test]
    fn lower_handles_accents_and_unicode() {
        assert_eq!(
            TextTransform::Lower.apply("HOLA ÑANDÚ, ¿QUÉ TAL? ÜBER"),
            "hola ñandú, ¿qué tal? über"
        );
    }

    #[test]
    fn default_mode_is_upper() {
        assert_eq!(TextTransform::default(), TextTransform::Upper);
        assert_eq!(TextTransform::default().apply("abc"), "ABC");
    }
}
