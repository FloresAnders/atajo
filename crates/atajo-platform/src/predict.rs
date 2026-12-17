use std::collections::HashMap;

use crate::lexicon::{self, WordEntry};
use crate::spell::match_case;

const CONTEXT_WEIGHT: f64 = 1.0;
const MIN_FAMILY_SHARE: f64 = 0.05;
const MAX_OPTIONS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictionPlan {
    pub before: String,
    pub prefix: String,
    pub after: String,
    pub options: Vec<String>,
}

impl PredictionPlan {
    pub fn complete_with(&self, word: &str) -> String {
        format!(
            "{}{}{}",
            self.before,
            match_case(&self.prefix, word),
            self.after
        )
    }

    pub fn requires_choice(&self) -> bool {
        self.options.len() > 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PredictionError {
    #[error("No hay ninguna palabra para completar en el texto seleccionado.")]
    NoWord,
    #[error(
        "«{0}» ya es una palabra completa. Escribí solo el comienzo de la palabra que querés completar."
    )]
    AlreadyComplete(String),
    #[error("No encontré palabras que empiecen con «{0}».")]
    NoMatches(String),
}

pub fn plan_prediction(text: &str) -> Result<PredictionPlan, PredictionError> {
    let found = crate::spell::tokens(text);
    let Some(&(start, end, word)) = found.last() else {
        return Err(PredictionError::NoWord);
    };
    let lower = word.to_lowercase();
    if lexicon::has_word(&lower) && !lexicon::has_better_accented_variant(&lower) {
        return Err(PredictionError::AlreadyComplete(word.to_string()));
    }
    let previous = found
        .len()
        .checked_sub(2)
        .map(|index| found[index].2.to_lowercase());
    let options = completions(&lower, previous.as_deref());
    if options.is_empty() {
        return Err(PredictionError::NoMatches(word.to_string()));
    }
    Ok(PredictionPlan {
        before: text[..start].to_string(),
        prefix: word.to_string(),
        after: text[end..].to_string(),
        options,
    })
}

fn completions(prefix: &str, previous: Option<&str>) -> Vec<String> {
    let keep_ene = lexicon::fold_plain(prefix).contains('ñ');
    let needle = if keep_ene {
        lexicon::fold_plain(prefix)
    } else {
        lexicon::fold_loose(prefix)
    };
    let mut families: HashMap<String, (f64, u32, String)> = HashMap::new();
    for entry in lexicon::word_entries() {
        if entry.word == prefix {
            continue;
        }
        let key = if keep_ene { &entry.plain } else { &entry.loose };
        if !key.starts_with(&needle) {
            continue;
        }
        let score = score_candidate(entry, previous);
        let family = family_key(&entry.word);
        let slot = families
            .entry(family)
            .or_insert_with(|| (score, entry.count, entry.word.clone()));
        if score > slot.0 {
            *slot = (score, entry.count, entry.word.clone());
        }
    }
    if families.is_empty() {
        return Vec::new();
    }
    let top_count = families
        .values()
        .map(|(_, count, _)| *count)
        .max()
        .unwrap_or(0);
    let threshold = (f64::from(top_count) * MIN_FAMILY_SHARE).max(1.0);
    let mut viable: Vec<(f64, String)> = families
        .into_values()
        .filter(|(_, count, _)| f64::from(*count) >= threshold)
        .map(|(score, _, word)| (score, word))
        .collect();
    viable.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then_with(|| left.1.cmp(&right.1))
    });
    viable.truncate(MAX_OPTIONS);
    viable.into_iter().map(|(_, word)| word).collect()
}

fn score_candidate(entry: &WordEntry, previous: Option<&str>) -> f64 {
    let mut score = (f64::from(entry.count) + 1.0).ln();
    if let Some(previous) = previous {
        score +=
            CONTEXT_WEIGHT * (f64::from(lexicon::bigram_count(previous, &entry.word)) + 1.0).ln();
    }
    score
}

fn family_key(word: &str) -> String {
    let mut key = lexicon::fold_loose(word);
    if key.ends_with('s') && key.chars().count() > 2 {
        key.pop();
    }
    if key
        .chars()
        .last()
        .is_some_and(|ch| matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u'))
    {
        key.pop();
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completed(text: &str) -> String {
        let plan = plan_prediction(text).unwrap();
        plan.complete_with(&plan.options[0])
    }

    #[test]
    fn completes_the_requested_examples() {
        assert_eq!(completed("plasti"), "plástico");
        assert_eq!(completed("almoha"), "almohada");
        assert_eq!(completed("grana"), "granada");
        assert_eq!(plan_prediction("plasti").unwrap().options, vec!["plástico"]);
        assert_eq!(plan_prediction("almoha").unwrap().options, vec!["almohada"]);
        assert_eq!(plan_prediction("grana").unwrap().options, vec!["granada"]);
    }

    #[test]
    fn offers_plasma_and_plastico_for_plas() {
        let plan = plan_prediction("plas").unwrap();
        assert_eq!(plan.options, vec!["plástico", "plasma"]);
        assert!(plan.requires_choice());
    }

    #[test]
    fn keeps_case_punctuation_and_surrounding_text() {
        assert_eq!(completed("Plasti"), "Plástico");
        assert_eq!(completed("PLASTI"), "PLÁSTICO");
        assert_eq!(completed("Arbol"), "Árbol");
        assert_eq!(completed("Quiero plasti, "), "Quiero plástico, ");
        assert_eq!(
            completed("Voy a comprar plasti."),
            "Voy a comprar plástico."
        );
        assert_eq!(completed("Hola, almoha!"), "Hola, almohada!");
    }

    #[test]
    fn handles_ene_and_accents_in_the_prefix() {
        assert_eq!(completed("mañ"), "mañana");
        assert_eq!(completed("manana"), "mañana");
        assert_eq!(completed("arbol"), "árbol");
        assert_eq!(completed("coraz"), "corazón");
    }

    #[test]
    fn uses_the_previous_word_for_context() {
        assert_eq!(completed("el niñ"), "el niño");
        assert_eq!(completed("una grana"), "una granada");
        let plan = plan_prediction("de plas").unwrap();
        assert_eq!(plan.options, vec!["plástico", "plasma"]);
    }

    #[test]
    fn rejects_complete_words_and_missing_matches() {
        assert_eq!(
            plan_prediction("casa"),
            Err(PredictionError::AlreadyComplete("casa".into()))
        );
        assert_eq!(
            plan_prediction("Hola mundo"),
            Err(PredictionError::AlreadyComplete("mundo".into()))
        );
        assert_eq!(
            plan_prediction("zzzz"),
            Err(PredictionError::NoMatches("zzzz".into()))
        );
        assert_eq!(plan_prediction(""), Err(PredictionError::NoWord));
        assert_eq!(plan_prediction("123."), Err(PredictionError::NoWord));
    }
}
