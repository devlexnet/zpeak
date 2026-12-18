//! British English: Kokoro's British Voices read with its British lexicon (misaki's GB
//! dictionary, bundled beside the US one). American text with a Pronunciation in phonemes is read
//! with the US one the same way, as sherpa-onnx's own lookup takes no phonemes. The one loaded model speaks the phonemes Zpeak looks up
//! here, as for Spanish and Portuguese (ADR 0008), so British costs no second model in memory.

use std::collections::HashMap;
use std::path::Path;

use crate::pronounce::marked;

pub const LEXICON: &str = "lexicon-gb-en.txt";
pub const AMERICAN: &str = "lexicon-us-en.txt";

/// Whether `voice` (Kokoro's name) is one of the British Voices.
pub fn is_british(voice: &str) -> bool {
    voice.starts_with("bf_") || voice.starts_with("bm_")
}

/// Words to their phonemes, about 180,000 of them.
pub struct Lexicon(HashMap<String, String>);

impl Lexicon {
    pub fn load(dir: &Path, file: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
        Ok(Self::parse(&text))
    }

    /// Lines of a word and its phonemes, separated by spaces: "water w ˈ ɔ ː t ə".
    fn parse(text: &str) -> Self {
        Self(
            text.lines()
                .filter_map(|line| {
                    let mut parts = line.split_whitespace();
                    let word = parts.next()?;
                    Some((word.to_lowercase(), parts.collect::<String>()))
                })
                .collect(),
        )
    }

    pub fn contains(&self, word: &str) -> bool {
        self.0.contains_key(word)
    }

    /// The phonemes of `text`, one string per sentence. `text` has been respelled
    /// (`pronounce::respell`), so every word is in the lexicon, spelled out or a number in words.
    /// `marks` are the phonemes of the Pronunciations that stand in it as `pronounce::marked`.
    pub fn sentences(&self, text: &str, marks: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, current: &mut String| {
            let w = word.trim_end_matches('\'').to_lowercase();
            if let Some(p) = self.0.get(&w).filter(|p| !p.is_empty()) {
                if !current.is_empty() && !current.ends_with(' ') {
                    current.push(' ');
                }
                current.push_str(p);
            }
            word.clear();
        };
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if let Some(i) = marked(c) {
                flush(&mut word, &mut current);
                if let Some(p) = marks.get(i).filter(|p| !p.is_empty()) {
                    if !current.is_empty() && !current.ends_with(' ') {
                        current.push(' ');
                    }
                    current.push_str(p);
                    // "Øines's": the ending joins the word's own sounds.
                    let mut rest = chars.clone();
                    if matches!(rest.next(), Some('\'' | '\u{2019}'))
                        && matches!(rest.next(), Some('s' | 'S'))
                        && !rest.next().is_some_and(char::is_alphanumeric)
                    {
                        chars.nth(1);
                        current.push_str(possessive(p));
                    }
                }
                continue;
            }
            let c = if c == '\u{2019}' { '\'' } else { c };
            if c.is_alphanumeric() || (c == '\'' && !word.is_empty()) {
                word.push(c);
                continue;
            }
            flush(&mut word, &mut current);
            match c {
                ',' | ';' | ':' | '—' | '–' if !current.is_empty() && !current.ends_with([',', ';', ':']) => {
                    current.push(if matches!(c, '—' | '–') { ',' } else { c });
                }
                '.' | '!' | '?' | '\n' => {
                    let sentence = current.trim().trim_end_matches([',', ';', ':']).to_owned();
                    if !sentence.is_empty() {
                        out.push(format!("{sentence}{}", if c == '\n' { '.' } else { c }));
                    }
                    current.clear();
                }
                _ => {}
            }
        }
        flush(&mut word, &mut current);
        let sentence = current.trim().trim_end_matches([',', ';', ':']).to_owned();
        if !sentence.is_empty() {
            out.push(sentence);
        }
        out
    }
}

/// How "'s" sounds after `phonemes`: "Jack's", "Anna's", "Liz's".
fn possessive(phonemes: &str) -> &'static str {
    match phonemes.chars().last() {
        Some('s' | 'z' | 'ʃ' | 'ʒ' | 'ʧ' | 'ʤ') => "ɪz",
        Some('p' | 't' | 'k' | 'f' | 'θ') => "s",
        _ => "z",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lexicon() -> Lexicon {
        Lexicon::parse("water w ˈ ɔ ː t ə\ntomato t ə m ˈ ɑ ː t Q\ndon't d ˈ Q n t\nplease p l ˈ i ː z\n")
    }

    #[test]
    fn looks_up_each_word_and_keeps_pauses_and_sentence_ends() {
        assert_eq!(
            lexicon().sentences("Water, please. Tomato?", &[]),
            ["wˈɔːtə, plˈiːz.", "təmˈɑːtQ?"]
        );
    }

    #[test]
    fn keeps_apostrophes_inside_words() {
        assert_eq!(lexicon().sentences("Don't", &[]), ["dˈQnt"]);
    }

    #[test]
    fn a_pronunciation_in_phonemes_is_spoken_as_written() {
        let marks = ["ˈɔynəs".to_owned(), "ʤˈæk".to_owned()];
        assert_eq!(
            lexicon().sentences("Water, \u{E000}. \u{E001}'s tomato, \u{E000}’s water.", &marks),
            ["wˈɔːtə, ˈɔynəs.", "ʤˈæks təmˈɑːtQ, ˈɔynəsɪz wˈɔːtə."]
        );
    }

    #[test]
    fn british_voices_are_the_b_voices() {
        assert!(is_british("bf_emma") && is_british("bm_george"));
        assert!(!is_british("af_heart") && !is_british("em_alex"));
    }

    #[test]
    fn the_bundled_lexicon_says_tomato_the_british_way() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models/kokoro-multi-lang-v1_0");
        let Ok(lexicon) = Lexicon::load(&dir, LEXICON) else {
            return; // models not fetched
        };
        assert_eq!(lexicon.sentences("tomato", &[]), ["təmˈɑːtQ"]);
    }
}
