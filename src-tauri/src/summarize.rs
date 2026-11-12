//! Quick Summarize: picks the Selection's key sentences, with no model.
//!
//! The text is split into sentences (headings, bullets and code blocks understood), boilerplate
//! and repeats are dropped, and the rest are ranked with TextRank: a sentence that shares words
//! with many other sentences is central. The first sentence of the text and of each section
//! count for more, and a sentence that leans on the one before it ("This means…") for less,
//! because read aloud on its own it makes no sense. The picked sentences are spoken in their
//! original order.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// How long a summary is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    /// About three sentences.
    #[default]
    Short,
    /// About a fifth of the Selection.
    Longer,
}

impl Length {
    /// How many of `total` sentences to keep.
    fn keep(self, total: usize) -> usize {
        match self {
            Length::Short => 3,
            Length::Longer => (total / 5).clamp(4, 20),
        }
    }
}

impl Length {
    /// How many sentences Better Summarize asks the Language Model for, and speaks at most.
    pub fn better_sentences(self) -> usize {
        match self {
            Length::Short => 3,
            Length::Longer => 6,
        }
    }
}

/// Splits text that streams in piece by piece into whole sentences. A sentence counts as
/// finished only once the next one has started, so "3." then "5" or "e." then "g." stay whole.
#[derive(Default)]
pub struct SentenceStream {
    pending: String,
}

impl SentenceStream {
    /// Adds a piece; returns the sentences it finished.
    pub fn push(&mut self, piece: &str) -> Vec<String> {
        self.pending.push_str(&piece.replace('\n', " "));
        let mut parts = split(&self.pending);
        let last = parts.pop().unwrap_or_default();
        if !parts.is_empty() {
            // Keep the unfinished sentence as written, trailing space included.
            let start = self.pending.rfind(last.as_str()).unwrap_or(0);
            self.pending.drain(..start);
        }
        parts
    }

    /// The last sentence, once the text has ended.
    pub fn finish(self) -> Option<String> {
        let rest = self.pending.trim();
        (!rest.is_empty()).then(|| rest.to_owned())
    }
}

/// A Language Model sentence ready to speak: Markdown marks, line breaks and stray quotes
/// removed. None for a preamble ("Here is a summary:") or a sentence with no words.
pub fn tidy(sentence: &str) -> Option<String> {
    let plain = plain(sentence);
    let plain = plain.trim_start_matches(|c: char| c == '-' || c == '•' || c.is_whitespace());
    let plain = plain.trim_matches(|c: char| c == '"' || c == '\u{201c}' || c == '\u{201d}' || c.is_whitespace());
    let lower = plain.to_lowercase();
    let preamble = plain.ends_with(':')
        || ["here is", "here's", "here are", "sure", "summary:", "in summary:"]
            .iter()
            .any(|p| lower.starts_with(p));
    (!preamble && plain.chars().any(char::is_alphanumeric)).then(|| plain.to_owned())
}

/// A summary and how much of the Selection it kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub text: String,
    pub kept: usize,
    pub of: usize,
}

/// Why a Selection is read as written instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsummarized {
    /// It is already about as short as its summary.
    Short,
    /// It is mostly headings or short lines (a list of names, a chat log), not sentences.
    NoProse,
}

/// The most sentences ranked, so a whole long document (⌘A on a book) answers at once:
/// ranking is quadratic, and 300 sentences take tens of milliseconds.
const MOST_RANKED: usize = 300;
/// How many earlier sentences each one is checked against for repeats.
const REPEAT_WINDOW: usize = 50;

/// The Selection's key sentences, or why it should be read as written.
pub fn quick(text: &str, length: Length) -> Result<Summary, Unsummarized> {
    let (sentences, headings) = sentences(text);
    let total = sentences.len();
    let keep = length.keep(total);
    if total <= keep + 1 {
        return Err(if headings > total {
            Unsummarized::NoProse
        } else {
            Unsummarized::Short
        });
    }
    Ok(Summary {
        text: pick(&sentences, keep),
        kept: keep,
        of: total,
    })
}

/// Better Summarize's first step: the Selection as plain prose for the Language Model, cut to
/// its `most` key sentences when longer, and how many sentences it had. Headings, code, HTML
/// and boilerplate are already gone. Empty when it has no sentences.
pub fn relevant(text: &str, most: usize) -> (String, usize) {
    let (sentences, _) = sentences(text);
    let total = sentences.len();
    let text = if total <= most {
        let all: Vec<&str> = sentences.iter().map(|s| s.text.as_str()).collect();
        all.join(" ")
    } else {
        pick(&sentences, most)
    };
    (text, total)
}

/// The `keep` best sentences, in their original order.
fn pick(sentences: &[Sentence], keep: usize) -> String {
    let ranked = candidates(sentences);
    let words: Vec<HashSet<String>> = ranked.iter().map(|&i| content_words(&sentences[i].text)).collect();
    let rank = text_rank(&words);
    let scores: Vec<f64> = ranked
        .iter()
        .zip(&rank)
        .map(|(&i, r)| {
            let s = &sentences[i];
            let mut score = *r;
            if i == 0 {
                score *= 2.0;
            } else if s.leads_section {
                score *= 1.3;
            }
            if leans_back(&s.text) && !s.leads_section {
                score *= 0.5;
            }
            let n = s.text.split_whitespace().count();
            if n < 5 {
                score *= 0.5;
            } else if n > 45 {
                score *= 0.7;
            }
            score
        })
        .collect();
    let mut order: Vec<usize> = (0..ranked.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    let keep = keep.min(ranked.len());
    let mut picked: Vec<usize> = order[..keep].iter().map(|&k| ranked[k]).collect();
    picked.sort_unstable();
    picked
        .iter()
        .map(|&i| sentences[i].text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Which sentences are ranked: all of them, or for a long text the first, each section's
/// lead and an even spread of the rest, up to MOST_RANKED.
fn candidates(sentences: &[Sentence]) -> Vec<usize> {
    let total = sentences.len();
    if total <= MOST_RANKED {
        return (0..total).collect();
    }
    let mut chosen: Vec<usize> = std::iter::once(0)
        .chain((1..total).filter(|&i| sentences[i].leads_section))
        .take(MOST_RANKED / 2)
        .collect();
    let room = MOST_RANKED - chosen.len();
    chosen.extend((0..room).map(|k| k * total / room));
    chosen.sort_unstable();
    chosen.dedup();
    chosen
}

#[derive(Debug)]
struct Sentence {
    text: String,
    /// The first sentence after a heading.
    leads_section: bool,
}

/// The text's sentences, without headings, code, boilerplate or repeats, and how many
/// heading lines it had.
fn sentences(text: &str) -> (Vec<Sentence>, usize) {
    let mut headings = 0;
    let mut out: Vec<Sentence> = Vec::new();
    let mut seen: Vec<HashSet<String>> = Vec::new();
    let mut after_heading = false;
    let mut in_code = false;
    let mut paragraph = String::new();

    let mut flush = |paragraph: &mut String, after_heading: &mut bool, out: &mut Vec<Sentence>| {
        for s in split(paragraph) {
            if boilerplate(&s) {
                continue;
            }
            let words = content_words(&s);
            if words.is_empty() || seen.iter().rev().take(REPEAT_WINDOW).any(|w| similar(w, &words)) {
                continue;
            }
            seen.push(words);
            out.push(Sentence {
                text: s,
                leads_section: std::mem::take(after_heading),
            });
        }
        paragraph.clear();
    };

    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code = !in_code;
            flush(&mut paragraph, &mut after_heading, &mut out);
            continue;
        }
        if in_code {
            continue;
        }
        let heading_mark = trimmed.starts_with('#');
        let plain = if trimmed.starts_with('|') {
            String::new()
        } else {
            plain(trimmed)
        };
        let trimmed = plain.as_str();
        if trimmed.is_empty() {
            flush(&mut paragraph, &mut after_heading, &mut out);
            continue;
        }
        // A hard-wrapped paragraph's first line can look like a heading: one only starts a
        // block, and the line after it doesn't carry on its sentence in lower case.
        let carries_on = lines
            .peek()
            .and_then(|next| next.trim().chars().next())
            .is_some_and(char::is_lowercase);
        if heading_mark || (paragraph.is_empty() && !carries_on && heading(trimmed)) {
            flush(&mut paragraph, &mut after_heading, &mut out);
            after_heading = true;
            headings += 1;
            continue;
        }
        if let Some(item) = bullet(trimmed) {
            // Each item is its own sentence, ended so it is spoken as one.
            flush(&mut paragraph, &mut after_heading, &mut out);
            paragraph.push_str(item);
            if !item.ends_with(['.', '!', '?', ':', ';']) {
                paragraph.push('.');
            }
            flush(&mut paragraph, &mut after_heading, &mut out);
            continue;
        }
        if !paragraph.is_empty() {
            paragraph.push(' ');
        }
        paragraph.push_str(trimmed);
    }
    flush(&mut paragraph, &mut after_heading, &mut out);
    (out, headings)
}

/// A line as it would be read: HTML tags, Markdown images, link targets, emphasis marks,
/// inline-code ticks and quote marks removed. Tables come out empty.
fn plain(line: &str) -> String {
    let line = line.trim_start_matches('>').trim_start();
    let chars: Vec<char> = line.chars().collect();
    let close = |from: usize, c: char| chars[from..].iter().position(|&x| x == c).map(|p| from + p);
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '<' && next.is_some_and(|n| n.is_ascii_alphabetic() || n == '/' || n == '!') {
            if let Some(end) = close(i, '>') {
                out.push(' ');
                i = end + 1;
                continue;
            }
        }
        if c == '[' || (c == '!' && next == Some('[')) {
            let open = if c == '!' { i + 1 } else { i };
            if let Some(end) = close(open, ']') {
                let target = (chars.get(end + 1) == Some(&'('))
                    .then(|| close(end + 1, ')'))
                    .flatten();
                if let Some(after) = target {
                    if c == '[' {
                        out.extend(&chars[open + 1..end]);
                    }
                    i = after + 1;
                    continue;
                }
            }
        }
        if c == '`' || ((c == '*' || c == '_') && next == Some(c)) {
            i += if c == '`' { 1 } else { 2 };
            continue;
        }
        out.push(c);
        i += 1;
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let out = out.trim_start_matches('#').trim();
    if out.chars().any(char::is_alphanumeric) {
        out.to_owned()
    } else {
        String::new()
    }
}

/// A Markdown heading, or a short line with no closing punctuation that starts with a capital.
fn heading(line: &str) -> bool {
    if line.starts_with('#') {
        return true;
    }
    let words = line.split_whitespace().count();
    words <= 8
        && line.chars().count() <= 60
        && !line.ends_with(['.', '!', '?', ':', ';', ',', '"', '\u{201d}', ')'])
        && line.chars().next().is_some_and(char::is_uppercase)
        && bullet(line).is_none()
}

/// The text of a list item: "- x", "* x", "• x", "1. x", "1) x".
fn bullet(line: &str) -> Option<&str> {
    for mark in ["- ", "* ", "• ", "– "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(rest.trim());
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits) {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(rest.trim());
        }
    }
    None
}

const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "etc", "vs", "cf", "mr", "mrs", "ms", "dr", "prof", "st", "jr", "sr", "inc", "ltd", "co", "no",
    "fig", "approx", "dept", "est", "u.s", "u.k", "a.m", "p.m",
];

/// Splits a paragraph at ". ", "! " and "? " (closing quotes and brackets kept), except after
/// an abbreviation or an initial.
fn split(paragraph: &str) -> Vec<String> {
    let chars: Vec<char> = paragraph.chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '.' | '!' | '?') {
            let mut end = i + 1;
            while end < chars.len()
                && matches!(chars[end], '.' | '!' | '?' | '"' | '\'' | '\u{201d}' | '\u{2019}' | ')')
            {
                end += 1;
            }
            let next = chars[end..].iter().position(|c| !c.is_whitespace()).map(|p| end + p);
            let spaced = end < chars.len() && chars[end].is_whitespace();
            let starts_new = next.is_some_and(|n| {
                let c = chars[n];
                c.is_uppercase() || c.is_ascii_digit() || matches!(c, '"' | '\u{201c}' | '(' | '\'')
            });
            if spaced && starts_new && !(chars[i] == '.' && abbreviated(&chars[start..i])) {
                push(&mut out, &chars[start..end]);
                start = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    push(&mut out, &chars[start..]);
    out
}

fn push(out: &mut Vec<String>, chars: &[char]) {
    let s: String = chars.iter().collect::<String>().trim().to_owned();
    if !s.is_empty() {
        out.push(s);
    }
}

/// Whether the word before a full stop is an abbreviation or a one-letter initial.
fn abbreviated(before: &[char]) -> bool {
    let word: String = before
        .iter()
        .rev()
        .take_while(|c| !c.is_whitespace() && **c != '(')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let word = word.to_lowercase();
    (word.chars().count() == 1 && word.chars().all(char::is_alphabetic)) || ABBREVIATIONS.contains(&word.as_str())
}

/// Sentences that are page furniture rather than content.
fn boilerplate(s: &str) -> bool {
    let lower = s.to_lowercase();
    const MARKS: &[&str] = &[
        "all rights reserved",
        "cookie",
        "subscribe",
        "sign up for",
        "click here",
        "read more",
        "share this",
        "follow us",
        "privacy policy",
        "terms of service",
        "advertisement",
        "©",
    ];
    if MARKS.iter().any(|m| lower.contains(m)) {
        return true;
    }
    let letters = s.chars().filter(|c| c.is_alphabetic()).count();
    letters * 2 < s.chars().count()
}

/// Openers that only make sense after the sentence before.
fn leans_back(s: &str) -> bool {
    const OPENERS: &[&str] = &[
        "this",
        "that",
        "these",
        "those",
        "it",
        "its",
        "they",
        "their",
        "he",
        "she",
        "his",
        "her",
        "however",
        "but",
        "and",
        "so",
        "also",
        "therefore",
        "thus",
        "hence",
        "instead",
        "still",
        "then",
        "meanwhile",
        "otherwise",
        "moreover",
        "furthermore",
        "such",
        "here",
    ];
    let first = s
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    OPENERS.contains(&first.as_str())
}

const STOPWORDS: &[&str] = &[
    "a", "about", "after", "all", "also", "an", "and", "any", "are", "as", "at", "be", "because", "been", "before",
    "but", "by", "can", "could", "did", "do", "does", "for", "from", "had", "has", "have", "he", "her", "here", "his",
    "how", "i", "if", "in", "into", "is", "it", "its", "just", "more", "most", "my", "no", "not", "of", "on", "one",
    "only", "or", "other", "our", "out", "over", "she", "so", "some", "than", "that", "the", "their", "them", "then",
    "there", "these", "they", "this", "those", "to", "up", "very", "was", "we", "were", "what", "when", "which",
    "while", "who", "will", "with", "would", "you", "your",
];

/// A sentence's distinct content words, lower-cased with a plural "s" dropped.
fn content_words(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| w.chars().count() > 1 && !STOPWORDS.contains(&w.as_str()))
        .map(|w| match w.strip_suffix('s') {
            Some(stem) if stem.chars().count() > 3 && !stem.ends_with('s') => stem.to_owned(),
            _ => w,
        })
        .collect()
}

/// Nearly the same sentence: most of the shorter one's words are in the other.
fn similar(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let shared = a.intersection(b).count();
    let smaller = a.len().min(b.len());
    smaller >= 3 && shared * 10 >= smaller * 9
}

/// TextRank (Mihalcea and Tarau, 2004): PageRank over sentences linked by shared words.
fn text_rank(words: &[HashSet<String>]) -> Vec<f64> {
    let n = words.len();
    let mut weight = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            let shared = words[i].intersection(&words[j]).count();
            if shared == 0 {
                continue;
            }
            let norm = ((words[i].len() as f64).ln() + (words[j].len() as f64).ln()).max(1.0);
            let w = shared as f64 / norm;
            weight[i][j] = w;
            weight[j][i] = w;
        }
    }
    let out: Vec<f64> = weight.iter().map(|row| row.iter().sum()).collect();
    let mut rank = vec![1.0; n];
    for _ in 0..50 {
        let next: Vec<f64> = (0..n)
            .map(|i| {
                let incoming: f64 = (0..n)
                    .filter(|&j| out[j] > 0.0)
                    .map(|j| weight[j][i] / out[j] * rank[j])
                    .sum();
                0.15 + 0.85 * incoming
            })
            .collect();
        let delta: f64 = next.iter().zip(&rank).map(|(a, b)| (a - b).abs()).sum();
        rank = next;
        if delta < 1e-6 {
            break;
        }
    }
    // A sentence repeating the text's most frequent words also stands for it.
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for w in words.iter().flatten() {
        *freq.entry(w.as_str()).or_default() += 1;
    }
    rank.iter()
        .zip(words)
        .map(|(r, w)| {
            let common = w.iter().filter(|x| freq[x.as_str()] > 1).count() as f64;
            r * (1.0 + common.sqrt() / 4.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Vec<String> {
        sentences(text).0.into_iter().map(|s| s.text).collect()
    }

    #[test]
    fn splits_sentences_but_not_abbreviations_decimals_or_urls() {
        let got = texts("Dr. Smith paid 3.5 dollars, e.g. for coffee. See https://example.com/a.b for more! Then J. R. Tolkien wrote. \"Yes,\" he said.");
        assert_eq!(
            got,
            [
                "Dr. Smith paid 3.5 dollars, e.g. for coffee.",
                "See https://example.com/a.b for more!",
                "Then J. R. Tolkien wrote.",
                "\"Yes,\" he said.",
            ]
        );
    }

    #[test]
    fn skips_headings_code_and_boilerplate_and_marks_sections() {
        let (got, _) = sentences(
            "# Install\nRun the installer first.\nIt takes a minute.\n\n```\ncargo build. Then run.\n```\n\nUsage\nOpen the app from the menu.\n\n© 2026 Example. All rights reserved.",
        );
        let text: Vec<&str> = got.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(
            text,
            [
                "Run the installer first.",
                "It takes a minute.",
                "Open the app from the menu."
            ]
        );
        let leads: Vec<bool> = got.iter().map(|s| s.leads_section).collect();
        assert_eq!(leads, [true, false, true]);
    }

    #[test]
    fn wrapped_lines_are_not_headings() {
        assert_eq!(
            texts("Notes\nThe release went out on Friday\nand nobody noticed the bug.\nWe fixed it Monday."),
            [
                "The release went out on Friday and nobody noticed the bug.",
                "We fixed it Monday."
            ]
        );
    }

    #[test]
    fn reads_markdown_and_html_as_plain_text() {
        assert_eq!(
            texts("<p align=\"center\"> <img src=\"a.png\"> </p>\n\n![Logo](logo.png)\n\n| a | b |\n|---|---|\n\n> See **the [guide](https://x.y/z)** and run `make`.\n"),
            ["See the guide and run make."]
        );
    }

    #[test]
    fn bullets_become_sentences() {
        assert_eq!(
            texts("Steps:\n- Plug in the headset\n- Pick it in Settings.\n1) Press the Hotkey"),
            [
                "Steps:",
                "Plug in the headset.",
                "Pick it in Settings.",
                "Press the Hotkey."
            ]
        );
    }

    #[test]
    fn drops_repeated_sentences() {
        assert_eq!(
            texts("The battery lasts ten hours on a charge. The battery lasts ten hours on one charge."),
            ["The battery lasts ten hours on a charge."]
        );
    }

    #[test]
    fn short_selection_is_read_as_written() {
        assert_eq!(
            quick("One. Two sentences here. And three.", Length::Short),
            Err(Unsummarized::Short)
        );
        assert_eq!(quick("A. B c d. E f. G h.", Length::Short), Err(Unsummarized::Short));
    }

    #[test]
    fn lines_without_sentences_are_not_called_short() {
        let chat: Vec<String> = (0..30).map(|i| format!("Alice Message number {i}")).collect();
        assert_eq!(quick(&chat.join("\n"), Length::Short), Err(Unsummarized::NoProse));
    }

    #[test]
    fn a_very_long_text_ranks_a_spread_of_its_sentences() {
        let text: String = (0..3000)
            .map(|i| format!("Sentence {i} talks about topic{} and topic{} today. ", i % 97, i % 89))
            .collect();
        let started = std::time::Instant::now();
        let s = quick(&text, Length::Longer).unwrap();
        assert!(s.of > 2500, "{}", s.of);
        assert_eq!(s.kept, 20);
        assert!(started.elapsed().as_millis() < 2000, "{:?}", started.elapsed());
    }

    const ARTICLE: &str = "Solar panels turn sunlight into electricity using photovoltaic cells. \
        The cells are made of silicon, which releases electrons when light hits it. \
        My neighbour painted his fence blue last spring. \
        This happens even on cloudy days, though output drops. \
        Most home solar panels produce electricity for twenty five years or more. \
        Installing solar panels can cut a household's electricity bill by half. \
        The weather was pleasant during the installation. \
        Batteries store electricity from the panels for use at night. \
        Without batteries, panels send spare electricity back to the grid. \
        Some people like the look of them on the roof. \
        Prices for solar panels have fallen sharply over the last decade.";

    #[test]
    fn keeps_central_sentences_in_order() {
        let s = quick(ARTICLE, Length::Short).unwrap();
        assert_eq!((s.kept, s.of), (3, 11));
        assert!(s.text.starts_with("Solar panels turn sunlight"), "{}", s.text);
        assert!(!s.text.contains("fence"), "{}", s.text);
        assert!(!s.text.contains("weather"), "{}", s.text);
        assert!(!s.text.contains("This happens"), "{}", s.text);
        let positions: Vec<usize> = s
            .text
            .split(". ")
            .map(|p| ARTICLE.find(p.trim_end_matches('.')).unwrap())
            .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{}", s.text);
    }

    fn streamed(pieces: &[&str]) -> Vec<String> {
        let mut stream = SentenceStream::default();
        let mut out: Vec<String> = pieces.iter().flat_map(|p| stream.push(p)).collect();
        out.extend(stream.finish());
        out
    }

    #[test]
    fn streamed_sentences_end_only_when_the_next_begins() {
        assert_eq!(
            streamed(&[
                "It costs 3",
                ".",
                "5 dollars, e",
                ".g",
                ". for tea",
                ".  \n",
                "Then ",
                "it rains",
                "."
            ]),
            ["It costs 3.5 dollars, e.g. for tea.", "Then it rains."]
        );
        // Each sentence is handed on as soon as the next one starts.
        let mut stream = SentenceStream::default();
        assert!(stream.push("Bees make honey.").is_empty());
        assert_eq!(stream.push(" They"), ["Bees make honey."]);
        assert_eq!(stream.finish().as_deref(), Some("They"));
    }

    #[test]
    fn tidies_model_sentences_for_speech() {
        assert_eq!(tidy("Here is a summary:"), None);
        assert_eq!(tidy("Sure, here it is."), None);
        assert_eq!(
            tidy("**Auroras** are lights in the `sky`.  "),
            Some("Auroras are lights in the sky.".into())
        );
        assert_eq!(
            tidy("- \"Bees pollinate crops.\""),
            Some("Bees pollinate crops.".into())
        );
        assert_eq!(tidy(" ... "), None);
        assert_eq!(tidy("Zoë’s café opens at 9."), Some("Zoë’s café opens at 9.".into()));
    }

    #[test]
    fn longer_keeps_a_fifth() {
        let long = ARTICLE.to_string()
            + " "
            + &ARTICLE
                .replace("solar", "wind")
                .replace("Solar", "Wind")
                .replace("sunlight", "wind");
        let s = quick(&long, Length::Longer).unwrap();
        assert_eq!(s.kept, (s.of / 5).clamp(4, 20));
    }
}
