//! Read Aloud synthesis with the bundled Kokoro Voice (ADR 0002).

use std::collections::HashSet;
use std::path::Path;

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};

use crate::british;
use crate::pronounce;
use crate::spoken::{self, Rules};

// fp32, not int8: int8 is 5x slower on Apple Silicon and misses the 300 ms budget.
pub const KOKORO_DIR: &str = "kokoro-multi-lang-v1_0";
const LEXICON: &str = "lexicon-us-en.txt";
const THREADS: i32 = 8;
/// A long first sentence is cut here so the first audio comes sooner.
const FIRST_CHUNK_WORDS: usize = 10;
/// Kokoro reads at most 510 tokens at once; a longer sentence spoken by rules is cut at a pause.
const MAX_PHONEMES: usize = 400;

pub struct Voice {
    tts: OfflineTts,
    lexicon: HashSet<String>,
    /// Kokoro's folder, for the British lexicon.
    dir: std::path::PathBuf,
    /// Read at the first British sentence, and dropped with the Voice when idle.
    british: std::sync::OnceLock<Result<british::Lexicon, String>>,
    /// The US lexicon with its phonemes, read at the first Pronunciation in phonemes.
    american: std::sync::OnceLock<Result<british::Lexicon, String>>,
    /// The phonemes Kokoro knows; others are dropped before it sees them.
    tokens: HashSet<char>,
}

impl Voice {
    /// Loads Kokoro from `models/<KOKORO_DIR>`.
    pub fn load(models: &Path) -> Result<Self, String> {
        let dir = models.join(KOKORO_DIR);
        let file = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                kokoro: OfflineTtsKokoroModelConfig {
                    model: file("model.onnx"),
                    voices: file("voices.bin"),
                    tokens: file("tokens.txt"),
                    lexicon: file(LEXICON),
                    ..Default::default()
                },
                num_threads: THREADS,
                ..Default::default()
            },
            // One sentence per callback, so audio starts after the first sentence.
            max_num_sentences: 1,
            ..Default::default()
        };
        let tts = OfflineTts::create(&config).ok_or_else(|| format!("could not load Kokoro from {}", dir.display()))?;
        let lexicon = std::fs::read_to_string(dir.join(LEXICON))
            .map_err(|e| e.to_string())?
            .lines()
            .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
            .collect();
        let tokens = std::fs::read_to_string(dir.join("tokens.txt"))
            .map_err(|e| e.to_string())?
            .lines()
            .filter_map(|l| l.rsplit_once(' ').map(|(token, _)| token))
            .filter_map(|token| {
                let mut chars = token.chars();
                chars.next().filter(|_| chars.next().is_none())
            })
            .collect();
        Ok(Self {
            tts,
            lexicon,
            dir,
            british: std::sync::OnceLock::new(),
            american: std::sync::OnceLock::new(),
            tokens,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.tts.sample_rate() as u32
    }

    /// Synthesises `text`, handing each piece's samples to `on_audio` as soon as
    /// it is ready. `on_audio` returns false to stop early.
    pub fn speak<F>(&self, text: &str, speaker: i32, speed: f32, on_audio: F)
    where
        F: FnMut(&[f32]) -> bool + Clone + 'static,
    {
        let config = GenerationConfig {
            sid: speaker,
            speed,
            ..Default::default()
        };
        for chunk in chunks(text) {
            let spoken = pronounce::respell(&chunk, |w| self.lexicon.contains(w));
            let mut on_audio = on_audio.clone();
            let go_on = std::rc::Rc::new(std::cell::Cell::new(true));
            let flag = go_on.clone();
            self.tts.generate_with_config(
                &spoken,
                &config,
                Some(move |samples: &[f32], _progress: f32| {
                    flag.set(on_audio(samples));
                    flag.get()
                }),
            );
            if !go_on.get() {
                break;
            }
        }
    }
}

impl Voice {
    /// Speaks `text` in a language Kokoro has no lexicon for (ADR 0008) with one of its
    /// `speaker`s: Zpeak's `rules` turn each sentence into phonemes and Kokoro speaks those.
    pub fn speak_by_rules<F>(&self, text: &str, rules: &Rules, speaker: i32, speed: f32, mut on_audio: F)
    where
        F: FnMut(&[f32]) -> bool + 'static,
    {
        for chunk in chunks(text) {
            for sentence in spoken::sentences(&chunk, rules) {
                if !self.speak_phonemes(&sentence, speaker, speed, &mut on_audio) {
                    return;
                }
            }
        }
    }

    /// Speaks English `text` with the phonemes of `lexicon`, through the one loaded model: for a
    /// British Voice, and for text with a Pronunciation in phonemes (`marks`, see
    /// `pronounce::marked`).
    pub fn speak_by_lexicon<F>(
        &self,
        lexicon: &british::Lexicon,
        text: &str,
        marks: &[String],
        speaker: i32,
        speed: f32,
        mut on_audio: F,
    ) where
        F: FnMut(&[f32]) -> bool + 'static,
    {
        for chunk in chunks(text) {
            let spoken = pronounce::respell(&chunk, |w| lexicon.contains(w));
            for sentence in lexicon.sentences(&spoken, marks) {
                if !self.speak_phonemes(&sentence, speaker, speed, &mut on_audio) {
                    return;
                }
            }
        }
    }

    /// The British lexicon, read the first time a British Voice speaks.
    pub fn british(&self) -> Result<&british::Lexicon, String> {
        self.british
            .get_or_init(|| british::Lexicon::load(&self.dir, british::LEXICON))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The US lexicon's phonemes, for American text with a Pronunciation in phonemes.
    pub fn american(&self) -> Result<&british::Lexicon, String> {
        self.american
            .get_or_init(|| british::Lexicon::load(&self.dir, british::AMERICAN))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Speaks `phonemes` as they are, for hearing a Pronunciation before it is saved.
    pub fn speak_sounds<F>(&self, phonemes: &str, speaker: i32, speed: f32, mut on_audio: F)
    where
        F: FnMut(&[f32]) -> bool + 'static,
    {
        self.speak_phonemes(phonemes, speaker, speed, &mut on_audio);
    }

    /// Speaks one sentence of phonemes, cut to Kokoro's limit. False once `on_audio` asks to stop.
    fn speak_phonemes<F>(&self, sentence: &str, speaker: i32, speed: f32, on_audio: &mut F) -> bool
    where
        F: FnMut(&[f32]) -> bool,
    {
        let known: Vec<char> = sentence.chars().filter(|c| self.tokens.contains(c)).collect();
        for piece in pieces(&known) {
            let config = GenerationConfig {
                sid: speaker,
                speed,
                phoneme_codepoints: Some(vec![piece.iter().map(|&c| c as i32).collect()]),
                ..Default::default()
            };
            let Some(audio) = self
                .tts
                .generate_with_config("", &config, None::<fn(&[f32], f32) -> bool>)
            else {
                log::error!("Read Aloud: Kokoro could not speak a sentence");
                continue;
            };
            if !on_audio(audio.samples()) {
                return false;
            }
        }
        true
    }
}

/// Cuts a long sentence's phonemes at pauses, else at spaces, to fit Kokoro's limit.
fn pieces(phonemes: &[char]) -> Vec<&[char]> {
    let mut out = Vec::new();
    let mut rest = phonemes;
    while rest.len() > MAX_PHONEMES {
        let window = &rest[..MAX_PHONEMES];
        let cut = window
            .iter()
            .rposition(|&c| matches!(c, ',' | ';' | ':'))
            .or_else(|| window.iter().rposition(|&c| c == ' '))
            .map_or(MAX_PHONEMES, |i| i + 1);
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// Splits off a short first chunk; Kokoro splits the rest by sentence itself.
fn chunks(text: &str) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let first_end = text.find(['.', '!', '?', '\n']).map_or(text.len(), |i| i + 1);
    let first: Vec<&str> = text[..first_end].split(' ').collect();
    if first.len() <= FIRST_CHUNK_WORDS {
        return vec![text];
    }
    // Prefer a clause break; otherwise cut at the word limit.
    let cut = first
        .iter()
        .enumerate()
        .skip(2)
        .take(FIRST_CHUNK_WORDS - 2)
        .find(|(_, w)| w.ends_with([',', ';', ':']))
        .map_or(FIRST_CHUNK_WORDS, |(i, _)| i + 1);
    let head = first[..cut].join(" ");
    let rest = text[head.len()..].trim().to_owned();
    vec![head, rest]
}

#[cfg(test)]
mod tests {
    use super::chunks;

    #[test]
    fn short_first_sentence_stays_whole() {
        assert_eq!(chunks("Hello there. Second one."), vec!["Hello there. Second one."]);
    }

    #[test]
    fn long_first_sentence_breaks_at_a_clause() {
        let c = chunks("When the build finishes, we ship the release to every user on the list today. Then rest.");
        assert_eq!(
            c,
            vec![
                "When the build finishes,",
                "we ship the release to every user on the list today. Then rest."
            ]
        );
    }

    #[test]
    fn long_first_sentence_without_clause_breaks_at_word_limit() {
        let c = chunks("one two three four five six seven eight nine ten eleven twelve.");
        assert_eq!(
            c,
            vec!["one two three four five six seven eight nine ten", "eleven twelve."]
        );
    }
}
