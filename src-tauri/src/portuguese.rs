//! Brazilian Portuguese pronunciation for Kokoro (ADR 0008, option 2): spelling rules that
//! turn a word into the phonemes for Kokoro's Portuguese Voices, which are Brazilian. Stress
//! follows the spelling (written accents, else the word's ending), and each letter takes its
//! sound in context: nasal vowels before m and n, "ti" and "di" as ʧi and ʤi, final "e" and "o"
//! reduced, "l" at a syllable's end as w, the strong r.

use crate::spoken;

/// Portuguese for [`spoken::sentences`].
pub const RULES: spoken::Rules = spoken::Rules {
    alphabet: ALPHABET,
    word: phonemes,
    number: number_words,
    percent: "por cento",
};

const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzáàâãçéêíóôõúü";
const NASAL: char = '\u{303}';
/// The strong r ("rato", "carro") and an r at a syllable's end ("porta", "mar").
const STRONG_R: &str = "x";
const CODA_R: &str = "x";
/// Unstressed "e" and "o" at a word's end, as in "cidade" and "obrigado".
const FINAL_E: &str = "ɪ";
const FINAL_O: &str = "ʊ";

/// Words said without stress: articles, short prepositions, pronouns before a verb.
const UNSTRESSED: &[&str] = &[
    "a", "as", "o", "os", "e", "de", "da", "das", "do", "dos", "em", "na", "nas", "no", "nos", "num", "numa", "que",
    "se", "me", "te", "lhe", "lhes", "vos", "por", "com", "para", "pra", "pelo", "pela", "pelos", "pelas", "ao", "aos",
    "à", "às", "ou", "mas", "nem",
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    Vowel,
    /// The u of "qua" and "güe": said as w.
    Glide,
    /// The u of "que" and "gui"; h.
    Silent,
    Consonant,
}

fn is_vowel(c: char) -> bool {
    "aeiouyáàâãéêíóôõú".contains(c)
}

fn front(c: Option<char>) -> bool {
    matches!(c, Some('e' | 'i' | 'é' | 'ê' | 'í' | 'y'))
}

/// The phonemes for one Portuguese word, or None if it has letters Portuguese doesn't use.
pub fn phonemes(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    let w: Vec<char> = lower.chars().collect();
    if w.is_empty() || !w.iter().all(|c| ALPHABET.contains(*c)) {
        return None;
    }
    let at = |i: usize| w.get(i).copied();
    let roles: Vec<Role> = (0..w.len())
        .map(|i| match w[i] {
            'u' if i > 0 && matches!(w[i - 1], 'q' | 'g') => {
                if front(at(i + 1)) {
                    Role::Silent
                } else if at(i + 1).is_some_and(is_vowel) {
                    Role::Glide
                } else {
                    Role::Vowel
                }
            }
            'ü' => Role::Glide,
            'h' => Role::Silent,
            c if is_vowel(c) => Role::Vowel,
            _ => Role::Consonant,
        })
        .collect();
    let vowel_at = |i: usize| i < w.len() && roles[i] == Role::Vowel;

    // Syllables: each is its vowel letters, the first being the one said fully.
    let mut nuclei: Vec<Vec<usize>> = Vec::new();
    for i in 0..w.len() {
        if roles[i] != Role::Vowel {
            continue;
        }
        let joins = i > 0 && vowel_at(i - 1) && {
            let after_tilde = matches!(w[i - 1], 'ã' | 'õ') && matches!(w[i], 'e' | 'o' | 'i');
            // A falling diphthong ("pai", "meu"), unless the i or u starts its own syllable
            // before a closing l, m, n, r or z ("ru-im", "ca-ir", "a-in-da") or nh ("ra-i-nha").
            let falling = matches!(w[i], 'i' | 'u' | 'y') && nuclei.last().is_some_and(|n| n.len() == 1);
            let closes = matches!(at(i + 1), Some('l' | 'm' | 'n' | 'r' | 'z'))
                && !vowel_at(i + 2)
                && at(i + 2) != Some(w[i + 1])
                && !(at(i + 1) == Some('n') && at(i + 2) == Some('h'));
            after_tilde || (falling && !closes && !(at(i + 1) == Some('n') && at(i + 2) == Some('h')))
        };
        if joins {
            nuclei.last_mut().unwrap().push(i);
        } else {
            nuclei.push(vec![i]);
        }
    }
    if nuclei.is_empty() {
        return None;
    }
    let syllable = |i: usize| nuclei.iter().position(|n| n.contains(&i));
    let stress = (!UNSTRESSED.contains(&lower.as_str())).then(|| stressed_syllable(&w, &nuclei));
    let last = nuclei.len() - 1;
    // Only an "s" may follow a reduced final vowel: "cidade", "carros", not "sim".
    let reduced_end = nuclei[last][0] + 1 == w.len() || (nuclei[last][0] + 2 == w.len() && w[w.len() - 1] == 's');

    let mut sounds: Vec<String> = Vec::new();
    let mut stressed_sound = None;
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        let next = at(i + 1);
        let mut step = 1;
        match roles[i] {
            Role::Silent => {}
            Role::Glide => sounds.push("w".into()),
            Role::Vowel => {
                let n = syllable(i).unwrap();
                let peak = nuclei[n][0] == i;
                let stressed = stress == Some(n) && peak;
                // m or n closing the syllable makes the vowel nasal and is not said itself.
                let closing_nasal = matches!(next, Some('m' | 'n')) && !vowel_at(i + 2) && at(i + 2) != Some('h');
                // A stressed vowel before m or n is nasal too ("cama"), and any vowel before nh
                // ("banho", "conhecer").
                let nasal_before =
                    (stressed && matches!(next, Some('m' | 'n'))) || (next == Some('n') && at(i + 2) == Some('h'));
                let word_end = |k: usize| k == w.len() || (k + 1 == w.len() && w[k] == 's');
                let mut ipa: String = if !peak {
                    // The second vowel of a diphthong: "pai", "meu", "pão", "mãe".
                    if matches!(c, 'u' | 'o') { "w" } else { "j" }.into()
                } else {
                    let reduced = n == last && stress != Some(n) && reduced_end;
                    // After the stress, an e or o before another syllable's vowel closes to i or u:
                    // "área", "óleo".
                    let hiatus = stress.is_some_and(|s| n > s) && vowel_at(i + 1) && syllable(i + 1) != Some(n);
                    match c {
                        'e' if hiatus => "i",
                        'o' if hiatus => "u",
                        'a' if reduced && !closing_nasal => "ɐ",
                        'a' | 'â' if closing_nasal || nasal_before => "ɐ",
                        'a' | 'á' | 'à' => "a",
                        'â' | 'ã' => "ɐ",
                        'e' if reduced && !closing_nasal => FINAL_E,
                        'e' | 'ê' => "e",
                        'é' => "ɛ",
                        'o' if reduced && !closing_nasal => FINAL_O,
                        'o' | 'ô' | 'õ' => "o",
                        'ó' => "ɔ",
                        'u' | 'ú' => "u",
                        _ => "i",
                    }
                    .into()
                };
                if matches!(c, 'ã' | 'õ') || (!peak && i > 0 && matches!(w[i - 1], 'ã' | 'õ')) {
                    ipa.push(NASAL);
                }
                if closing_nasal || nasal_before {
                    ipa.push(NASAL);
                }
                if closing_nasal {
                    step = 2;
                    // Final "am", "em" and "ens" end in a nasal glide: "falam", "bem", "homens".
                    if word_end(i + 2) && matches!(c, 'a') {
                        ipa.push('w');
                        ipa.push(NASAL);
                    } else if word_end(i + 2) && matches!(c, 'e' | 'é' | 'ê') {
                        ipa = format!("{}j{NASAL}", ipa);
                    }
                }
                if stressed {
                    stressed_sound = Some(sounds.len());
                }
                sounds.push(ipa);
                // "muito": the nasal of the m carries through the diphthong.
                if lower.starts_with("muit") && i == 1 {
                    sounds.last_mut().unwrap().push(NASAL);
                    sounds.push(format!("j{NASAL}"));
                    step = 2;
                }
            }
            Role::Consonant => {
                let coda = !next.is_some_and(|n| is_vowel(n) || n == 'h');
                let ipa = match c {
                    'c' if next == Some('h') => {
                        step = 2;
                        "ʃ"
                    }
                    'c' if front(next) => "s",
                    'c' | 'k' | 'q' => "k",
                    'ç' => "s",
                    'g' if front(next) => "ʒ",
                    'g' => "ɡ",
                    'j' => "ʒ",
                    'l' if next == Some('h') => {
                        step = 2;
                        "ʎ"
                    }
                    'l' if coda => "w",
                    'n' if next == Some('h') => {
                        step = 2;
                        "ɲ"
                    }
                    'r' if next == Some('r') => {
                        step = 2;
                        STRONG_R
                    }
                    'r' if i == 0 || (i > 0 && matches!(w[i - 1], 'n' | 'l' | 's')) => STRONG_R,
                    'r' if coda => CODA_R,
                    'r' => "ɾ",
                    's' if next == Some('s') => {
                        step = 2;
                        "s"
                    }
                    's' if next == Some('c') && front(at(i + 2)) => {
                        step = 2;
                        "s"
                    }
                    's' if next == Some('ç') => {
                        step = 2;
                        "s"
                    }
                    's' if i > 0 && is_vowel(w[i - 1]) && next.is_some_and(is_vowel) => "z",
                    's' if matches!(next, Some('b' | 'd' | 'g' | 'l' | 'm' | 'n' | 'r' | 'v' | 'z' | 'j')) => "z",
                    's' => "s",
                    'x' if i == 0 => "ʃ",
                    'x' if i == 1 && w[0] == 'e' && next.is_some_and(is_vowel) => "z",
                    'x' if !next.is_some_and(is_vowel) => "s",
                    'x' => "ʃ",
                    'z' if coda => "s",
                    'w' => "w",
                    // m and n before a consonant were taken by the vowel; one left here starts
                    // a word ("mnemónica") or follows another consonant.
                    other => match other {
                        'b' => "b",
                        'd' => "d",
                        'f' => "f",
                        'l' => "l",
                        'm' => "m",
                        'n' => "n",
                        'p' => "p",
                        't' => "t",
                        'v' => "v",
                        'z' => "z",
                        _ => "",
                    },
                };
                if !ipa.is_empty() {
                    sounds.push(ipa.into());
                }
            }
        }
        i += step;
    }

    // "ti" and "di", and "te" and "de" said with a final i, become ʧi and ʤi.
    for k in 0..sounds.len().saturating_sub(1) {
        if sounds[k + 1].starts_with(['i', 'ɪ']) {
            match sounds[k].as_str() {
                "t" => sounds[k] = "ʧ".into(),
                "d" => sounds[k] = "ʤ".into(),
                _ => {}
            }
        }
    }
    let mut out = String::new();
    for (k, s) in sounds.iter().enumerate() {
        if stressed_sound == Some(k) {
            out.push('ˈ');
        }
        out.push_str(s);
    }
    Some(out)
}

/// Which syllable is stressed: an acute or circumflex accent wins, then a tilde; otherwise
/// the next to last when the word ends in a, e or o (with or without s), am, em or ens, and
/// the last when it doesn't ("aqui", "falar", "Brasil").
fn stressed_syllable(w: &[char], nuclei: &[Vec<usize>]) -> usize {
    let with = |marks: &str| nuclei.iter().position(|n| n.iter().any(|&i| marks.contains(w[i])));
    if let Some(n) = with("áéíóúâêô").or_else(|| with("ãõ")) {
        return n;
    }
    let last = nuclei.len() - 1;
    let base: String = w.iter().collect();
    let base = base.strip_suffix('s').unwrap_or(&base);
    let penultimate =
        base.ends_with(['a', 'e', 'o']) || base.ends_with("am") || base.ends_with("em") || base.ends_with("en");
    if penultimate && last > 0 {
        last - 1
    } else {
        last
    }
}

const UNITS: [&str; 20] = [
    "zero",
    "um",
    "dois",
    "três",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const TENS: [&str; 10] = [
    "",
    "",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];

/// A number as written ("60.000", "3,5", "2026") in Portuguese words. A dot between groups of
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
        let point = if number.contains(',') { "vírgula" } else { "ponto" };
        let decimals = if decimals.starts_with('0') || decimals.len() > 3 {
            digits(decimals)
        } else {
            number_words(decimals)
        };
        return format!("{} {point} {decimals}", number_words(whole));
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

fn below_thousand(n: u64) -> String {
    let n = n as usize;
    let tens = |r: usize| match r {
        0..20 => UNITS[r].to_owned(),
        _ if r.is_multiple_of(10) => TENS[r / 10].to_owned(),
        _ => format!("{} e {}", TENS[r / 10], UNITS[r % 10]),
    };
    match (n / 100, n % 100) {
        (1, 0) => "cem".into(),
        (0, r) => tens(r),
        (h, 0) => HUNDREDS[h].into(),
        (h, r) => format!("{} e {}", HUNDREDS[h], tens(r)),
    }
}

/// Groups of three are joined without "e", except before the last one when it is below a
/// hundred or a whole number of hundreds: "dois mil e vinte e seis", "mil duzentos e trinta".
fn integer(n: u64) -> String {
    if n == 0 {
        return UNITS[0].into();
    }
    let scales: [(u64, &str, &str); 3] = [
        (1_000_000_000, "bilhão", "bilhões"),
        (1_000_000, "milhão", "milhões"),
        (1000, "mil", "mil"),
    ];
    let mut parts: Vec<(String, u64)> = Vec::new();
    let mut rest = n;
    for (scale, one, many) in scales {
        let count = rest / scale;
        rest %= scale;
        match count {
            0 => {}
            1 if scale == 1000 => parts.push(("mil".into(), 1)),
            1 => parts.push((format!("um {one}"), 1)),
            c => parts.push((format!("{} {many}", below_thousand(c)), c)),
        }
    }
    if rest > 0 {
        parts.push((below_thousand(rest), rest));
    }
    let mut out = String::new();
    let count = parts.len();
    for (k, (words, group)) in parts.into_iter().enumerate() {
        if k > 0 {
            out.push_str(if k == count - 1 && (group < 100 || group.is_multiple_of(100)) {
                " e "
            } else {
                " "
            });
        }
        out.push_str(&words);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::phonemes;

    /// The phonemes, with nasal vowels written as one letter so the tests read easily.
    fn p(word: &str) -> String {
        compose(&phonemes(word).unwrap())
    }

    fn compose(s: &str) -> String {
        [("a", 'ã'), ("ɐ", 'ɐ'), ("e", 'ẽ'), ("i", 'ĩ'), ("o", 'õ'), ("u", 'ũ')]
            .iter()
            .fold(s.to_owned(), |s, (base, one)| match *one {
                'ɐ' => s,
                one => s.replace(&format!("{base}\u{303}"), &one.to_string()),
            })
    }

    #[test]
    fn stress_follows_the_spelling() {
        assert_eq!(p("casa"), "kˈazɐ");
        assert_eq!(p("falar"), "falˈax");
        assert_eq!(p("aqui"), "akˈi");
        assert_eq!(p("café"), "kafˈɛ");
        assert_eq!(p("você"), "vosˈe");
        assert_eq!(p("música"), "mˈuzikɐ");
        assert_eq!(p("Brasil"), "bɾazˈiw");
        assert_eq!(p("coração"), "koɾasˈɐ̃w̃");
        assert_eq!(p("falam"), "fˈalɐ̃w̃");
    }

    #[test]
    fn letters_take_their_sounds_in_context() {
        assert_eq!(p("cidade"), "sidˈaʤɪ");
        assert_eq!(p("obrigado"), "obɾiɡˈadʊ");
        assert_eq!(p("noite"), "nˈojʧɪ");
        assert_eq!(p("carro"), "kˈaxʊ");
        assert_eq!(p("rio"), "xˈiʊ");
        assert_eq!(p("filho"), "fˈiʎʊ");
        assert_eq!(p("ninho"), "nˈĩɲʊ");
        assert_eq!(p("chave"), "ʃˈavɪ");
        assert_eq!(p("gente"), "ʒˈẽʧɪ");
        assert_eq!(p("guerra"), "ɡˈexɐ");
        assert_eq!(p("quando"), "kwˈɐ̃dʊ");
        assert_eq!(p("bem"), "bˈẽj̃");
        assert_eq!(p("não"), "nˈɐ̃w̃");
        assert_eq!(p("mãe"), "mˈɐ̃j̃");
        assert_eq!(p("muito"), "mˈũj̃tʊ");
        assert_eq!(p("ainda"), "aˈĩdɐ");
        assert_eq!(p("exame"), "ezˈɐ̃mɪ");
        assert_eq!(p("de"), "ʤɪ");
    }

    #[test]
    fn numbers_are_portuguese_words() {
        use super::number_words as n;
        assert_eq!(n("1"), "um");
        assert_eq!(n("16"), "dezesseis");
        assert_eq!(n("21"), "vinte e um");
        assert_eq!(n("100"), "cem");
        assert_eq!(n("101"), "cento e um");
        assert_eq!(n("555"), "quinhentos e cinquenta e cinco");
        assert_eq!(n("1000"), "mil");
        assert_eq!(n("1200"), "mil e duzentos");
        assert_eq!(n("1230"), "mil duzentos e trinta");
        assert_eq!(n("2026"), "dois mil e vinte e seis");
        assert_eq!(n("60.000"), "sessenta mil");
        assert_eq!(n("2.500.000"), "dois milhões e quinhentos mil");
        assert_eq!(n("1000000"), "um milhão");
        assert_eq!(n("3,5"), "três vírgula cinco");
    }

    #[test]
    fn sentences_keep_pauses() {
        let sentences = |text| -> Vec<String> {
            crate::spoken::sentences(text, &super::RULES)
                .iter()
                .map(|s| compose(s))
                .collect()
        };
        assert_eq!(sentences("Olá, tudo bem?"), vec!["olˈa, tˈudʊ bˈẽj̃?"]);
        assert_eq!(sentences("Um 5 % a mais."), vec!["ˈũ sˈĩkʊ pox sˈẽtʊ ɐ mˈajs."]);
    }
}
