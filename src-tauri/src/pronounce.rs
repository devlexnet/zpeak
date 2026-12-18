//! Rewrites text so every word is one Kokoro's lexicon knows.
//!
//! sherpa-onnx 2 dropped espeak-ng (GPL) and silently skips words missing from
//! the lexicon, so numbers, names and acronyms would vanish from Read Aloud.
//! We spell numbers out, split unknown words into known pieces and spell what
//! is left letter by letter.
//!
//! The user's Pronunciations run first, on the text as written.

use crate::settings::Pronunciation;

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// Longest word piece considered when splitting an unknown word.
const MAX_PIECE: usize = 12;

/// An entry spelled in phonemes, "/ˈøːɪnəs/", is put in the text as one character from Unicode's
/// private use area, this one plus the entry's index, and spoken by `british::Lexicon::sentences`.
const MARK: u32 = 0xE000;

/// The index of the Pronunciation that `c` stands for.
pub fn marked(c: char) -> Option<usize> {
    ('\u{E000}'..='\u{F8FF}')
        .contains(&c)
        .then(|| (c as u32 - MARK) as usize)
}

/// What is between the slashes when `say` is phonemes rather than ordinary letters.
pub fn in_phonemes(say: &str) -> Option<&str> {
    let inner = say.trim().strip_prefix('/')?.strip_suffix('/')?.trim();
    (!inner.is_empty()).then_some(inner)
}

/// The phonemes Kokoro knows that a Pronunciation may use.
const SOUNDS: &str = "AIOQWYTabcdefhijklmnopqstuvwxyzæçðøŋœɐɑɒɔɕɖəɚɛɜɟɡɣɤɥɨɪɯɰɲɳɴɸɹɻɽɾʁʂʃʈʊʋʌʎʒʔʝʣʤʥʦʧʨβθχᵊᵻˈˌː ";

/// Kokoro's phonemes for `ipa` as dictionaries write it, or the first sign Kokoro doesn't know.
/// Kokoro writes a diphthong as one capital, and its British "go" differs from the American.
pub fn phonemes(ipa: &str, british: bool) -> Result<String, char> {
    let go = if british { "Q" } else { "O" };
    let mut s: String = ipa
        .chars()
        // Tie bars and syllable dots say nothing Kokoro needs.
        .filter(|c| !matches!(c, '\u{361}' | '\u{35C}' | '.' | '/'))
        .collect();
    for (from, to) in [
        ("tʃ", "ʧ"),
        ("dʒ", "ʤ"),
        ("eɪ", "A"),
        ("aɪ", "I"),
        ("ɔɪ", "Y"),
        ("aʊ", "W"),
        ("oʊ", go),
        ("əʊ", go),
        ("ɝ", "ɜɹ"),
        ("g", "ɡ"),
        ("r", "ɹ"),
        ("ɫ", "l"),
        ("'", "ˈ"),
        ("’", "ˈ"),
        (",", "ˌ"),
        (":", "ː"),
    ] {
        s = s.replace(from, to);
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match s.chars().find(|&c| !SOUNDS.contains(c)) {
        Some(c) => Err(c),
        None => Ok(s),
    }
}

/// What the user is told about a sign `phonemes` refused.
pub fn unknown(c: char) -> String {
    format!("Read Aloud has no sound for \"{c}\" between the slashes.")
}

/// Replaces every Pronunciation's word or phrase with its sounds-like spelling, or with its mark
/// when it is in phonemes.
/// Whole words only; when entries overlap at one place the longest wins. Returns
/// the new text and, per entry, how often it was used.
pub fn apply(text: &str, entries: &[Pronunciation]) -> (String, Vec<usize>) {
    let mut used = vec![0; entries.len()];
    if entries.is_empty() {
        return (text.to_owned(), used);
    }
    // Icon fonts use the private use area too; Kokoro has no sound for it.
    let plain: String = text.chars().filter(|&c| marked(c).is_none()).collect();
    let text = plain.as_str();
    let words = words(text);
    let patterns: Vec<Vec<String>> = entries
        .iter()
        .map(|e| words_of(&e.word).into_iter().map(|w| fold(w, e.match_case)).collect())
        .collect();
    // Longest first, by words and then by letters.
    let mut order: Vec<usize> = (0..entries.len()).filter(|&i| !patterns[i].is_empty()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse((patterns[i].len(), entries[i].word.len())));

    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut w = 0;
    while w < words.len() {
        let hit = order.iter().copied().find(|&i| {
            let pattern = &patterns[i];
            let Some(span) = words.get(w..w + pattern.len()) else {
                return false;
            };
            span.iter()
                .zip(pattern)
                .all(|(&(a, b), p)| fold(&text[a..b], entries[i].match_case) == *p)
                // A phrase's words may be split by spaces only.
                && span.windows(2).all(|pair| text[pair[0].1..pair[1].0].chars().all(char::is_whitespace))
        });
        match hit {
            Some(i) => {
                let (start, end) = (words[w].0, words[w + patterns[i].len() - 1].1);
                out.push_str(&text[copied..start]);
                match in_phonemes(&entries[i].say).and(char::from_u32(MARK + i as u32)) {
                    Some(mark) => out.push(mark),
                    None => out.push_str(&entries[i].say),
                }
                copied = end;
                used[i] += 1;
                w += patterns[i].len();
            }
            None => w += 1,
        }
    }
    out.push_str(&text[copied..]);
    (out, used)
}

/// Whether `word` can be matched: letters, digits, spaces and apostrophes only.
/// "C#" would otherwise match every "C".
pub fn matchable(word: &str) -> bool {
    let plain = words_of(word).join(" ");
    !plain.is_empty() && plain == word.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold(word: &str, match_case: bool) -> String {
    if match_case {
        word.to_owned()
    } else {
        word.to_lowercase()
    }
}

fn words_of(phrase: &str) -> Vec<&str> {
    words(phrase).into_iter().map(|(a, b)| &phrase[a..b]).collect()
}

/// Byte spans of the words in `text`: runs of letters and digits, with an
/// apostrophe inside a word ("don't", "O'Brien") kept as part of it, except a
/// trailing possessive "'s", so "Zpeak's" matches "Zpeak".
fn words(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_alphanumeric() {
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(i, c)) = chars.peek() {
            if c.is_alphanumeric() {
                end = i + c.len_utf8();
                chars.next();
            } else if (c == '\'' || c == '\u{2019}') && !possessive(&text[i + c.len_utf8()..]) {
                let rest = &text[i + c.len_utf8()..];
                if !rest.starts_with(char::is_alphanumeric) {
                    break;
                }
                chars.next();
            } else {
                break;
            }
        }
        spans.push((start, end));
    }
    spans
}

/// Whether `rest`, the text after an apostrophe, is just the possessive "s".
fn possessive(rest: &str) -> bool {
    let mut chars = rest.chars();
    matches!(chars.next(), Some('s' | 'S')) && !chars.next().is_some_and(char::is_alphanumeric)
}

pub fn respell(text: &str, known: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut word = String::new();
    for c in text.chars() {
        let c = if c == '\u{2019}' { '\'' } else { c };
        if c.is_alphanumeric() || (c == '\'' && !word.is_empty()) {
            word.push(c);
        } else {
            flush(&mut word, &mut out, &known);
            // Hyphens and slashes join words; Kokoro reads them better as spaces.
            out.push(if c == '-' || c == '/' || c == '_' { ' ' } else { c });
        }
    }
    flush(&mut word, &mut out, &known);
    out
}

fn flush(word: &mut String, out: &mut String, known: &impl Fn(&str) -> bool) {
    if word.is_empty() {
        return;
    }
    let w = word.trim_end_matches('\'');
    out.push_str(&respell_word(w, known));
    out.push_str(&word[w.len()..]);
    word.clear();
}

fn respell_word(word: &str, known: &impl Fn(&str) -> bool) -> String {
    let lower = word.to_lowercase();
    if known(&lower) {
        return word.to_owned();
    }
    if word.chars().all(|c| c.is_ascii_digit()) {
        return number(word);
    }
    // Mixed letters and digits ("mp3", "4k"): read each run on its own.
    if word.chars().any(|c| c.is_ascii_digit()) {
        return runs(word)
            .iter()
            .map(|r| respell_word(r, known))
            .collect::<Vec<_>>()
            .join(" ");
    }
    // Possessive or contraction of an unknown word: "Zpeak's".
    if let Some(stem) = lower.strip_suffix("'s") {
        return format!("{}'s", respell_word(&word[..stem.len()], known));
    }
    // Short all-caps words are acronyms: "API" → "A P I".
    if word.len() <= 5 && word.len() > 1 && word.chars().all(|c| c.is_uppercase()) {
        return spell(word);
    }
    // camelCase and PascalCase: "GitHub" → "Git Hub", "iPhone" → "i Phone".
    let humps = humps(word);
    if humps.len() > 1 {
        return humps
            .iter()
            .map(|h| respell_word(h, known))
            .collect::<Vec<_>>()
            .join(" ");
    }
    split(&lower, known)
        .map(|pieces| pieces.join(" "))
        .unwrap_or_else(|| spell(word))
}

/// Splits `word` into the fewest known pieces, preferring pieces longer than one letter.
fn split(word: &str, known: &impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    // best[i] = (cost, start of last piece) for the prefix of length i.
    let mut best: Vec<Option<(u32, usize)>> = vec![None; n + 1];
    best[0] = Some((0, 0));
    for end in 1..=n {
        for start in end.saturating_sub(MAX_PIECE)..end {
            let Some((cost, _)) = best[start] else { continue };
            let piece: String = chars[start..end].iter().collect();
            if !known(&piece) {
                continue;
            }
            let cost = cost + if piece.len() == 1 { 3 } else { 1 };
            if best[end].is_none_or(|(c, _)| cost < c) {
                best[end] = Some((cost, start));
            }
        }
    }
    best[n]?;
    let mut pieces = Vec::new();
    let mut end = n;
    while end > 0 {
        let (_, start) = best[end].unwrap();
        pieces.push(chars[start..end].iter().collect());
        end = start;
    }
    pieces.reverse();
    Some(pieces)
}

fn spell(word: &str) -> String {
    word.chars()
        .map(|c| c.to_uppercase().to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn runs(word: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut chars = word.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if let Some(&(i, next)) = chars.peek() {
            if c.is_ascii_digit() != next.is_ascii_digit() {
                runs.push(&word[start..i]);
                start = i;
            }
        }
    }
    runs.push(&word[start..]);
    runs
}

fn humps(word: &str) -> Vec<&str> {
    let mut humps = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = word.char_indices().collect();
    for w in chars.windows(2) {
        let ((_, a), (i, b)) = (w[0], w[1]);
        if a.is_lowercase() && b.is_uppercase() {
            humps.push(&word[start..i]);
            start = i;
        }
    }
    humps.push(&word[start..]);
    humps
}

fn number(digits: &str) -> String {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return "zero".into();
    }
    // Long digit strings (phone numbers, IDs) read best digit by digit.
    if digits.len() > 9 {
        return digits
            .chars()
            .map(|c| ONES[c.to_digit(10).unwrap() as usize])
            .collect::<Vec<_>>()
            .join(" ");
    }
    let n: u64 = digits.parse().unwrap();
    // Years read in pairs: 1984 → nineteen eighty-four, 2026 → twenty twenty-six.
    if digits.len() == 4 && (1100..=2099).contains(&n) && !(2000..=2009).contains(&n) && !n.is_multiple_of(100) {
        return format!("{} {}", cardinal(n / 100), cardinal(n % 100));
    }
    cardinal(n)
}

fn cardinal(n: u64) -> String {
    match n {
        0..=19 => ONES[n as usize].into(),
        20..=99 => {
            let tens = TENS[(n / 10) as usize];
            if n.is_multiple_of(10) {
                tens.into()
            } else {
                format!("{tens}-{}", ONES[(n % 10) as usize])
            }
        }
        100..=999 => scaled(n, 100, "hundred"),
        1_000..=999_999 => scaled(n, 1_000, "thousand"),
        _ => scaled(n, 1_000_000, "million"),
    }
}

fn scaled(n: u64, unit: u64, name: &str) -> String {
    let head = format!("{} {name}", cardinal(n / unit));
    if n.is_multiple_of(unit) {
        head
    } else {
        format!("{head} {}", cardinal(n % unit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(w: &str) -> bool {
        [
            "the", "peak", "z", "git", "hub", "i", "phone", "release", "is", "on", "or", "in", "a", "p", "mp", "k",
            "reads", "it's",
        ]
        .contains(&w)
    }

    #[test]
    fn keeps_known_words_and_punctuation() {
        assert_eq!(respell("The release, is on.", known), "The release, is on.");
    }

    #[test]
    fn splits_unknown_words_into_known_pieces() {
        assert_eq!(respell("Zpeak reads", known), "z peak reads");
    }

    #[test]
    fn splits_camel_case() {
        assert_eq!(respell("GitHub iPhone", known), "Git Hub i Phone");
    }

    #[test]
    fn spells_acronyms_and_leftovers() {
        assert_eq!(respell("the API", known), "the A P I");
        assert_eq!(respell("xq", known), "X Q");
    }

    #[test]
    fn spells_numbers() {
        assert_eq!(respell("on 3 or 42", known), "on three or forty-two");
        assert_eq!(respell("is 1500", known), "is one thousand five hundred");
        assert_eq!(respell("in 2026", known), "in twenty twenty-six");
        assert_eq!(respell("in 2005", known), "in two thousand five");
        assert_eq!(respell("mp3", known), "mp three");
    }

    fn entry(word: &str, say: &str, match_case: bool) -> Pronunciation {
        Pronunciation {
            word: word.into(),
            say: say.into(),
            match_case,
        }
    }

    #[test]
    fn phonemes_stand_in_the_text_as_a_mark() {
        let entries = [entry("Zpeak", "speak", false), entry("Øines", "/ˈɔɪnəs/", false)];
        let (text, used) = apply("Zpeak, by Øines\u{E0A0}.", &entries);
        assert_eq!(text, "speak, by \u{E001}.");
        assert_eq!(used, [1, 1]);
        assert_eq!(respell("by \u{E001}'s", |w| w == "by" || w == "s"), "by \u{E001}'s");
        assert_eq!(marked('\u{E001}'), Some(1));
    }

    #[test]
    fn phonemes_are_read_as_dictionaries_write_them() {
        assert_eq!(phonemes("ˈɔɪ.nəs", false), Ok("ˈYnəs".into()));
        assert_eq!(phonemes("d͡ʒoʊ", false), Ok("ʤO".into()));
        assert_eq!(phonemes("dʒəʊ", true), Ok("ʤQ".into()));
        assert_eq!(phonemes("rɛd", false), Ok("ɹɛd".into()));
        assert_eq!(phonemes("hʉs", false), Err('ʉ'));
        assert_eq!(in_phonemes(" /ˈspik/ "), Some("ˈspik"));
        assert_eq!(in_phonemes("speak"), None);
        assert_eq!(in_phonemes("//"), None);
    }

    #[test]
    fn every_phoneme_offered_is_one_kokoro_has() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models/kokoro-multi-lang-v1_0");
        let Ok(tokens) = std::fs::read_to_string(dir.join("tokens.txt")) else {
            return; // models not fetched
        };
        let known: Vec<&str> = tokens
            .lines()
            .filter_map(|l| l.rsplit_once(' '))
            .map(|(t, _)| t)
            .collect();
        let missing: String = SOUNDS
            .chars()
            .filter(|c| !known.contains(&c.to_string().as_str()))
            .collect();
        assert_eq!(missing, "");
    }

    #[test]
    fn pronunciations_replace_whole_words_in_any_case() {
        let entries = [entry("Zpeak", "speak", false)];
        let (text, used) = apply("ZPEAK and zpeak, not Zpeaks or MyZpeak.", &entries);
        assert_eq!(text, "speak and speak, not Zpeaks or MyZpeak.");
        assert_eq!(used, [2]);
    }

    #[test]
    fn pronunciations_can_match_case() {
        let entries = [entry("US", "you ess", true)];
        assert_eq!(apply("Tell us about the US.", &entries).0, "Tell us about the you ess.");
    }

    #[test]
    fn longest_pronunciation_wins() {
        let entries = [
            entry("SQL", "sequel", false),
            entry("SQL Server", "sequel server", false),
        ];
        let (text, used) = apply("SQL Server beats SQL.", &entries);
        assert_eq!(text, "sequel server beats sequel.");
        assert_eq!(used, [1, 1]);
    }

    #[test]
    fn phrases_only_match_across_spaces() {
        let entries = [entry("SQL Server", "sequel server", false)];
        assert_eq!(apply("SQL, Server", &entries).0, "SQL, Server");
        assert_eq!(apply("SQL\n  Server", &entries).0, "sequel server");
    }

    #[test]
    fn pronunciations_handle_unicode_and_possessives() {
        let entries = [entry("Øines", "Oy ness", false), entry("Brien", "Bryan", false)];
        let (text, _) = apply("øines's notes, Øines' notes, O'Brien and Brien’s.", &entries);
        assert_eq!(text, "Oy ness's notes, Oy ness' notes, O'Brien and Bryan’s.");
    }

    #[test]
    fn refuses_words_with_symbols() {
        assert!(matchable("Zpeak"));
        assert!(matchable("SQL  Server"));
        assert!(matchable("O'Brien"));
        assert!(!matchable("C#"));
        assert!(!matchable("Wi-Fi"));
        assert!(!matchable("  "));
    }

    #[test]
    fn pronunciations_leave_contractions_alone() {
        let entries = [entry("don", "dawn", false)];
        assert_eq!(apply("Don't wake Don.", &entries).0, "Don't wake dawn.");
    }

    #[test]
    fn handles_possessives_and_hyphens() {
        assert_eq!(respell("Zpeak's peak-release", known), "z peak's peak release");
        assert_eq!(respell("it's", known), "it's");
    }
}
