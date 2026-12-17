use crate::model::{Automation, Trigger};

pub const MAX_KEYWORD_CHARS: usize = 32;
const MAX_BUFFER_CHARS: usize = 64;

pub fn valid_keyword(keyword: &str) -> bool {
    let count = keyword.chars().count();
    (2..=MAX_KEYWORD_CHARS).contains(&count) && keyword.chars().all(is_keyword_char)
}

fn is_keyword_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn is_terminator(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionMatch {
    pub automation_id: String,
    pub erase: usize,
    pub terminator: char,
}

#[derive(Debug, Default)]
pub struct ExpansionBuffer {
    chars: Vec<char>,
}

impl ExpansionBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.chars.clear();
    }

    pub fn backspace(&mut self) {
        self.chars.pop();
    }

    pub fn type_char(&mut self, typed: char, automations: &[Automation]) -> Option<ExpansionMatch> {
        if is_terminator(typed) {
            let terminator = if typed == '\r' { '\n' } else { typed };
            let found = self.find_match(automations, terminator);
            self.chars.clear();
            return found;
        }
        if is_keyword_char(typed) {
            self.chars
                .push(typed.to_lowercase().next().unwrap_or(typed));
            if self.chars.len() > MAX_BUFFER_CHARS {
                self.chars.remove(0);
            }
        } else {
            self.chars.clear();
        }
        None
    }

    fn find_match(&self, automations: &[Automation], terminator: char) -> Option<ExpansionMatch> {
        let mut best: Option<ExpansionMatch> = None;
        for automation in automations {
            if !automation.enabled {
                continue;
            }
            let Trigger::TextExpansion { keyword } = &automation.trigger else {
                continue;
            };
            let keyword_chars: Vec<char> = keyword.to_lowercase().chars().collect();
            if keyword_chars.is_empty() || keyword_chars.len() > self.chars.len() {
                continue;
            }
            let start = self.chars.len() - keyword_chars.len();
            if self.chars[start..] != keyword_chars[..] {
                continue;
            }
            if start > 0 && is_keyword_char(self.chars[start - 1]) {
                continue;
            }
            let erase = keyword_chars.len() + 1;
            let longer = best.as_ref().is_none_or(|current| erase > current.erase);
            if longer {
                best = Some(ExpansionMatch {
                    automation_id: automation.id.clone(),
                    erase,
                    terminator,
                });
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;

    fn expansion(id: &str, keyword: &str, enabled: bool) -> Automation {
        Automation {
            id: id.into(),
            name: id.into(),
            enabled,
            trigger: Trigger::TextExpansion {
                keyword: keyword.into(),
            },
            actions: vec![Action::TypeText {
                text: "reemplazo".into(),
            }],
        }
    }

    fn type_text(
        buffer: &mut ExpansionBuffer,
        text: &str,
        rules: &[Automation],
    ) -> Option<ExpansionMatch> {
        let mut found = None;
        for c in text.chars() {
            found = buffer.type_char(c, rules);
        }
        found
    }

    #[test]
    fn expands_when_terminator_is_typed() {
        let rules = vec![expansion("a1", "gracias", true)];
        let mut buffer = ExpansionBuffer::new();
        assert_eq!(type_text(&mut buffer, "gracias", &rules), None);
        let found = buffer.type_char(' ', &rules).unwrap();
        assert_eq!(found.automation_id, "a1");
        assert_eq!(found.erase, 8);
        assert_eq!(found.terminator, ' ');
    }

    #[test]
    fn match_is_case_insensitive() {
        let rules = vec![expansion("a1", "gracias", true)];
        let mut buffer = ExpansionBuffer::new();
        let found = type_text(&mut buffer, "Gracias\n", &rules).unwrap();
        assert_eq!(found.terminator, '\n');
        assert_eq!(found.erase, 8);
    }

    #[test]
    fn keyword_inside_a_word_does_not_match() {
        let rules = vec![expansion("a1", "hola", true)];
        let mut buffer = ExpansionBuffer::new();
        assert_eq!(type_text(&mut buffer, "xhola ", &rules), None);
    }

    #[test]
    fn keyword_after_separator_matches() {
        let rules = vec![expansion("a1", "hola", true)];
        let mut buffer = ExpansionBuffer::new();
        assert!(type_text(&mut buffer, "decile hola ", &rules).is_some());
    }

    #[test]
    fn backspace_removes_typed_characters() {
        let rules = vec![expansion("a1", "hola", true)];
        let mut buffer = ExpansionBuffer::new();
        type_text(&mut buffer, "holx", &rules);
        buffer.backspace();
        assert_eq!(
            type_text(&mut buffer, "a ", &rules).unwrap().automation_id,
            "a1"
        );
    }

    #[test]
    fn non_keyword_char_clears_the_buffer() {
        let rules = vec![expansion("a1", "hola", true)];
        let mut buffer = ExpansionBuffer::new();
        type_text(&mut buffer, "ho,la", &rules);
        assert_eq!(type_text(&mut buffer, " ", &rules), None);
    }

    #[test]
    fn disabled_automations_are_ignored() {
        let rules = vec![expansion("a1", "hola", false)];
        let mut buffer = ExpansionBuffer::new();
        assert_eq!(type_text(&mut buffer, "hola ", &rules), None);
    }

    #[test]
    fn longest_keyword_wins() {
        let rules = vec![
            expansion("short", "gracias", true),
            expansion("long", "milgracias", true),
        ];
        let mut buffer = ExpansionBuffer::new();
        let found = type_text(&mut buffer, "milgracias ", &rules).unwrap();
        assert_eq!(found.automation_id, "long");
        assert_eq!(found.erase, 11);
    }

    #[test]
    fn keyword_validation_accepts_and_rejects() {
        assert!(valid_keyword("gracias"));
        assert!(valid_keyword("firma_correo"));
        assert!(valid_keyword("a.b-c"));
        assert!(!valid_keyword("a"));
        assert!(!valid_keyword("dos palabras"));
        assert!(!valid_keyword("correo@dominio"));
        assert!(!valid_keyword(&"x".repeat(MAX_KEYWORD_CHARS + 1)));
    }
}
