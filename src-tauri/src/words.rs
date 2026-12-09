//! English words, from the US lexicon bundled with Kokoro for Read Aloud, so Cleanup never takes a
//! real word for a slip of a Vocabulary entry ("locker" is not "Docker"). Loaded the first time a
//! Dictation has a near miss (about 180,000 words), and dropped after the idle time the models use.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::voice::KOKORO_DIR;

const LEXICON: &str = "lexicon-us-en.txt";

static PATH: OnceLock<PathBuf> = OnceLock::new();
/// The words and when they were last asked for.
static WORDS: Mutex<Option<(HashSet<String>, Instant)>> = Mutex::new(None);

/// Finds the lexicon; it is read only when first needed.
pub fn init(app: &AppHandle) {
    if let Some(root) = crate::models::locate(app, KOKORO_DIR) {
        let _ = PATH.set(root.join(KOKORO_DIR).join(LEXICON));
    }
}

/// Whether `word` (lowercase) is an English word. Without the lexicon, nothing is.
pub fn is_word(word: &str) -> bool {
    let mut words = WORDS.lock().unwrap();
    let (set, used) = words.get_or_insert_with(|| (load(), Instant::now()));
    *used = Instant::now();
    set.contains(word)
}

/// Whether the English word list is there to ask.
pub fn have_lexicon() -> bool {
    PATH.get().is_some_and(|p| p.is_file())
}

/// Frees the words when no Dictation has needed them for `after`.
pub fn unload_if_idle(after: Duration) {
    let mut words = WORDS.lock().unwrap();
    if words.as_ref().is_some_and(|(_, used)| used.elapsed() >= after) {
        *words = None;
    }
}

fn load() -> HashSet<String> {
    let Some(path) = PATH.get() else {
        return HashSet::new();
    };
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(err) => {
            log::warn!("Cleanup: no English word list ({err}); Vocabulary near misses are unguarded");
            HashSet::new()
        }
    }
}

/// The lexicon's first column, squashed the way Cleanup compares words ("don't" → "dont").
fn parse(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|l| l.split_whitespace().next())
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_first_column_as_cleanup_compares_words() {
        let words = parse("locker l ˈ ɑ k ə ɹ\nDon't d ˈ O n t\n");
        assert!(words.contains("locker"));
        assert!(words.contains("dont"));
        assert!(!words.contains("docker"));
    }

    #[test]
    fn the_bundled_lexicon_knows_common_words_but_not_misspellings() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/models/kokoro-multi-lang-v1_0/lexicon-us-en.txt"
        );
        let Ok(text) = std::fs::read_to_string(path) else {
            return; // models not fetched
        };
        let words = parse(&text);
        for w in ["locker", "lockers", "steak", "walked"] {
            assert!(words.contains(w), "{w}");
        }
        for w in ["kubernetis", "dockr", "zpeak"] {
            assert!(!words.contains(w), "{w}");
        }
    }
}
