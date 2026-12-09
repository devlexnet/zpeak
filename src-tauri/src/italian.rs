//! Italian pronunciation for Kokoro (ADR 0008, as for Spanish): spelling rules that turn an
//! Italian word into the phonemes Kokoro's Italian Voices were trained on, as espeak-ng writes
//! them, with "tʃ" as "ʧ", "dʒ" as "ʤ", "ts" as "ʦ". Italian spelling is regular: c, g and sc
//! soften before e and i, gn and gli are single sounds, doubled letters are long. Stress falls
//! on the second-to-last syllable unless a final accent says otherwise; words stressed earlier
//! ("telefono") are the known miss, and open or closed e and o are written only when accented.

use crate::spoken;

/// Unstressed words, said without a stress mark.
const UNSTRESSED: &[&str] = &[
    "il", "lo", "la", "i", "gli", "le", "un", "uno", "una", "di", "a", "da", "in", "con", "su", "per", "tra", "fra",
    "e", "o", "ma", "che", "non", "mi", "ti", "si", "ci", "vi", "ne", "del", "dello", "della", "dei", "degli", "delle",
    "al", "allo", "alla", "ai", "agli", "alle", "dal", "dalla", "nel", "nella", "sul", "sulla", "se", "ed", "ad",
];

const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzàèéìíòóùú";

/// Italian for [`spoken::sentences`].
pub const RULES: spoken::Rules = spoken::Rules {
    alphabet: ALPHABET,
    word: phonemes,
    number: number_words,
    percent: "per cento",
};

fn is_vowel(c: char) -> bool {
    "aeiouàèéìíòóùú".contains(c)
}

fn accented(c: char) -> bool {
    "àèéìíòóùú".contains(c)
}

fn soft(c: Option<char>) -> bool {
    matches!(c, Some('e' | 'i' | 'è' | 'é' | 'ì' | 'í'))
}

/// One sound, and whether it is a syllable's vowel (and accented).
struct Sound {
    ipa: &'static str,
    vowel: bool,
    accented: bool,
}

/// The phonemes for one Italian word, or None if it has letters Italian doesn't use.
pub fn phonemes(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    let w: Vec<char> = lower.chars().collect();
    if w.is_empty() || !w.iter().all(|c| ALPHABET.contains(*c)) {
        return None;
    }
    let sounds = sounds(&w);
    let vowels: Vec<usize> = (0..sounds.len()).filter(|&i| sounds[i].vowel).collect();
    if vowels.is_empty() {
        return None;
    }
    let stressed = if UNSTRESSED.contains(&lower.as_str()) {
        None
    } else if let Some(&i) = vowels.iter().rev().find(|&&i| sounds[i].accented) {
        Some(i)
    } else if vowels.len() >= 2 {
        Some(vowels[vowels.len() - 2])
    } else {
        Some(vowels[0])
    };
    let mut out = String::new();
    for (i, s) in sounds.iter().enumerate() {
        if Some(i) == stressed {
            out.push('ˈ');
        }
        out.push_str(s.ipa);
    }
    Some(out)
}

fn sounds(w: &[char]) -> Vec<Sound> {
    let at = |i: usize| w.get(i).copied();
    let mut out: Vec<Sound> = Vec::new();
    let c = |ipa: &'static str| Sound {
        ipa,
        vowel: false,
        accented: false,
    };
    let mut i = 0;
    while i < w.len() {
        let ch = w[i];
        let next = at(i + 1);
        let mut step = 1;
        // "ci", "gi", "sci" before a vowel: the i only softens the consonant ("ciao", "giorno").
        let silent_i = |j: usize| at(j) == Some('i') && at(j + 1).is_some_and(is_vowel);
        match ch {
            'a' | 'à' => out.push(vowel("a", ch)),
            'e' | 'é' => out.push(vowel("e", ch)),
            'è' => out.push(vowel("ɛ", ch)),
            'o' | 'ó' => out.push(vowel("o", ch)),
            'ò' => out.push(vowel("ɔ", ch)),
            'i' | 'ì' | 'í' | 'u' | 'ù' | 'ú' => {
                let glide = !accented(ch)
                    && next.is_some_and(is_vowel)
                    && (i == 0 || !is_vowel(w[i - 1]))
                    && w.iter().filter(|c| is_vowel(**c)).count() > 2;
                let (v, g) = if matches!(ch, 'i' | 'ì' | 'í') {
                    ("i", "j")
                } else {
                    ("u", "w")
                };
                out.push(if glide { c(g) } else { vowel(v, ch) });
            }
            'h' => {}
            'c' => {
                if next == Some('c') && soft(at(i + 2)) {
                    out.push(c("t"));
                } else if next == Some('h') {
                    out.push(c("k"));
                    step = 2;
                } else if soft(next) {
                    out.push(c("ʧ"));
                    if silent_i(i + 1) {
                        step = 2;
                    }
                } else {
                    out.push(c("k"));
                }
            }
            'g' => {
                if next == Some('g') && soft(at(i + 2)) {
                    out.push(c("d"));
                } else if next == Some('h') {
                    out.push(c("ɡ"));
                    step = 2;
                } else if next == Some('n') {
                    out.push(c("ɲ"));
                    step = 2;
                } else if next == Some('l') && at(i + 2) == Some('i') {
                    out.push(c("ʎ"));
                    // "figlio": the i only softens; "gli" keeps it.
                    step = if at(i + 3).is_some_and(is_vowel) { 3 } else { 2 };
                } else if soft(next) {
                    out.push(c("ʤ"));
                    if silent_i(i + 1) {
                        step = 2;
                    }
                } else {
                    out.push(c("ɡ"));
                }
            }
            's' => {
                if next == Some('c') && soft(at(i + 2)) {
                    out.push(c("ʃ"));
                    step = if silent_i(i + 2) { 3 } else { 2 };
                } else if next == Some('c') && at(i + 2) == Some('h') {
                    out.push(c("s"));
                    out.push(c("k"));
                    step = 3;
                } else {
                    let between = i > 0 && is_vowel(w[i - 1]) && next.is_some_and(is_vowel);
                    let voiced = matches!(next, Some('b' | 'd' | 'g' | 'l' | 'm' | 'n' | 'r' | 'v'));
                    out.push(c(if between || voiced { "z" } else { "s" }));
                }
            }
            'q' => {
                out.push(c("k"));
                if next == Some('u') {
                    out.push(c("w"));
                    step = 2;
                }
            }
            'z' => out.push(c(if next == Some('z') { "t" } else { "ʦ" })),
            'x' => {
                out.push(c("k"));
                out.push(c("s"));
            }
            'y' => out.push(vowel("i", ch)),
            'j' => out.push(c("j")),
            'r' => out.push(c("r")),
            'b' => out.push(c("b")),
            'd' => out.push(c("d")),
            'f' => out.push(c("f")),
            'k' => out.push(c("k")),
            'l' => out.push(c("l")),
            'm' => out.push(c("m")),
            'n' => out.push(c("n")),
            'p' => out.push(c("p")),
            't' => out.push(c("t")),
            'v' => out.push(c("v")),
            'w' => out.push(c("w")),
            _ => {}
        }
        i += step;
    }
    out
}

fn vowel(ipa: &'static str, letter: char) -> Sound {
    Sound {
        ipa,
        vowel: true,
        accented: accented(letter),
    }
}

const UNITS: [&str; 20] = [
    "zero",
    "uno",
    "due",
    "tre",
    "quattro",
    "cinque",
    "sei",
    "sette",
    "otto",
    "nove",
    "dieci",
    "undici",
    "dodici",
    "tredici",
    "quattordici",
    "quindici",
    "sedici",
    "diciassette",
    "diciotto",
    "diciannove",
];
const TENS: [&str; 10] = [
    "",
    "",
    "venti",
    "trenta",
    "quaranta",
    "cinquanta",
    "sessanta",
    "settanta",
    "ottanta",
    "novanta",
];

/// A number as written ("60.000", "3,5", "2026") in Italian words. A dot between groups of
/// three digits separates thousands; a comma, or another dot, starts the decimals.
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
        return format!("{} virgola {decimals}", number_words(whole));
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
    if n < 20 {
        return UNITS[n].into();
    }
    let (tens, unit) = (TENS[n / 10], n % 10);
    match unit {
        0 => tens.into(),
        // "ventuno", "trentotto": the tens drop their vowel before a vowel.
        1 | 8 => format!("{}{}", &tens[..tens.len() - 1], UNITS[unit]),
        3 => format!("{tens}tré"),
        _ => format!("{tens}{}", UNITS[unit]),
    }
}

fn below_thousand(n: u64) -> String {
    let (h, r) = (n / 100, n % 100);
    let head = match h {
        0 => String::new(),
        1 => "cento".into(),
        h => format!("{}cento", UNITS[h as usize]),
    };
    match (h, r) {
        (0, r) => below_hundred(r),
        (_, 0) => head,
        (_, r) => format!("{head}{}", below_hundred(r)),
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
        1 => parts.push("un milione".to_owned()),
        m => parts.push(format!("{} milioni", integer(m))),
    }
    let (thousands, rest) = (rest / 1000, rest % 1000);
    match thousands {
        0 => {}
        1 => parts.push("mille".into()),
        t => parts.push(format!("{}mila", below_thousand(t))),
    }
    if rest > 0 {
        parts.push(below_thousand(rest));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{number_words, phonemes};

    fn p(word: &str) -> String {
        phonemes(word).unwrap()
    }

    #[test]
    fn stress_falls_on_the_second_to_last_syllable_unless_accented() {
        assert_eq!(p("casa"), "kˈaza");
        assert_eq!(p("città"), "ʧittˈa");
        assert_eq!(p("perché"), "perkˈe");
        assert_eq!(p("il"), "il");
    }

    #[test]
    fn c_g_and_sc_soften_before_e_and_i() {
        assert_eq!(p("ciao"), "ʧˈao");
        assert_eq!(p("cena"), "ʧˈena");
        assert_eq!(p("chiesa"), "kjˈeza");
        assert_eq!(p("giorno"), "ʤˈorno");
        assert_eq!(p("gatto"), "ɡˈatto");
        assert_eq!(p("pesce"), "pˈeʃe");
        assert_eq!(p("scuola"), "skwˈola");
        assert_eq!(p("accento"), "atʧˈento");
    }

    #[test]
    fn gn_gli_qu_and_z_are_single_sounds() {
        assert_eq!(p("bagno"), "bˈaɲo");
        assert_eq!(p("figlio"), "fˈiʎo");
        assert_eq!(p("quando"), "kwˈando");
        assert_eq!(p("grazie"), "ɡrˈaʦje");
        assert_eq!(p("pizza"), "pˈitʦa");
    }

    #[test]
    fn numbers_in_words() {
        assert_eq!(number_words("21"), "ventuno");
        assert_eq!(number_words("23"), "ventitré");
        assert_eq!(number_words("188"), "centoottantotto");
        assert_eq!(number_words("2026"), "duemila ventisei");
        assert_eq!(number_words("1.000.000"), "un milione");
        assert_eq!(number_words("3,5"), "tre virgola cinque");
    }
}
