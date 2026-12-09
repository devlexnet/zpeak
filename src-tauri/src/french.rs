//! French pronunciation for Kokoro (ADR 0008, as for Spanish): spelling rules that turn a French
//! word into the phonemes Kokoro's French Voice was trained on, as espeak-ng writes them, with
//! the stress mark on the last syllable. French spelling is far less regular than Spanish or
//! Italian: final consonants are mostly silent, vowels combine ("eau", "oi", "ou") and turn nasal
//! before n or m. The rules cover those patterns, and the commonest short words, whose
//! spelling the rules would get wrong, are listed with their sounds. Known misses: verb endings
//! "-ent" ("ils parlent" is said "parlɑ̃"), liaison, and loanwords.

use crate::spoken;

/// Common words whose sounds the rules would get wrong, or that are unstressed.
const WORDS: &[(&str, &str)] = &[
    ("le", "lə"),
    ("la", "la"),
    ("les", "le"),
    ("de", "də"),
    ("des", "de"),
    ("du", "dy"),
    ("un", "œ̃"),
    ("une", "yn"),
    ("et", "e"),
    ("est", "ɛ"),
    ("es", "ɛ"),
    ("je", "ʒə"),
    ("tu", "ty"),
    ("il", "il"),
    ("ils", "il"),
    ("elle", "ɛl"),
    ("elles", "ɛl"),
    ("nous", "nu"),
    ("vous", "vu"),
    ("on", "ɔ̃"),
    ("ne", "nə"),
    ("que", "kə"),
    ("qui", "ki"),
    ("ce", "sə"),
    ("ces", "se"),
    ("se", "sə"),
    ("ses", "se"),
    ("me", "mə"),
    ("mes", "me"),
    ("te", "tə"),
    ("tes", "te"),
    ("en", "ɑ̃"),
    ("au", "o"),
    ("aux", "o"),
    ("ou", "u"),
    ("où", "u"),
    ("oui", "wi"),
    ("pas", "pa"),
    ("plus", "ply"),
    ("mais", "mɛ"),
    ("très", "tʁɛ"),
    ("avec", "avɛk"),
    ("dans", "dɑ̃"),
    ("sur", "syʁ"),
    ("pour", "puʁ"),
    ("par", "paʁ"),
    ("sont", "sɔ̃"),
    ("ont", "ɔ̃"),
    ("a", "a"),
    ("à", "a"),
    ("y", "i"),
    ("eu", "y"),
    ("monsieur", "məsjø"),
    ("femme", "fam"),
    ("fils", "fis"),
    ("ville", "vil"),
    ("mille", "mil"),
    ("tous", "tus"),
    ("six", "sis"),
    ("dix", "dis"),
    ("huit", "ɥit"),
    ("sept", "sɛt"),
    ("vingt", "vɛ̃"),
    ("cent", "sɑ̃"),
    ("cinq", "sɛ̃k"),
    ("neuf", "nœf"),
    ("oeuf", "œf"),
    ("œuf", "œf"),
    ("chez", "ʃe"),
    ("aussi", "osi"),
    ("encore", "ɑ̃kɔʁ"),
    ("ici", "isi"),
    // Elisions, joined by `spoken::sentences`: "c'est", "n'est", "s'il", "qu'est".
    ("cest", "sɛ"),
    ("nest", "nɛ"),
    ("sest", "sɛ"),
    ("sil", "sil"),
    ("quest", "kɛ"),
    ("hier", "jɛʁ"),
];

/// Words said without a stress mark.
const UNSTRESSED: &[&str] = &[
    "le", "la", "les", "de", "des", "du", "un", "une", "et", "je", "tu", "il", "ils", "elle", "elles", "nous", "vous",
    "on", "ne", "que", "qui", "ce", "ces", "se", "ses", "me", "mes", "te", "tes", "en", "au", "aux", "ou", "à", "a",
    "y", "par", "pour", "sur", "dans", "avec", "mais",
];

const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzàâæçéèêëîïôœùûüÿ";

/// French for [`spoken::sentences`].
pub const RULES: spoken::Rules = spoken::Rules {
    alphabet: ALPHABET,
    word: phonemes,
    number: number_words,
    percent: "pour cent",
};

/// Phonemes that are vowels, for the stress mark.
const VOWELS: &[&str] = &[
    "a", "e", "ɛ", "i", "o", "ɔ", "u", "y", "ø", "œ", "ə", "ɑ̃", "ɔ̃", "ɛ̃", "œ̃",
];

fn letter_vowel(c: char) -> bool {
    "aeiouyàâæéèêëîïôœùûüÿ".contains(c)
}

/// The phonemes for one French word, or None if it has letters French doesn't use.
pub fn phonemes(word: &str) -> Option<String> {
    // Elisions arrive joined ("lhomme" for "l'homme"); the rules read them as one word.
    let lower = word.to_lowercase().replace(['\'', '’'], "");
    let w: Vec<char> = lower.chars().collect();
    if w.is_empty() || !w.iter().all(|c| ALPHABET.contains(*c)) {
        return None;
    }
    let sounds = match WORDS.iter().find(|(k, _)| *k == lower) {
        Some((_, s)) => split_sounds(s),
        None => sounds(&w),
    };
    let last_vowel = sounds.iter().rposition(|s| VOWELS.contains(&s.as_str()));
    let stressed = last_vowel.filter(|_| !UNSTRESSED.contains(&lower.as_str()));
    let mut out = String::new();
    for (i, s) in sounds.iter().enumerate() {
        if Some(i) == stressed {
            out.push('ˈ');
        }
        out.push_str(s);
    }
    (!out.is_empty()).then_some(out)
}

/// A listed word's sounds, one per phoneme, with a nasal mark kept on its vowel.
fn split_sounds(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in s.chars() {
        if c == '\u{303}' {
            if let Some(last) = out.last_mut() {
                last.push(c);
            }
        } else {
            out.push(c.to_string());
        }
    }
    out
}

fn sounds(w: &[char]) -> Vec<String> {
    let at = |i: usize| w.get(i).copied();
    let rest = |i: usize| -> String { w[i.min(w.len())..].iter().collect() };
    let vowel_at = |i: usize| at(i).is_some_and(letter_vowel);
    let n = w.len();
    // Where the spoken word ends: final e, and most final consonants, are silent.
    let end = spoken_end(w);
    // A nasal vowel: n or m not followed by a vowel or another n or m.
    let nasal_at = |i: usize| {
        matches!(at(i), Some('n' | 'm'))
            && !vowel_at(i + 1)
            && !matches!(at(i + 1), Some('n' | 'm'))
            && (i < end || i + 1 >= n)
    };
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: &str| out.push(s.to_owned());
    let mut i = 0;
    while i < end {
        let c = w[i];
        let next = at(i + 1);
        let r = rest(i);
        let mut step = 1;
        match c {
            'e' if r.starts_with("eau") => {
                push("o");
                step = 3;
            }
            'a' | 'â' if r.starts_with("au") => {
                push("o");
                step = 2;
            }
            'a' if r.starts_with("ai") && nasal_at(i + 2) => {
                push("ɛ̃");
                step = 3;
            }
            'a' if r.starts_with("ail") && i + 3 >= end => {
                push("a");
                push("j");
                step = 3;
            }
            'a' if r.starts_with("ai") || r.starts_with("aî") => {
                push("ɛ");
                step = 2;
            }
            'e' if r.starts_with("ei") && nasal_at(i + 2) => {
                push("ɛ̃");
                step = 3;
            }
            'e' if r.starts_with("eil") => {
                push("ɛ");
                push("j");
                step = if r.starts_with("eill") { 4 } else { 3 };
            }
            'e' if r.starts_with("ei") => {
                push("ɛ");
                step = 2;
            }
            'e' | 'o' | 'œ' if r.starts_with("eu") || r.starts_with("œu") || r.starts_with("oeu") => {
                push("ø");
                step = if r.starts_with("oeu") { 3 } else { 2 };
            }
            'o' if r.starts_with("oin") && nasal_at(i + 2) => {
                push("w");
                push("ɛ̃");
                step = 3;
            }
            'o' if r.starts_with("oi") || r.starts_with("oî") => {
                push("w");
                push("a");
                step = 2;
            }
            'o' if r.starts_with("ou") || r.starts_with("où") || r.starts_with("oû") => {
                push(if vowel_at(i + 2) { "w" } else { "u" });
                step = 2;
            }
            'i' if r.starts_with("ill") && i > 0 && letter_vowel(w[i - 1]) => {
                push("j");
                step = 3;
            }
            'i' if r.starts_with("ill") => {
                push("i");
                push("j");
                step = 3;
            }
            'i' if r.starts_with("ien") && nasal_at(i + 2) => {
                push("j");
                push("ɛ̃");
                step = 3;
            }
            'a' | 'e' if nasal_at(i + 1) => {
                push("ɑ̃");
                step = 2;
            }
            'o' if nasal_at(i + 1) => {
                push("ɔ̃");
                step = 2;
            }
            'i' | 'y' | 'u' if nasal_at(i + 1) => {
                push(if c == 'u' { "œ̃" } else { "ɛ̃" });
                step = 2;
            }
            'a' | 'à' | 'â' => push("a"),
            'é' => push("e"),
            'è' | 'ê' | 'ë' => push("ɛ"),
            'e' => {
                // Before two consonants, or a consonant that ends the word: ɛ ("mer", "belle").
                let closed = at(i + 1).is_some_and(|c| !letter_vowel(c))
                    && (at(i + 2).is_some_and(|c| !letter_vowel(c) && c != 'h') || i + 2 >= end);
                if i + 2 >= n && matches!(next, Some('r' | 'z')) && n > 3 {
                    // "parler", "chez": é, and the r or z is silent.
                    push("e");
                    step = 2;
                } else if closed {
                    push("ɛ");
                } else if i + 1 >= end {
                    // A last e before silent letters is silent.
                } else {
                    push("ə");
                }
            }
            'i' | 'î' | 'ï' => push(if vowel_at(i + 1) { "j" } else { "i" }),
            'y' | 'ÿ' => push(if vowel_at(i + 1) && i > 0 { "j" } else { "i" }),
            // Open before a said consonant ("porte"), closed at the end or before a z sound ("chose").
            'o' | 'ô' => push(if i + 1 >= end || c == 'ô' || (next == Some('s') && vowel_at(i + 2)) {
                "o"
            } else {
                "ɔ"
            }),
            'u' | 'ù' | 'û' | 'ü' => push(if vowel_at(i + 1) && next != Some('e') {
                "ɥ"
            } else {
                "y"
            }),
            'æ' => push("e"),
            'c' if next == Some('h') => {
                push("ʃ");
                step = 2;
            }
            'c' | 'ç' => push(if c == 'ç' || matches!(next, Some('e' | 'i' | 'y' | 'é' | 'è' | 'ê')) {
                "s"
            } else {
                "k"
            }),
            'g' if next == Some('n') => {
                push("ɲ");
                step = 2;
            }
            'g' if next == Some('u') && matches!(at(i + 2), Some('e' | 'i' | 'y' | 'é' | 'è')) => {
                push("ɡ");
                step = 2;
            }
            'g' if next == Some('e') && matches!(at(i + 2), Some('a' | 'o' | 'u')) => {
                push("ʒ");
                step = 2;
            }
            'g' => push(if matches!(next, Some('e' | 'i' | 'y' | 'é' | 'è' | 'ê')) {
                "ʒ"
            } else {
                "ɡ"
            }),
            'q' => {
                push("k");
                if next == Some('u') {
                    step = 2;
                }
            }
            'p' if next == Some('h') => {
                push("f");
                step = 2;
            }
            't' if next == Some('h') => {
                push("t");
                step = 2;
            }
            't' if r.starts_with("tion") && i > 0 => {
                push("s");
            }
            's' => {
                if next == Some('s') {
                    push("s");
                    step = 2;
                } else if i > 0 && letter_vowel(w[i - 1]) && vowel_at(i + 1) {
                    push("z");
                } else {
                    push("s");
                }
            }
            'x' => {
                push("k");
                push("s");
            }
            'h' => {}
            'j' => push("ʒ"),
            'r' => push("ʁ"),
            'w' => push("w"),
            'z' => push("z"),
            'b' | 'd' | 'f' | 'k' | 'l' | 'm' | 'n' | 'p' | 't' | 'v' => {
                // Doubled consonants are said once.
                if next == Some(c) {
                    step = 2;
                }
                let s = c.to_string();
                push(&s);
            }
            _ => {}
        }
        i += step;
    }
    out
}

/// How many letters of `w` are said: a final e, and most final consonants (not c, f, l, r), are
/// silent, as are "es", "ent" after a vowel sound ("aient"), and "e" plus silent consonants.
fn spoken_end(w: &[char]) -> usize {
    let mut end = w.len();
    if end <= 2 {
        return end;
    }
    let s: String = w.iter().collect();
    if s.ends_with("aient") {
        return end - 3;
    }
    // Plural and silent final consonants.
    while end > 2 && matches!(w[end - 1], 's' | 'x' | 'z' | 't' | 'd' | 'p' | 'g') {
        // "-er" and "-ez" are handled where the e is read.
        if w[end - 1] == 'z' && w[end - 2] == 'e' {
            break;
        }
        end -= 1;
    }
    // A final e after a consonant is silent ("table", "parle"); "ée" keeps its é.
    if end > 2 && w[end - 1] == 'e' && (!letter_vowel(w[end - 2]) || w[end - 2] == 'é') {
        end -= 1;
    }
    end
}

const UNITS: [&str; 17] = [
    "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize",
    "quatorze", "quinze", "seize",
];
const TENS: [&str; 7] = ["", "dix", "vingt", "trente", "quarante", "cinquante", "soixante"];

/// A number as written ("60 000", "3,5", "2026") in French words. A dot between groups of three
/// digits separates thousands; a comma, or another dot, starts the decimals.
pub fn number_words(number: &str) -> String {
    let whole = number.split(',').next().unwrap_or(number);
    let groups: Vec<&str> = whole.split('.').collect();
    let thousands = groups.len() > 1 && groups[1..].iter().all(|g| g.len() == 3);
    let number = if thousands {
        number.replace('.', "")
    } else {
        number.to_owned()
    };
    if let Some((whole, decimals)) = number.split_once([',', '.']) {
        let decimals = if decimals.starts_with('0') || decimals.len() > 3 {
            digits(decimals)
        } else {
            number_words(decimals)
        };
        return format!("{} virgule {decimals}", number_words(whole));
    }
    match number.parse::<u64>() {
        Ok(n) if n < 1_000_000_000_000 && !(number.len() > 1 && number.starts_with('0')) => integer(n),
        _ => digits(&number),
    }
}

fn digits(s: &str) -> String {
    s.chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| UNITS[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

fn below_hundred(n: u64) -> String {
    let n = n as usize;
    match n {
        0..17 => UNITS[n].into(),
        17..20 => format!("dix-{}", UNITS[n - 10]),
        70..80 => match n - 60 {
            11 => "soixante et onze".into(),
            r => format!("soixante-{}", below_hundred(r as u64)),
        },
        80 => "quatre-vingts".into(),
        81..100 => format!("quatre-vingt-{}", below_hundred((n - 80) as u64)),
        _ => match n % 10 {
            0 => TENS[n / 10].into(),
            1 => format!("{} et un", TENS[n / 10]),
            u => format!("{}-{}", TENS[n / 10], UNITS[u]),
        },
    }
}

fn below_thousand(n: u64) -> String {
    let (h, r) = (n / 100, n % 100);
    let head = match h {
        0 => String::new(),
        1 => "cent".into(),
        h if r == 0 => format!("{} cents", UNITS[h as usize]),
        h => format!("{} cent", UNITS[h as usize]),
    };
    match (h, r) {
        (0, r) => below_hundred(r),
        (_, 0) => head,
        (_, r) => format!("{head} {}", below_hundred(r)),
    }
}

fn integer(n: u64) -> String {
    if n == 0 {
        return UNITS[0].into();
    }
    let mut parts = Vec::new();
    let (millions, rest) = (n / 1_000_000, n % 1_000_000);
    match millions {
        0 => {}
        1 => parts.push("un million".to_owned()),
        m => parts.push(format!("{} millions", integer(m))),
    }
    let (thousands, rest) = (rest / 1000, rest % 1000);
    match thousands {
        0 => {}
        1 => parts.push("mille".into()),
        t => parts.push(format!("{} mille", below_thousand(t))),
    }
    if rest > 0 {
        parts.push(below_thousand(rest));
    }
    // Hyphens are read as pauses; the words are what matter.
    parts.join(" ").replace('-', " ")
}

#[cfg(test)]
mod tests {
    use super::{number_words, phonemes};

    fn p(word: &str) -> String {
        phonemes(word).unwrap()
    }

    #[test]
    fn final_letters_are_mostly_silent() {
        assert_eq!(p("petit"), "pətˈi");
        assert_eq!(p("table"), "tˈabl");
        assert_eq!(p("parler"), "paʁlˈe");
        assert_eq!(p("chats"), "ʃˈa");
        assert_eq!(p("mer"), "mˈɛʁ");
    }

    #[test]
    fn vowels_combine_and_turn_nasal() {
        assert_eq!(p("beau"), "bˈo");
        assert_eq!(p("maison"), "mɛzˈɔ̃");
        assert_eq!(p("roi"), "ʁwˈa");
        assert_eq!(p("bonjour"), "bɔ̃ʒˈuʁ");
        assert_eq!(p("vin"), "vˈɛ̃");
        assert_eq!(p("enfant"), "ɑ̃fˈɑ̃");
        assert_eq!(p("bien"), "bjˈɛ̃");
        assert_eq!(p("fille"), "fˈij");
    }

    #[test]
    fn consonants_take_their_sounds_in_context() {
        assert_eq!(p("chose"), "ʃˈoz");
        assert_eq!(p("garçon"), "ɡaʁsˈɔ̃");
        assert_eq!(p("rouge"), "ʁˈuʒ");
        assert_eq!(p("montagne"), "mɔ̃tˈaɲ");
        assert_eq!(p("nation"), "nasjˈɔ̃");
    }

    #[test]
    fn listed_words_and_elision() {
        assert_eq!(p("les"), "le");
        assert_eq!(p("lhomme"), "lˈɔm");
        assert_eq!(p("cest"), "sˈɛ");
        assert_eq!(p("est"), "ˈɛ");
    }

    #[test]
    fn numbers_in_words() {
        assert_eq!(number_words("21"), "vingt et un");
        assert_eq!(number_words("75"), "soixante quinze");
        assert_eq!(number_words("99"), "quatre vingt dix neuf");
        assert_eq!(number_words("2026"), "deux mille vingt six");
        assert_eq!(number_words("3,5"), "trois virgule cinq");
    }
}
