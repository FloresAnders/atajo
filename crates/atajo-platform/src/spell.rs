use std::collections::HashSet;

use serde::Serialize;

use crate::lexicon;
use crate::platform::PlatformError;

const POSITION_WEIGHT: f64 = 1.5;
const FREQUENCY_WEIGHT: f64 = 0.4;
const LEFT_BIGRAM_WEIGHT: f64 = 1.0;
const RIGHT_BIGRAM_WEIGHT: f64 = 0.3;
const EDIT_WEIGHT: f64 = 1.0;
const SILENT_H_BONUS: f64 = 2.5;
const K_CORRECTION_BONUS: f64 = 1.0;

const ASTA_HASTA_NEXT: &[&str] = &[
    "que", "el", "la", "los", "las", "un", "una", "unos", "unas", "mi", "tu", "su", "nuestro",
    "nuestra", "este", "esta", "estos", "estas", "ese", "esa", "esos", "esas", "aquel", "aquella",
    "donde", "cuando", "ahora", "luego", "pronto", "siempre", "nunca", "arriba", "abajo", "allí",
    "allá", "aquí", "todo", "toda", "todos", "todas", "muy", "más", "tanto", "tan", "en", "con",
    "por", "para",
];

const PERRO_DETERMINERS: &[&str] = &[
    "un", "el", "mi", "su", "tu", "este", "ese", "aquel", "del", "al",
];

const FUNCTION_WORDS: &[&str] = &[
    "que", "y", "o", "a", "ante", "bajo", "con", "contra", "de", "desde", "durante", "en", "entre",
    "hacia", "hasta", "mediante", "para", "por", "según", "sin", "sobre", "tras", "el", "la",
    "los", "las", "un", "una", "unos", "unas", "lo", "le", "les", "me", "te", "se", "nos", "os",
    "mi", "tu", "su", "mis", "tus", "sus", "nuestro", "nuestra", "este", "esta", "estos", "estas",
    "ese", "esa", "esos", "esas", "esto", "eso", "aquel", "aquella", "no", "sí", "si", "ya", "muy",
    "más", "pero", "sino", "porque", "pues", "aunque", "como", "cuando", "donde", "mientras",
    "también", "tampoco", "tan", "tanto", "todo", "toda", "todos", "todas",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordCheck {
    pub misspelled: bool,
    pub suggestions: Vec<String>,
}

pub trait Corrector {
    fn check(&self, word: &str) -> Result<WordCheck, PlatformError>;
}

impl<T: crate::platform::Platform + ?Sized> Corrector for T {
    fn check(&self, word: &str) -> Result<WordCheck, PlatformError> {
        self.check_word(word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordIssue {
    pub start: usize,
    pub end: usize,
    pub word: String,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellIssueView {
    pub word: String,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    pub text: String,
    pub issues: Vec<WordIssue>,
}

impl Analysis {
    pub fn views(&self) -> Vec<SpellIssueView> {
        self.issues
            .iter()
            .map(|issue| SpellIssueView {
                word: issue.word.clone(),
                suggestions: issue.suggestions.clone(),
            })
            .collect()
    }

    pub fn apply(&self, choices: &[Option<String>]) -> String {
        let mut result = String::with_capacity(self.text.len());
        let mut last = 0;
        for (index, issue) in self.issues.iter().enumerate() {
            result.push_str(&self.text[last..issue.start]);
            match chosen_replacement(choices.get(index).and_then(|choice| choice.as_deref())) {
                Some(replacement) => result.push_str(&match_case(&issue.word, replacement)),
                None => result.push_str(&issue.word),
            }
            last = issue.end;
        }
        result.push_str(&self.text[last..]);
        result
    }
}

pub fn correct_text<C: Corrector + ?Sized>(
    corrector: &C,
    text: &str,
) -> Result<String, PlatformError> {
    let found = tokens(text);
    let keys: Vec<String> = found
        .iter()
        .map(|(_, _, word)| word.to_lowercase())
        .collect();
    let mut result = String::with_capacity(text.len());
    let mut last = 0;
    for (index, &(start, end, word)) in found.iter().enumerate() {
        result.push_str(&text[last..start]);
        let previous = index.checked_sub(1).map(|position| keys[position].as_str());
        let next = keys.get(index + 1).map(String::as_str);
        match auto_replacement(corrector, word, previous, next)? {
            Some(suggestion) => result.push_str(&match_case(word, &suggestion)),
            None => result.push_str(word),
        }
        last = end;
    }
    result.push_str(&text[last..]);
    Ok(result)
}

fn auto_replacement<C: Corrector + ?Sized>(
    corrector: &C,
    word: &str,
    previous: Option<&str>,
    next: Option<&str>,
) -> Result<Option<String>, PlatformError> {
    let key = word.to_lowercase();
    if let Some(fixed) = forced_replacement(word, &key, previous, next) {
        return Ok(Some(fixed));
    }
    let check = corrector.check(word)?;
    if !check.misspelled {
        return Ok(None);
    }
    Ok(choose_suggestion(&key, &check.suggestions, previous, next))
}

fn forced_replacement(
    word: &str,
    key: &str,
    previous: Option<&str>,
    next: Option<&str>,
) -> Option<String> {
    match key {
        "avia" | "avía" | "abia" | "abía" => return Some("había".into()),
        "mui" => return Some("muy".into()),
        _ => {}
    }
    if word == "i"
        && next.is_some()
        && !previous.is_some_and(|item| {
            matches!(
                item,
                "letra" | "letras" | "vocal" | "vocales" | "símbolo" | "simbolo"
            )
        })
    {
        return Some("y".into());
    }
    if key == "asta" && next.is_some_and(|item| ASTA_HASTA_NEXT.contains(&item)) {
        return Some("hasta".into());
    }
    if key == "pero"
        && previous.is_some_and(|item| PERRO_DETERMINERS.contains(&item))
        && next.is_some_and(|item| !FUNCTION_WORDS.contains(&item))
    {
        return Some("perro".into());
    }
    if let Some(rest) = key.strip_prefix("isi") {
        let candidate = format!("hici{rest}");
        if lexicon::has_word(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn choose_suggestion(
    original: &str,
    suggestions: &[String],
    previous: Option<&str>,
    next: Option<&str>,
) -> Option<String> {
    let mut seen = HashSet::new();
    let mut best: Option<(f64, String)> = None;
    for (rank, raw) in suggestions.iter().enumerate() {
        let candidate = raw.trim().to_lowercase();
        if candidate.is_empty()
            || candidate == original
            || !candidate.chars().all(|ch| ch.is_alphabetic())
            || !seen.insert(candidate.clone())
        {
            continue;
        }
        let score = score_candidate(original, &candidate, rank, previous, next);
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

fn score_candidate(
    original: &str,
    candidate: &str,
    rank: usize,
    previous: Option<&str>,
    next: Option<&str>,
) -> f64 {
    let mut score = -(rank as f64) * POSITION_WEIGHT;
    score += FREQUENCY_WEIGHT * ln_count(lexicon::word_count(candidate));
    if let Some(previous) = previous {
        score += LEFT_BIGRAM_WEIGHT * ln_count(lexicon::bigram_count(previous, candidate));
    }
    if let Some(next) = next {
        score += RIGHT_BIGRAM_WEIGHT * ln_count(lexicon::bigram_count(candidate, next));
    }
    score -= EDIT_WEIGHT * (distance(original, candidate) as f64);
    if is_silent_h_variant(original, candidate) {
        score += SILENT_H_BONUS;
    }
    if replaces_k(original, candidate) {
        score += K_CORRECTION_BONUS;
    }
    score
}

fn ln_count(count: u32) -> f64 {
    (f64::from(count) + 1.0).ln()
}

fn is_silent_h_variant(original: &str, candidate: &str) -> bool {
    candidate.strip_prefix('h') == Some(original)
        || original
            .strip_prefix('h')
            .is_some_and(|rest| rest == candidate)
}

fn replaces_k(original: &str, candidate: &str) -> bool {
    original.contains('k') && candidate.matches('k').count() < original.matches('k').count()
}

fn distance(first: &str, second: &str) -> usize {
    let first: Vec<char> = first.chars().collect();
    let second: Vec<char> = second.chars().collect();
    let mut previous: Vec<usize> = (0..=second.len()).collect();
    for (row, left) in first.iter().enumerate() {
        let mut current = vec![row + 1; second.len() + 1];
        for (column, right) in second.iter().enumerate() {
            let substitution = previous[column] + usize::from(left != right);
            current[column + 1] = substitution
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }
        previous = current;
    }
    previous[second.len()]
}

pub fn analyze_text<C: Corrector + ?Sized>(
    corrector: &C,
    text: &str,
) -> Result<Analysis, PlatformError> {
    let mut issues = Vec::new();
    for (start, end, word) in tokens(text) {
        let check = corrector.check(word)?;
        if check.misspelled {
            issues.push(WordIssue {
                start,
                end,
                word: word.to_string(),
                suggestions: check.suggestions,
            });
        }
    }
    Ok(Analysis {
        text: text.to_string(),
        issues,
    })
}

pub fn match_case(original: &str, suggestion: &str) -> String {
    let letters: Vec<char> = original.chars().filter(|ch| ch.is_alphabetic()).collect();
    if letters.is_empty() {
        return suggestion.to_string();
    }
    let all_upper = letters.iter().all(|ch| ch.is_uppercase());
    if all_upper {
        return suggestion.to_uppercase();
    }
    let title_case =
        letters[0].is_uppercase() && letters.iter().skip(1).all(|ch| ch.is_lowercase());
    if title_case {
        let mut chars = suggestion.chars();
        let mut result = String::with_capacity(suggestion.len());
        if let Some(first) = chars.next() {
            result.extend(first.to_uppercase());
        }
        result.push_str(&chars.as_str().to_lowercase());
        return result;
    }
    suggestion.to_string()
}

fn chosen_replacement(value: Option<&str>) -> Option<&str> {
    value.filter(|item| !item.trim().is_empty())
}

pub(crate) fn tokens(text: &str) -> Vec<(usize, usize, &str)> {
    let mut result = Vec::new();
    let mut start: Option<usize> = None;
    for (index, ch) in text.char_indices() {
        if ch.is_alphabetic() {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            result.push((begin, index, &text[begin..index]));
        }
    }
    if let Some(begin) = start {
        result.push((begin, text.len(), &text[begin..]));
    }
    result
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    struct FakeCorrector {
        known: HashMap<String, Vec<String>>,
    }

    impl FakeCorrector {
        fn new(entries: &[(&str, &[&str])]) -> Self {
            let known = entries
                .iter()
                .map(|(word, suggestions)| {
                    (
                        word.to_string(),
                        suggestions.iter().map(|item| item.to_string()).collect(),
                    )
                })
                .collect();
            Self { known }
        }
    }

    impl Corrector for FakeCorrector {
        fn check(&self, word: &str) -> Result<WordCheck, PlatformError> {
            match self.known.get(word) {
                Some(suggestions) => Ok(WordCheck {
                    misspelled: true,
                    suggestions: suggestions.clone(),
                }),
                None => Ok(WordCheck {
                    misspelled: false,
                    suggestions: Vec::new(),
                }),
            }
        }
    }

    #[test]
    fn tokens_keep_accents_punctuation_and_line_breaks() {
        let text = "¿Qué tal, ñandú?\nMañana.";
        let found: Vec<&str> = tokens(text).into_iter().map(|(_, _, word)| word).collect();
        assert_eq!(found, vec!["Qué", "tal", "ñandú", "Mañana"]);
    }

    #[test]
    fn correct_text_fixes_words_and_keeps_the_rest() {
        let corrector = FakeCorrector::new(&[("holaa", &["hola"]), ("mundo", &["mundo"])]);
        let corrected = correct_text(&corrector, "Decí holaa, mundo.\n¡Hola!").unwrap();
        assert_eq!(corrected, "Decí hola, mundo.\n¡Hola!");
    }

    #[test]
    fn correct_text_applies_case_format_to_suggestions() {
        let corrector = FakeCorrector::new(&[
            ("HOLAA", &["hola"]),
            ("Holaa", &["hola"]),
            ("holaa", &["Hola"]),
        ]);
        assert_eq!(
            correct_text(&corrector, "HOLAA Holaa holaa").unwrap(),
            "HOLA Hola hola"
        );
    }

    #[test]
    fn correct_text_keeps_word_when_there_are_no_suggestions() {
        let corrector = FakeCorrector::new(&[("zzz", &[])]);
        assert_eq!(correct_text(&corrector, "zzz fin").unwrap(), "zzz fin");
    }

    #[test]
    fn analyze_text_reports_offsets_and_views() {
        let corrector = FakeCorrector::new(&[("palbra", &["palabra"]), ("oracion", &["oración"])]);
        let analysis = analyze_text(&corrector, "Una palbra en la oracion.").unwrap();
        assert_eq!(analysis.issues.len(), 2);
        assert_eq!(
            &analysis.text[analysis.issues[0].start..analysis.issues[0].end],
            "palbra"
        );
        assert_eq!(analysis.issues[0].suggestions, vec!["palabra"]);
        assert_eq!(
            analysis.views(),
            vec![
                SpellIssueView {
                    word: "palbra".into(),
                    suggestions: vec!["palabra".into()],
                },
                SpellIssueView {
                    word: "oracion".into(),
                    suggestions: vec!["oración".into()],
                },
            ]
        );
    }

    #[test]
    fn apply_uses_choices_and_keeps_unchanged_words() {
        let corrector = FakeCorrector::new(&[("palbra", &["palabra"]), ("oracion", &["oración"])]);
        let analysis = analyze_text(&corrector, "Una palbra en la oracion.").unwrap();
        assert_eq!(
            analysis.apply(&[Some("palabra".into()), None]),
            "Una palabra en la oracion."
        );
        assert_eq!(
            analysis.apply(&[None, Some("oración".into())]),
            "Una palbra en la oración."
        );
        assert_eq!(analysis.apply(&[]), "Una palbra en la oracion.");
    }

    #[test]
    fn apply_preserves_case_of_the_original_word() {
        let corrector = FakeCorrector::new(&[("PALBRA", &["palabra"]), ("Palbra", &["palabra"])]);
        let analysis = analyze_text(&corrector, "PALBRA Palbra").unwrap();
        assert_eq!(
            analysis.apply(&[Some("palabra".into()), Some("palabra".into())]),
            "PALABRA Palabra"
        );
    }

    #[test]
    fn match_case_handles_unicode() {
        assert_eq!(match_case("ÑANDÚ", "ñandú"), "ÑANDÚ");
        assert_eq!(match_case("Ñandú", "ñandú"), "Ñandú");
        assert_eq!(match_case("ñandú", "Ñandú"), "Ñandú");
    }

    const SAMPLE_TEXT: &str = "En la tard salí a caminar por el parqe de mi barió. El dia estaba muy bonito i el sol brillaba con mucha fuersa en el sielo asul. Mientras caminaba, bi a un pero pekeño que corría detras de una pelota roja que abía caido serca de un arvol grande. Su dueño, un señor mayor con somvrero, se reia mucho mirando como el animalito saltava de alegría sin parar.\nDespues me senté en una vanca de madera para descansar un rato y comerme un elado de fresa que avia conprado en la tienda de la esqina. El sabor estava delisioso y muy refrescante para el kalor que hacía. A mi lado se sentó una muchacha que estaba leyend un libro muy grueso i paresía mui consetrada en la istoria.\nCuando empesó a oscureser, las luses de la calle se ensendieron poco a poco y el viento se puso un poko fresco. Decidí volver a mi kasa antes de que se isiera más noche. Al llegar, preparé una sena lijera i me puse a ver mi serie faborita en la televición asta que me dio sueño y me fui a dormir.";

    const SAMPLE_EXPECTED: &str = "En la tarde salí a caminar por el parque de mi barrio. El día estaba muy bonito y el sol brillaba con mucha fuerza en el cielo azul. Mientras caminaba, vi a un perro pequeño que corría detrás de una pelota roja que había caído cerca de un árbol grande. Su dueño, un señor mayor con sombrero, se reía mucho mirando como el animalito saltaba de alegría sin parar.\nDespués me senté en una banca de madera para descansar un rato y comerme un helado de fresa que había comprado en la tienda de la esquina. El sabor estaba delicioso y muy refrescante para el calor que hacía. A mi lado se sentó una muchacha que estaba leyendo un libro muy grueso y parecía muy concentrada en la historia.\nCuando empezó a oscurecer, las luces de la calle se encendieron poco a poco y el viento se puso un poco fresco. Decidí volver a mi casa antes de que se hiciera más noche. Al llegar, preparé una cena ligera y me puse a ver mi serie favorita en la televisión hasta que me dio sueño y me fui a dormir.";

    const SAMPLE_SUGGESTIONS: &[(&str, &[&str])] = &[
        (
            "tard",
            &[
                "tarde", "tarda", "tardó", "tardé", "tardo", "tarad", "taré", "tare",
            ],
        ),
        (
            "parqe",
            &[
                "parque", "parte", "pare", "parqué", "parce", "parle", "parre", "paré", "parpe",
                "paree",
            ],
        ),
        (
            "barió",
            &[
                "varió", "barrió", "abrió", "bario", "barrio", "barión", "vario", "batió", "carió",
                "varié",
            ],
        ),
        ("dia", &["día", "dio", "di", "da", "diga"]),
        ("fuersa", &["fuerza"]),
        (
            "sielo",
            &[
                "cielo", "suelo", "hielo", "selo", "silo", "Siero", "mielo", "siego", "sieso",
                "nielo",
            ],
        ),
        ("asul", &["azul"]),
        (
            "bi",
            &[
                "vi", "va", "ve", "bis", "di", "ni", "si", "ti", "bip", "bit",
            ],
        ),
        ("pekeño", &["pequeño"]),
        ("detras", &["detrás"]),
        ("abía", &["avía", "había", "abría", "avíe", "avío"]),
        ("caido", &["caído"]),
        ("serca", &["cerca"]),
        ("arvol", &["árbol"]),
        ("somvrero", &["sombrero"]),
        (
            "reia",
            &[
                "reía", "reina", "recia", "regia", "reya", "raía", "rea", "roía",
            ],
        ),
        ("saltava", &["saltaba", "saltada", "soltaba"]),
        ("Despues", &["Después"]),
        ("vanca", &["banca"]),
        (
            "elado",
            &[
                "erado", "elido", "eludo", "alado", "e lado", "helado", "lado", "celado", "melado",
                "elato",
            ],
        ),
        (
            "avia",
            &[
                "avía", "avisa", "aviva", "aviad", "aviar", "avió", "avica", "avié", "avíe", "avío",
            ],
        ),
        ("conprado", &["comprado"]),
        ("esqina", &["esquina", "espina"]),
        ("estava", &["estaba"]),
        (
            "delisioso",
            &["delicioso", "delirioso", "deliciosa", "deliciosos"],
        ),
        ("kalor", &["calor", "valor", "palor"]),
        ("leyend", &["leyenda", "leyendo", "Leyden"]),
        ("paresía", &["parusía", "parecía", "paresa", "parresia"]),
        (
            "consetrada",
            &[
                "concertada",
                "concentrada",
                "consagrada",
                "consternada",
                "conservada",
                "constelada",
                "concentrado",
                "constada",
                "cosetada",
                "costrada",
            ],
        ),
        ("istoria", &["historia"]),
        ("empesó", &["empezó"]),
        ("oscureser", &["oscurecer", "escurecer", "oscurecerá"]),
        (
            "luses",
            &[
                "luces", "luxes", "ruses", "lases", "lises", "loses", "lusas", "lusos", "puses",
                "luises",
            ],
        ),
        ("ensendieron", &["encendieron"]),
        (
            "poko",
            &[
                "poco", "pozo", "pojo", "pobo", "podo", "poca", "popo", "poro", "poso", "poyo",
            ],
        ),
        (
            "kasa",
            &[
                "casa", "masa", "kisa", "basa", "pasa", "tasa", "lasa", "caza", "jasa", "kava",
            ],
        ),
        ("isiera", &["asiera", "insiera", "isidra", "asierra"]),
        (
            "sena",
            &[
                "Sena", "cena", "seña", "seno", "sean", "sema", "sana", "sea", "senda", "suena",
            ],
        ),
        (
            "lijera",
            &[
                "ligera", "lajera", "lijara", "lijará", "libera", "lidera", "liera", "limera",
                "linera", "dijera",
            ],
        ),
        ("faborita", &["favorita"]),
        ("televición", &["televisión"]),
    ];

    #[test]
    fn corrects_sample_text_with_windows_suggestions() {
        let corrector = FakeCorrector::new(SAMPLE_SUGGESTIONS);
        assert_eq!(
            correct_text(&corrector, SAMPLE_TEXT).unwrap(),
            SAMPLE_EXPECTED
        );
    }

    #[test]
    fn keeps_valid_words_and_valid_special_cases_untouched() {
        let corrector = FakeCorrector::new(&[]);
        let text = "Un perro pequeño, el asta de la bandera y la letra i. No me pongas un pero, por favor. La cena y el día. I am fine.";
        assert_eq!(correct_text(&corrector, text).unwrap(), text);
    }

    #[test]
    fn fixes_standalone_i_only_when_it_works_as_a_conjunction() {
        let corrector = FakeCorrector::new(&[]);
        assert_eq!(
            correct_text(&corrector, "Bonito i el sol i la luna.").unwrap(),
            "Bonito y el sol y la luna."
        );
        assert_eq!(
            correct_text(&corrector, "La letra i es una vocal.").unwrap(),
            "La letra i es una vocal."
        );
    }

    #[test]
    fn fixes_common_confusions_with_context() {
        let corrector = FakeCorrector::new(&[("pekeño", &["pequeño"])]);
        let text = "Vi a un pero pekeño, mui bonito. Se isiera tarde, avia que volver asta que llegara. El asta de la bandera sigue ahí.";
        assert_eq!(
            correct_text(&corrector, text).unwrap(),
            "Vi a un perro pequeño, muy bonito. Se hiciera tarde, había que volver hasta que llegara. El asta de la bandera sigue ahí."
        );
    }

    #[test]
    fn prefers_frequent_and_contextual_suggestions_over_the_first_one() {
        let corrector = FakeCorrector::new(&[
            ("barió", &["varió", "barrió", "abrió", "bario", "barrio"]),
            ("leyend", &["leyenda", "leyendo", "Leyden"]),
            (
                "elado",
                &[
                    "erado", "elido", "eludo", "alado", "e lado", "helado", "lado",
                ],
            ),
            (
                "sena",
                &[
                    "Sena", "cena", "seña", "seno", "sean", "sana", "sea", "suena",
                ],
            ),
        ]);
        assert_eq!(
            correct_text(&corrector, "de mi barió").unwrap(),
            "de mi barrio"
        );
        assert_eq!(
            correct_text(&corrector, "estaba leyend un libro").unwrap(),
            "estaba leyendo un libro"
        );
        assert_eq!(
            correct_text(&corrector, "comerme un elado de fresa").unwrap(),
            "comerme un helado de fresa"
        );
        assert_eq!(
            correct_text(&corrector, "una sena ligera").unwrap(),
            "una cena ligera"
        );
    }

    #[test]
    fn keeps_windows_order_when_candidates_tie() {
        let corrector = FakeCorrector::new(&[("aaaa", &["bbbb", "cccc"])]);
        assert_eq!(correct_text(&corrector, "aaaa").unwrap(), "bbbb");
    }
}
