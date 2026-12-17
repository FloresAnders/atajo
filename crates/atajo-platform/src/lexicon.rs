use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

use flate2::read::GzDecoder;

// Frecuencias de palabras y bigramas en español (FrequencyWords / OpenSubtitles 2018, CC BY-SA 4.0;
// bigramas de wmkeyboard-data, CC BY-SA 4.0), empaquetados para funcionar sin internet.
static WORDS_GZ: &[u8] = include_bytes!("../data/es_words.txt.gz");
static BIGRAMS_GZ: &[u8] = include_bytes!("../data/es_bigrams.txt.gz");

#[derive(Debug, Clone)]
pub(crate) struct WordEntry {
    pub word: String,
    pub plain: String,
    pub loose: String,
    pub count: u32,
}

static WORDS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| parse_counts(WORDS_GZ));
static BIGRAMS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| parse_counts(BIGRAMS_GZ));
static WORD_ENTRIES: LazyLock<Vec<WordEntry>> = LazyLock::new(|| {
    let mut entries: Vec<WordEntry> = WORDS
        .iter()
        .map(|(word, count)| WordEntry {
            word: word.clone(),
            plain: fold_plain(word),
            loose: fold_loose(word),
            count: *count,
        })
        .collect();
    entries.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.word.cmp(&right.word))
    });
    entries
});

fn parse_counts(compressed: &[u8]) -> HashMap<String, u32> {
    let mut text = String::new();
    GzDecoder::new(compressed)
        .read_to_string(&mut text)
        .expect("los datos de frecuencia del español están dañados");
    text.lines()
        .filter_map(|line| {
            let (key, count) = line.rsplit_once(' ')?;
            Some((key.to_string(), count.parse().ok()?))
        })
        .collect()
}

pub fn word_count(word: &str) -> u32 {
    WORDS.get(word).copied().unwrap_or(0)
}

pub fn has_word(word: &str) -> bool {
    WORDS.contains_key(word)
}

pub fn bigram_count(first: &str, second: &str) -> u32 {
    let key = format!("{first} {second}");
    BIGRAMS.get(&key).copied().unwrap_or(0)
}

pub(crate) fn word_entries() -> &'static [WordEntry] {
    &WORD_ENTRIES
}

pub(crate) fn has_better_accented_variant(word: &str) -> bool {
    let Some(base) = WORDS.get(word).copied() else {
        return false;
    };
    if fold_plain(word) != word || fold_loose(word) != word {
        return false;
    }
    WORD_ENTRIES.iter().any(|entry| {
        entry.word != word && entry.loose == word && entry.count > base.saturating_mul(2)
    })
}

pub(crate) fn fold_plain(word: &str) -> String {
    word.to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ý' | 'ÿ' => 'y',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

pub(crate) fn fold_loose(word: &str) -> String {
    fold_plain(word).replace('ñ', "n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_spanish_frequencies_and_bigrams() {
        assert!(word_count("casa") > word_count("barrio"));
        assert_eq!(word_count("zzzzzz"), 0);
        assert!(has_word("hiciera"));
        assert!(!has_word("zzzzzz"));
        assert!(has_word("plástico"));
        assert!(has_word("almohada"));
        assert!(has_word("granada"));
        assert!(has_word("plasma"));
        assert!(has_word("mañana"));
        assert_eq!(fold_plain("corazón ñ"), "corazon ñ");
        assert_eq!(fold_loose("mañana"), "manana");
        assert!(bigram_count("estaba", "leyendo") > 0);
        assert_eq!(bigram_count("estaba", "zzzzzz"), 0);
        assert_eq!(bigram_count("zzzzzz", "leyendo"), 0);
    }
}
