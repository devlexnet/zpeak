//! On-device Cleanup of dictated text: drops filler words and stutters and
//! enforces the Vocabulary's spelling. Runs in microseconds, so it never
//! costs Dictation latency.

use serde::{Deserialize, Serialize};

/// One thing Cleanup changed, shown in History.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// A filler word dropped, e.g. "um".
    Filler { word: String },
    /// A word said twice in a row, kept once.
    Repeat { word: String },
    /// The Vocabulary's spelling replaced what was heard.
    Vocabulary { heard: String, wrote: String },
    /// Translate typed this Dictation in another language; `said` is what was said, in
    /// language `from` ("en"), and the entry's text is what was typed, in `to`.
    Translated { from: String, to: String, said: String },
    /// The Model Provider's Cleanup pass rewrote the text; `before` is what on-device
    /// Cleanup had made of it.
    Model { before: String },
    /// A correction said aloud ("no wait", "scratch that") took these words back.
    Corrected { dropped: String },
}

const FILLERS: &[&str] = &[
    "um", "umm", "uh", "uhh", "uhm", "erm", "er", "ah", "ahh", "eh", "hmm", "hm", "mm", "mhm",
];

/// A word plus the punctuation stuck to either side of it.
#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub lead: String,
    pub word: String,
    pub trail: String,
    /// A line break or list number standing in for words (`lead` holds it), with no space after.
    pub brk: bool,
}

impl Token {
    pub(crate) fn brk(lead: &str) -> Self {
        Self {
            lead: lead.into(),
            word: String::new(),
            trail: String::new(),
            brk: true,
        }
    }

    fn parse(raw: &str) -> Self {
        let start = raw.find(|c: char| c.is_alphanumeric()).unwrap_or(raw.len());
        let end = raw
            .rfind(|c: char| c.is_alphanumeric())
            .map_or(start, |i| i + raw[i..].chars().next().unwrap().len_utf8());
        Self {
            lead: raw[..start].into(),
            word: raw[start..end].into(),
            trail: raw[end..].into(),
            brk: false,
        }
    }

    /// Lowercase letters and digits only, so "Z-Peak" and "zpeak" compare equal.
    pub(crate) fn key(&self) -> String {
        self.word
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    }

    pub(crate) fn ends_sentence(&self) -> bool {
        self.trail.contains(['.', '?', '!'])
    }
}

#[cfg(test)]
pub fn clean(raw: &str, vocabulary: &[String]) -> String {
    clean_with_changes(raw, vocabulary).0
}

/// Cleans `raw` and lists what was changed.
pub fn clean_with_changes(raw: &str, vocabulary: &[String]) -> (String, Vec<Change>) {
    clean_in(raw, vocabulary, is_english(None, raw))
}

/// As `clean_with_changes`; English fillers are dropped only when `english` (see `is_english`).
pub fn clean_in(raw: &str, vocabulary: &[String], english: bool) -> (String, Vec<Change>) {
    let out = clean_ctx(
        raw,
        &Ctx {
            vocabulary,
            english,
            ..Ctx::default()
        },
    );
    (out.text, out.changes)
}

/// What Cleanup needs to know about a Dictation besides what was said.
pub struct Ctx<'a> {
    /// The user's Vocabulary, and words from the screen around the Insertion Point.
    pub vocabulary: &'a [String],
    /// English fillers, corrections, lists and questions apply (see `is_english`).
    pub english: bool,
    /// The writing style of the app it is typed into.
    pub style: crate::polish::Style,
    /// Whether this text ends the Dictation (false for a phrase typed while talking).
    pub ends: bool,
    /// The number a list typed earlier in this Dictation expects next; 0 for none.
    pub list_next: usize,
    pub is_word: &'a dyn Fn(&str) -> bool,
}

impl Default for Ctx<'_> {
    fn default() -> Self {
        Self {
            vocabulary: &[],
            english: true,
            style: crate::polish::Style::Formal,
            ends: true,
            list_next: 0,
            is_word: &crate::words::is_word,
        }
    }
}

/// Cleanup's result.
pub struct Cleaned {
    pub text: String,
    pub changes: Vec<Change>,
    /// "Scratch that" came first: it takes back what was typed before this text.
    pub scratch_previous: bool,
    /// The number the list in this text expects next; 0 for none.
    pub list_next: usize,
}

/// Cleans `raw` for typing into an app (see `Ctx`).
pub fn clean_ctx(raw: &str, ctx: &Ctx) -> Cleaned {
    let mut changes = Vec::new();
    let mut tokens: Vec<Token> = raw.split_whitespace().map(Token::parse).collect();
    let mut scratch_previous = false;
    let mut list_next = ctx.list_next;
    if ctx.english {
        tokens = drop_fillers(tokens, &mut changes);
    }
    tokens = drop_stutters(tokens, &mut changes);
    if ctx.english {
        let corrected = crate::polish::corrections(tokens);
        tokens = corrected.tokens;
        scratch_previous = corrected.scratch_previous;
        changes.extend(
            corrected
                .dropped
                .into_iter()
                .map(|dropped| Change::Corrected { dropped }),
        );
        tokens = crate::polish::breaks(tokens);
        (tokens, list_next) = crate::polish::lists(tokens, ctx.list_next);
    }
    tokens = apply_vocabulary(tokens, ctx.vocabulary, ctx.is_word, &mut changes);
    let text = render(&tokens);
    let text = if ctx.english {
        // Line by line, as the addresses pass splits at any whitespace.
        text.split('\n')
            .map(|line| questions(&spoken_addresses(line)))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        text
    };
    let text = crate::polish::style(&text, ctx.style, ctx.ends, ctx.is_word);
    Cleaned {
        text,
        changes,
        scratch_previous,
        list_next,
    }
}

/// `text` and the space that separates it from what is typed next; none after a line break.
pub fn spaced(text: &str) -> String {
    if text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text} ")
    }
}

/// Whether a Dictation is English: Whisper set to `language` says so, and otherwise (Parakeet,
/// Whisper's auto-detect) `heard`, all of the Dictation so far, decides. The fillers are English
/// ones, and some are words elsewhere: Norwegian and Danish "er" is "is", Portuguese "um" is "a".
pub fn is_english(language: Option<&str>, heard: &str) -> bool {
    match language {
        Some(l) => l == "en",
        // Without the word list, as before: English.
        None => !crate::words::have_lexicon() || looks_english(heard, &crate::words::is_word),
    }
}

/// Whether most words (fillers aside) are English ones: 86 to 100 % in English test sentences,
/// 14 to 38 % in Norwegian, Portuguese and German ones. Under four words, all of them must be,
/// as one word decides: "Det er fint" is not English ("det" and "fint" aren't English words).
fn looks_english(text: &str, is_word: &dyn Fn(&str) -> bool) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| Token::parse(w).key())
        .filter(|w| !w.is_empty() && !FILLERS.contains(&w.as_str()))
        .collect();
    let known = words.iter().filter(|w| is_word(w)).count();
    if words.len() < 4 {
        return known == words.len();
    }
    known * 10 >= words.len() * 6
}

/// As `clean_with_changes`, with `is_word` telling which words are real English words: those are
/// never taken for a one-letter slip of a Vocabulary entry ("locker" stays, not "Docker").
pub fn clean_with_words(raw: &str, vocabulary: &[String], is_word: &dyn Fn(&str) -> bool) -> (String, Vec<Change>) {
    clean_words(raw, vocabulary, is_word, true)
}

fn clean_words(
    raw: &str,
    vocabulary: &[String],
    is_word: &dyn Fn(&str) -> bool,
    english: bool,
) -> (String, Vec<Change>) {
    let out = clean_ctx(
        raw,
        &Ctx {
            vocabulary,
            english,
            is_word,
            ..Ctx::default()
        },
    );
    (out.text, out.changes)
}

const WH: &[&str] = &["what", "where", "when", "why", "who", "whom", "whose", "which", "how"];
const WH_IS: &[&str] = &[
    "what's", "where's", "who's", "how's", "when's", "why's", "what're", "who're",
];
const AUX: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "am",
    "do",
    "does",
    "did",
    "can",
    "could",
    "will",
    "would",
    "should",
    "shall",
    "may",
    "might",
    "must",
    "have",
    "has",
    "had",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "don't",
    "doesn't",
    "didn't",
    "can't",
    "couldn't",
    "won't",
    "wouldn't",
    "shouldn't",
    "haven't",
    "hasn't",
];
const SUBJECT: &[&str] = &[
    "i",
    "you",
    "we",
    "he",
    "she",
    "it",
    "they",
    "there",
    "this",
    "that",
    "these",
    "those",
    "the",
    "a",
    "an",
    "your",
    "my",
    "our",
    "his",
    "her",
    "their",
    "its",
    "someone",
    "anyone",
    "anybody",
    "everyone",
    "everything",
    "anything",
];
/// Words that lead into a sentence without changing what it is: "So what is left?"
const LEAD_IN: &[&str] = &[
    "so", "and", "but", "okay", "ok", "hey", "well", "then", "now", "also", "anyway",
];

/// Ends English questions with "?" where Parakeet wrote "." (a flat voice, as people dictate):
/// a question word and a verb ("What is left to build", "Where should I put it"), or a verb
/// before its subject ("Is the build green", "Can you send it"). A question word before its
/// subject starts a statement ("What I need is coffee", "When I get home, I'll call").
pub fn questions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (k, &(i, c)) in chars.iter().enumerate() {
        let at_end = chars.get(k + 1).is_none_or(|&(_, n)| n.is_whitespace());
        if !matches!(c, '.' | '!' | '?') || !at_end {
            continue;
        }
        let sentence = &text[start..i];
        out.push_str(sentence);
        out.push(if c == '.' && is_question(sentence) { '?' } else { c });
        start = i + c.len_utf8();
    }
    out.push_str(&text[start..]);
    out
}

fn is_question(sentence: &str) -> bool {
    let words: Vec<String> = sentence
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .replace('’', "'")
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let words = match words.first() {
        Some(w) if LEAD_IN.contains(&w.as_str()) => &words[1..],
        _ => &words[..],
    };
    let (Some(first), Some(second)) = (words.first(), words.get(1)) else {
        return false;
    };
    let (first, second) = (first.as_str(), second.as_str());
    if WH_IS.contains(&first) {
        return true;
    }
    if WH.contains(&first) {
        // "What is left is the hard part": a second verb makes it a statement.
        let again = words[2..]
            .iter()
            .any(|w| matches!(w.as_str(), "is" | "are" | "was" | "were"));
        return AUX.contains(&second) && !again
            || first == "how" && matches!(second, "many" | "much" | "long" | "often" | "far" | "old" | "big");
    }
    AUX.contains(&first) && SUBJECT.contains(&second)
}

/// Endings a spoken "dot" joins: "example dot com" → "example.com".
const TLDS: &[&str] = &[
    "com", "net", "org", "io", "dev", "app", "ai", "co", "no", "se", "dk", "fi", "de", "uk", "eu", "us", "edu", "gov",
    "me", "info", "xyz", "tech", "cloud", "sh",
];

/// Words before "at" that are never an email address's start: "look at github.com", "find it
/// at example.com".
const NOT_A_NAME: &[&str] = &[
    "look",
    "looked",
    "looking",
    "find",
    "found",
    "check",
    "see",
    "read",
    "go",
    "it",
    "you",
    "me",
    "us",
    "them",
    "him",
    "her",
    "this",
    "that",
    "here",
    "there",
    "available",
    "online",
    "live",
    "hosted",
    "posted",
    "published",
    "docs",
    "documentation",
    "website",
    "site",
    "page",
    "stuff",
    "everything",
    "more",
    "details",
    "info",
    "out",
    "up",
    "is",
    "are",
    "was",
    "be",
    "sign",
    "signed",
    "log",
    "logged",
    "work",
    "works",
    "working",
];

/// Email and web addresses said aloud, as Parakeet writes them: "anna at example.com" →
/// "anna@example.com", "example.com slash docs" → "example.com/docs", and a "dot" Parakeet
/// left as a word ("example dot com", "anna dot berg at …").
pub fn spoken_addresses(text: &str) -> String {
    let mut words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
    let bare = |w: &str| w.trim_end_matches(['.', ',', '!', '?', ';', ':']).to_owned();
    let ends_clause = |w: &str| w.ends_with(['.', ',', '!', '?', ';', ':']);
    // "x dot y": joined when y is an ending, or an "at" or "dot" follows (an address goes on).
    let mut i = 1;
    while i + 1 < words.len() {
        let next = bare(&words[i + 1]).to_lowercase();
        let goes_on = words
            .get(i + 2)
            .is_some_and(|w| matches!(bare(w).to_lowercase().as_str(), "at" | "dot"));
        if words[i].eq_ignore_ascii_case("dot")
            && !ends_clause(&words[i - 1])
            && !ends_clause(&words[i])
            && (TLDS.contains(&next.as_str()) || goes_on && !ends_clause(&words[i + 1]))
        {
            let joined = format!("{}.{}", words[i - 1], words[i + 1].to_lowercase());
            words.splice(i - 1..i + 2, [joined]);
        } else {
            i += 1;
        }
    }
    // "x at domain" → "x@domain".
    let mut i = 1;
    while i + 1 < words.len() {
        let local = words[i - 1].to_lowercase();
        let domain = bare(&words[i + 1]);
        if words[i].eq_ignore_ascii_case("at")
            && !ends_clause(&words[i - 1])
            && is_domain(&domain)
            && local
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
            && !NOT_A_NAME.contains(&local.as_str())
        {
            let tail = &words[i + 1][domain.len()..];
            let joined = format!("{local}@{}{tail}", domain.to_lowercase());
            words.splice(i - 1..i + 2, [joined]);
        } else {
            i += 1;
        }
    }
    // "domain slash path" → "domain/path".
    let mut i = 1;
    while i + 1 < words.len() {
        let before = words[i - 1].clone();
        let host = before.split('/').next().unwrap_or("");
        if words[i].eq_ignore_ascii_case("slash") && !ends_clause(&before) && (is_domain(host) || before.contains('/'))
        {
            let joined = format!("{before}/{}", words[i + 1].to_lowercase());
            words.splice(i - 1..i + 2, [joined]);
        } else {
            i += 1;
        }
    }
    words.join(" ")
}

/// "example.com", "mail.devlex.net": letters, digits and hyphens in parts, a known ending.
fn is_domain(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && TLDS.contains(&parts[parts.len() - 1].to_lowercase().as_str())
}

fn drop_fillers(tokens: Vec<Token>, changes: &mut Vec<Change>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for t in tokens {
        if !FILLERS.contains(&t.key().as_str()) {
            out.push(t);
            continue;
        }
        changes.push(Change::Filler { word: t.key() });
        let Some(prev) = out.last_mut() else { continue };
        if t.ends_sentence() {
            // Keep a sentence end the filler carried: "ship it, um." → "ship it."
            prev.trail = t.trail.trim_start_matches(',').to_owned();
        } else if t.trail == "," && prev.trail == "," {
            // A filler set off by commas takes them with it: "should, uh, ship".
            prev.trail.clear();
        }
    }
    out
}

/// Drops immediate repeats: "the, the review" → "the review".
/// Words that never end a phrase, so said twice across a comma they are a stutter ("the, the",
/// "I, I think"). Any other word repeated across a comma is kept: "who wrote it, it is known"
/// (found by the Dictation benchmark, tools/dictation-bench).
const LEADING: &[&str] = &[
    "a", "an", "and", "but", "he", "i", "my", "of", "or", "our", "she", "the", "their", "they", "to", "we", "your",
];

fn drop_stutters(tokens: Vec<Token>, changes: &mut Vec<Change>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for t in tokens {
        if let Some(prev) = out.last_mut() {
            let across_comma = prev.trail.contains(',') && !LEADING.contains(&prev.key().as_str());
            if !t.word.is_empty() && prev.key() == t.key() && !prev.ends_sentence() && !across_comma {
                changes.push(Change::Repeat { word: t.word });
                prev.trail = t.trail;
                continue;
            }
        }
        out.push(t);
    }
    out
}

fn apply_vocabulary(
    mut tokens: Vec<Token>,
    vocabulary: &[String],
    is_word: &dyn Fn(&str) -> bool,
    changes: &mut Vec<Change>,
) -> Vec<Token> {
    for entry in vocabulary {
        let entry = entry.trim();
        let parts: Vec<&str> = entry.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let squashed: String = entry
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        let mut i = 0;
        while i < tokens.len() {
            // Try every run of up to three tokens that spells the entry once spaces
            // and punctuation are removed: "z peak" or "Z-peak" → "Zpeak".
            let mut matched = 0;
            let mut joined = String::new();
            for (n, t) in tokens[i..].iter().take(parts.len().max(3)).enumerate() {
                joined.push_str(&t.key());
                if joined == squashed || (n == 0 && close(&joined, &squashed) && !is_word(&joined)) {
                    matched = n + 1;
                    break;
                }
                if !squashed.starts_with(&joined) || t.ends_sentence() {
                    break;
                }
            }
            if matched > 0 {
                let heard = tokens[i..i + matched]
                    .iter()
                    .map(|t| t.word.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if heard != entry {
                    changes.push(Change::Vocabulary {
                        heard,
                        wrote: entry.to_owned(),
                    });
                }
                let trail = tokens[i + matched - 1].trail.clone();
                tokens[i].word = entry.to_owned();
                tokens[i].trail = trail;
                tokens.drain(i + 1..i + matched);
            }
            i += 1;
        }
    }
    tokens
}

/// One typo away, for long words only, so short common words never get replaced. Real words are
/// guarded by the caller.
fn close(heard: &str, entry: &str) -> bool {
    entry.chars().count() >= 6 && heard != entry && edit_distance(heard, entry) <= 1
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

fn render(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut sentence_start = true;
    let mut glued = false;
    for t in tokens {
        if t.brk {
            out.truncate(out.trim_end_matches(' ').len());
            out.push_str(&t.lead);
            (sentence_start, glued) = (true, true);
            continue;
        }
        let mut word = t.word.clone();
        if sentence_start {
            word = capitalise(&word);
        }
        let piece = format!("{}{}{}", t.lead, word, t.trail);
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() && !glued {
            out.push(' ');
        }
        glued = false;
        out.push_str(&piece);
        if !t.word.is_empty() {
            sentence_start = t.ends_sentence();
        }
    }
    tidy(&out)
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Removes punctuation left dangling by dropped words.
fn tidy(text: &str) -> String {
    let mut s = text.trim_start_matches([',', ' ', ';']).to_owned();
    for (from, to) in [
        (", ,", ","),
        (",,", ","),
        (", .", "."),
        (",.", "."),
        (", ?", "?"),
        (", !", "!"),
    ] {
        while s.contains(from) {
            s = s.replace(from, to);
        }
    }
    // A line break or list number first stays: it continues what was typed before.
    s.trim_matches(' ').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean_plain(raw: &str) -> String {
        clean(raw, &[])
    }

    #[test]
    fn questions_said_flat_get_their_question_mark() {
        for (said, written) in [
            ("What is left to build.", "What is left to build?"),
            ("So what is left to build.", "So what is left to build?"),
            (
                "Where should I put the new settings page.",
                "Where should I put the new settings page?",
            ),
            (
                "Can you send me the report before Friday.",
                "Can you send me the report before Friday?",
            ),
            ("Is the build green on main.", "Is the build green on main?"),
            ("Do we need a model for this.", "Do we need a model for this?"),
            ("How many tests failed.", "How many tests failed?"),
            ("What's next.", "What's next?"),
            ("It works. Did you merge it.", "It works. Did you merge it?"),
            // Statements stay.
            ("What I need is coffee.", "What I need is coffee."),
            ("When I get home, I will call.", "When I get home, I will call."),
            ("What is left is the hard part.", "What is left is the hard part."),
            ("I wonder what is left.", "I wonder what is left."),
            ("Could be worse.", "Could be worse."),
            ("That is amazing!", "That is amazing!"),
            ("Is it done? Yes.", "Is it done? Yes."),
            ("Go to example.com.", "Go to example.com."),
        ] {
            assert_eq!(questions(said), written);
        }
    }

    #[test]
    fn email_and_web_addresses_said_aloud() {
        assert_eq!(
            spoken_addresses("Send it to Anna at example.com."),
            "Send it to anna@example.com."
        );
        assert_eq!(
            spoken_addresses("Mail anna dot berg at devlex dot net"),
            "Mail anna.berg@devlex.net"
        );
        assert_eq!(
            spoken_addresses("Go to example.com slash docs."),
            "Go to example.com/docs."
        );
        assert_eq!(
            spoken_addresses("Open example dot com slash docs slash api"),
            "Open example.com/docs/api"
        );
        // Not addresses.
        assert_eq!(
            spoken_addresses("Look at github.com today."),
            "Look at github.com today."
        );
        assert_eq!(spoken_addresses("Find it at example.com."), "Find it at example.com.");
        assert_eq!(spoken_addresses("We met at noon."), "We met at noon.");
        assert_eq!(spoken_addresses("Put a dot at the end."), "Put a dot at the end.");
        assert_eq!(
            spoken_addresses("It was a slash and burn plan."),
            "It was a slash and burn plan."
        );
    }

    #[test]
    fn fillers_are_english_only() {
        let no = "Det er bra, og vi er klare til å sende rapporten i morgen tidlig.";
        assert_eq!(clean_in(no, &[], false).0, no);
        assert_eq!(clean_in("Um, ship it today.", &[], true).0, "Ship it today.");
        assert!(!is_english(Some("no"), "Um, ship it."));
        assert!(is_english(Some("en"), no));
        // Language unknown: told by how many words are English (the lexicon's, as measured).
        let english = |w: &str| {
            [
                "er", "bra", "i", "morgen", "um", "e", "para", "a", "so", "ship", "it", "the", "release", "on",
                "friday",
            ]
            .contains(&w)
        };
        assert!(!looks_english(no, &english));
        assert!(!looks_english(
            "Eu comprei um carro novo e um presente para a minha mãe ontem.",
            &english
        ));
        assert!(looks_english("Um, so ship it, er, the release on Friday.", &english));
        assert!(!looks_english("Det er bra.", &english));
        assert!(looks_english("Um, ship it.", &english));
        assert!(looks_english("", &english));
    }

    #[test]
    fn drops_fillers_and_recapitalises() {
        assert_eq!(
            clean_plain("Um, so I think we should, uh, ship the release on Friday."),
            "So I think we should ship the release on Friday."
        );
    }

    #[test]
    fn drops_stutters_left_by_fillers() {
        assert_eq!(clean_plain("after the uh, um, the review."), "After the review.");
    }

    #[test]
    fn keeps_sentence_end_carried_by_filler() {
        assert_eq!(clean_plain("ship it, um. Then test."), "Ship it. Then test.");
    }

    #[test]
    fn leaves_clean_text_alone() {
        let text = "Hey team, quick update on the scaffold. The tray icon works.";
        assert_eq!(clean_plain(text), text);
    }

    #[test]
    fn keeps_a_word_repeated_across_a_comma_that_can_end_a_phrase() {
        assert_eq!(
            clean_plain("While no one knows who wrote it, it is known."),
            "While no one knows who wrote it, it is known."
        );
        assert_eq!(clean_plain("I, I think so."), "I think so.");
        assert_eq!(clean_plain("Put it in the, the box."), "Put it in the box.");
    }

    #[test]
    fn does_not_merge_repeats_across_sentences() {
        assert_eq!(clean_plain("It works. Works fine."), "It works. Works fine.");
    }

    #[test]
    fn vocabulary_fixes_casing() {
        assert_eq!(
            clean("push it to github today", &["GitHub".into()]),
            "Push it to GitHub today"
        );
    }

    #[test]
    fn vocabulary_joins_split_words() {
        assert_eq!(clean("the z peak release.", &["Zpeak".into()]), "The Zpeak release.");
        assert_eq!(clean("open Z-Peak, now", &["Zpeak".into()]), "Open Zpeak, now");
    }

    #[test]
    fn vocabulary_fixes_near_misses_of_long_words_only() {
        assert_eq!(
            clean("deploy to kubernetis", &["Kubernetes".into()]),
            "Deploy to Kubernetes"
        );
        assert_eq!(clean("I ate a steak", &["Zpeak".into()]), "I ate a steak");
    }

    #[test]
    fn vocabulary_never_rewrites_a_real_word() {
        let english = |w: &str| ["locker", "put", "it", "in", "the"].contains(&w);
        let docker = ["Docker".to_owned()];
        assert_eq!(
            clean_with_words("put it in the locker", &docker, &english).0,
            "Put it in the locker"
        );
        assert_eq!(
            clean_with_words("run it in dockr", &docker, &english).0,
            "Run it in Docker"
        );
    }

    #[test]
    fn lists_what_it_changed() {
        let (text, changes) = clean_with_changes("um push the the fix to github", &["GitHub".into()]);
        assert_eq!(text, "Push the fix to GitHub");
        assert_eq!(
            changes,
            [
                Change::Filler { word: "um".into() },
                Change::Repeat { word: "the".into() },
                Change::Vocabulary {
                    heard: "github".into(),
                    wrote: "GitHub".into()
                },
            ]
        );
    }

    #[test]
    fn vocabulary_matches_multi_word_entries() {
        assert_eq!(
            clean("ask claude code to do it", &["Claude Code".into()]),
            "Ask Claude Code to do it"
        );
    }
}
