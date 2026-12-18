//! What Dictation learns from the app it types into:
//! - Screen context: names and terms in the text around the Insertion Point and in the window's
//!   title ("Kubernetes", "Øines", "fetch_models") spell what was heard like them.
//! - Learning from corrections: a word the user puts in place of one Dictation typed ("cube er
//!   nettis" → "Kubernetes") joins the Vocabulary.
//!
//! The text is read through Accessibility into memory only. It is never logged or stored, and
//! goes nowhere else, except to the Model Provider when the user turned that on. Apps that offer
//! no text through Accessibility (Ghostty and other terminals) get neither.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::selection::{self, Field};
use crate::settings::Store;

/// How much text around the Insertion Point is read.
const BEFORE: usize = 600;
const AFTER: usize = 200;
/// At most this many terms, nearest the Insertion Point first.
const MAX_TERMS: usize = 150;

/// What the screen showed when Dictation started.
#[derive(Default)]
pub struct Screen {
    /// Names and terms, to spell what was heard like them (one-off Vocabulary).
    pub terms: Vec<String>,
    /// The text itself, for the Model Provider when the user allowed it.
    pub nearby: String,
}

/// Reads the text around the Insertion Point and the window's title.
pub fn read() -> Screen {
    let field = Field::focused()
        .and_then(|f| f.around_cursor(BEFORE, AFTER))
        .unwrap_or_default();
    let title = selection::window_title().unwrap_or_default();
    let nearby = format!("{title}\n{field}").trim().to_owned();
    Screen {
        terms: terms(&nearby, &crate::words::is_word),
        nearby,
    }
}

/// The words in `text` that look like names or terms rather than ordinary words: not in the
/// English word list (`is_word`), with a capital, a digit or an underscore in them ("GitHub",
/// "Anna", "v0.1", "fetch_models"). Ordinary words never join, so "locker" can't become "Docker".
pub fn terms(text: &str, is_word: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Nearest the Insertion Point last in the text, so first here.
    for raw in text
        .split(|c: char| c.is_whitespace() || ",;:()[]{}<>\"“”!?|*`".contains(c))
        .rev()
    {
        let word = raw.trim_matches(|c: char| ".'’-/".contains(c));
        let count = word.chars().count();
        if !(3..=32).contains(&count) || word.contains('/') || !word.chars().any(char::is_alphabetic) {
            continue;
        }
        let marked = word.chars().any(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_');
        let key = word.to_lowercase();
        if marked && !is_word(&key) && !out.iter().any(|t| t.to_lowercase() == key) {
            out.push(word.to_owned());
            if out.len() == MAX_TERMS {
                break;
            }
        }
    }
    out
}

// ── Learning from corrections ────────────────────────────────────────────

/// When to look again at what was typed: the user fixes a word soon after, or not at all.
const LOOK_AFTER: [Duration; 3] = [Duration::from_secs(8), Duration::from_secs(20), Duration::from_secs(45)];
/// Longer texts aren't compared, to keep it cheap.
const MAX_WORDS: usize = 1500;

/// Watches the field Dictation just typed `typed` into, and adds a word the user puts in place
/// of one it typed to the Vocabulary, with a hint saying so.
pub fn watch(app: &AppHandle, typed: &str) {
    if !app.state::<Store>().get().learn_words || typed.trim().is_empty() {
        return;
    }
    let (app, typed) = (app.clone(), typed.to_owned());
    std::thread::spawn(move || {
        // The paste lands first.
        std::thread::sleep(Duration::from_millis(500));
        let Some(field) = Field::focused() else { return };
        let Some(before) = field.text() else { return };
        for wait in LOOK_AFTER {
            std::thread::sleep(wait);
            let Some(after) = field.text() else { return };
            let found = learned(&before, &after, &typed, &crate::words::is_word);
            if found.is_empty() {
                continue;
            }
            let mut added = Vec::new();
            app.state::<Store>().update(|s| {
                for word in found {
                    if !s.vocabulary.iter().any(|v| v.to_lowercase() == word.to_lowercase()) {
                        s.vocabulary.push(word.clone());
                        added.push(word);
                    }
                }
            });
            if !added.is_empty() {
                // The words stay out of the log, as all the user's words do.
                log::info!("Learning: added {} corrected word(s) to the Vocabulary", added.len());
                let _ = app.emit("vocabulary-learned", ());
                // Never over the Listening Indicator of a Dictation going on now.
                if crate::dictation::recording(&app) {
                    return;
                }
                let list = added.iter().map(|w| format!("“{w}”")).collect::<Vec<_>>().join(", ");
                crate::indicator::hint_for(
                    &app,
                    &format!("Added {list} to Vocabulary (Settings → Vocabulary to remove)"),
                    Duration::from_secs(5),
                );
            }
            return;
        }
    });
}

/// The words the user put in place of words Dictation typed, between `before` and `after`:
/// one to three typed words replaced by one word that sounds alike (spelled alike once squashed)
/// and isn't an ordinary English word ("their" → "there" is grammar, not Vocabulary), or a name
/// given its capital ("anna" → "Anna").
pub fn learned(before: &str, after: &str, typed: &str, is_word: &dyn Fn(&str) -> bool) -> Vec<String> {
    let words = |s: &str| -> Vec<String> {
        s.split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned())
            .filter(|w| !w.is_empty())
            .collect()
    };
    let (a, b) = (words(before), words(after));
    if a.len() > MAX_WORDS || b.len() > MAX_WORDS {
        return Vec::new();
    }
    let typed: Vec<String> = words(typed).iter().map(|w| w.to_lowercase()).collect();
    let mut out = Vec::new();
    for (gone, came) in hunks(&a, &b) {
        let [new] = came.as_slice() else { continue };
        if gone.is_empty() || gone.len() > 3 || !gone.iter().all(|w| typed.contains(&w.to_lowercase())) {
            continue;
        }
        let heard: String = gone.concat().to_lowercase();
        let key = new.to_lowercase();
        if new.chars().count() < 3 || is_word(&key) || !new.chars().any(char::is_alphabetic) {
            continue;
        }
        // A word heard as several ("cube er nettis") strays further than one misspelled.
        let length = key.chars().count();
        let allowed = if gone.len() > 1 { length * 2 / 5 } else { length / 3 };
        let respelled = heard != key && edit_distance(&heard, &key) <= allowed.max(1);
        let recapitalised = gone.len() == 1 && heard == key && gone[0] != *new;
        if (respelled || recapitalised) && !out.contains(new) {
            out.push(new.clone());
        }
    }
    out
}

/// The changed stretches between `a` and `b`, word by word (a new capital is a change): what was taken
/// out of `a` and what was put in.
fn hunks(a: &[String], b: &[String]) -> Vec<(Vec<String>, Vec<String>)> {
    let (n, m) = (a.len(), b.len());
    let same = |i: usize, j: usize| a[i] == b[j];
    // Longest common subsequence, from the back.
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if same(i, j) {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    let mut hunk: (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    while i < n || j < m {
        if i < n && j < m && same(i, j) {
            if !hunk.0.is_empty() || !hunk.1.is_empty() {
                out.push(std::mem::take(&mut hunk));
            }
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            hunk.1.push(b[j].clone());
            j += 1;
        } else {
            hunk.0.push(a[i].clone());
            i += 1;
        }
    }
    if !hunk.0.is_empty() || !hunk.1.is_empty() {
        out.push(hunk);
    }
    out
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english(w: &str) -> bool {
        [
            "the", "we", "use", "for", "deploy", "it", "to", "tonight", "there", "their", "is", "a", "locker", "and",
            "hello", "thanks", "anna",
        ]
        .contains(&w)
            && w != "anna"
    }

    #[test]
    fn terms_are_names_and_identifiers_not_ordinary_words() {
        let t = terms(
            "Re: GitHub release v0.1.0\nThanks Anna, we use Kubernetes and fetch_models. The locker is there.",
            &english,
        );
        for want in ["GitHub", "Anna", "Kubernetes", "fetch_models", "v0.1.0"] {
            assert!(t.contains(&want.to_string()), "{want} in {t:?}");
        }
        for never in ["Thanks", "The", "locker", "Re"] {
            assert!(!t.contains(&never.to_string()), "{never} in {t:?}");
        }
    }

    #[test]
    fn a_corrected_word_is_learned_but_grammar_and_other_edits_are_not() {
        let typed = "We deploy it to cube er nettis tonight.";
        let before = format!("Hello. {typed} ");
        let after = "Hello. We deploy it to Kubernetes tonight. ";
        assert_eq!(learned(&before, after, typed, &english), ["Kubernetes"]);
        // A name given its capital.
        let typed = "Thanks anna.";
        assert_eq!(learned(typed, "Thanks Anna.", typed, &english), ["Anna"]);
        // Grammar: an English word for an English word.
        let typed = "Is it their?";
        assert!(learned(typed, "Is it there?", typed, &english).is_empty());
        // Words the user wrote that Dictation didn't type are left alone.
        let typed = "We deploy it.";
        assert!(learned("Hello. We deploy it.", "Hullo. We deploy it.", typed, &english).is_empty());
        // A whole rewrite is not a correction.
        assert!(learned(typed, "Something quite different entirely.", typed, &english).is_empty());
    }
}
