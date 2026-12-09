//! Text to Kokoro phonemes for the languages Zpeak speaks by its own spelling rules (ADR 0008):
//! Kokoro has lexicons only for English and Chinese, and its other route, espeak-ng, is GPL.
//! Each language gives its word rules and number words; this splits the text into sentences,
//! keeps the punctuation Kokoro pauses on and drops the marks it has no use for.

/// One language's rules.
pub struct Rules {
    /// The letters `word` reads; a word with others is read without their accents.
    pub alphabet: &'static str,
    /// A word's phonemes, or None if it has letters outside `alphabet`.
    pub word: fn(&str) -> Option<String>,
    /// A number as written ("60.000", "3,5") in the language's words.
    pub number: fn(&str) -> String,
    /// What "%" is read as.
    pub percent: &'static str,
}

/// Kokoro's phonemes for `text`, one string per sentence: each word through the rules,
/// numbers as words, and the punctuation Kokoro pauses on. Marks Kokoro has no use for
/// ("¿", "¡", quotes, brackets) are dropped.
pub fn sentences(text: &str, rules: &Rules) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    let say = |current: &mut String, words: &str| {
        for p in words.split(' ').filter_map(|w| word_phonemes(w, rules)) {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&p);
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphabetic() {
            // An elision joins its word: "l'homme", "d'arancia" are said as one word.
            let mut word = String::new();
            while i < chars.len()
                && (chars[i].is_alphabetic()
                    || (matches!(chars[i], '\'' | '’')
                        && !word.is_empty()
                        && chars.get(i + 1).is_some_and(|c| c.is_alphabetic())))
            {
                if chars[i].is_alphabetic() {
                    word.push(chars[i]);
                }
                i += 1;
            }
            say(&mut current, &word);
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (matches!(chars[i], '.' | ',') && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            say(
                &mut current,
                &(rules.number)(&chars[start..i].iter().collect::<String>()),
            );
            continue;
        }
        match c {
            ',' | ';' | ':' | '—' | '–' if !current.is_empty() && !current.ends_with(',') => {
                current.push(if matches!(c, '—' | '–') { ',' } else { c })
            }
            '.' | '!' | '?' | '…' | '\n' if !current.is_empty() => {
                current.push(if c == '\n' { '.' } else { c });
                out.push(std::mem::take(&mut current));
            }
            '%' => say(&mut current, rules.percent),
            _ => {}
        }
        i += 1;
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// A word's phonemes, reading letters the language doesn't use without their accents.
fn word_phonemes(word: &str, rules: &Rules) -> Option<String> {
    (rules.word)(word).or_else(|| {
        let plain: String = word
            .to_lowercase()
            .chars()
            .filter_map(|c| {
                if rules.alphabet.contains(c) {
                    return Some(c);
                }
                let base = match c {
                    'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
                    'è' | 'é' | 'ê' | 'ë' => 'e',
                    'ì' | 'í' | 'î' | 'ï' => 'i',
                    'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
                    'ù' | 'ú' | 'û' | 'ü' => 'u',
                    'ñ' => 'n',
                    'ç' | 'ß' => 's',
                    _ => return None,
                };
                Some(base).filter(|b| rules.alphabet.contains(*b))
            })
            .collect();
        (rules.word)(&plain)
    })
}
