//! Rewrites text so every word is one Kokoro's lexicon knows.
//!
//! sherpa-onnx 2 dropped espeak-ng (GPL) and silently skips words missing from
//! the lexicon, so numbers, names and acronyms would vanish from Read Aloud.
//! We spell numbers out, split unknown words into known pieces and spell what
//! is left letter by letter.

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

    #[test]
    fn handles_possessives_and_hyphens() {
        assert_eq!(respell("Zpeak's peak-release", known), "z peak's peak release");
        assert_eq!(respell("it's", known), "it's");
    }
}
