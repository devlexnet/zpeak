//! Cleanup's passes that write what was said the way it was meant: corrections said aloud ("at 3,
//! no wait, 4", "scratch that"), spoken line breaks and numbered lists, and the writing style of
//! the app it is typed into. English only, as the words they listen for are English.

use serde::{Deserialize, Serialize};

use crate::cleanup::Token;

// ── Corrections said aloud ───────────────────────────────────────────────

/// Takes back what came before it in the same sentence, or the sentence before.
/// "Delete that" is left out: it is also a sentence people dictate.
const SCRATCH: &[&[&str]] = &[&["scratch", "that"], &["strike", "that"]];

/// Swaps what came before for what comes after, when both are the same kind of thing.
/// Longest first, so "no wait" is found before "no".
const TAKE_BACK: &[&[&str]] = &[
    &["no", "wait"],
    &["wait", "no"],
    &["no", "sorry"],
    &["sorry", "no"],
    &["or", "rather"],
    &["i", "mean"],
    &["sorry"],
    &["actually"],
    &["no"],
];

/// How far back a taken-back word may be, in words.
const LOOK_BACK: usize = 8;

const NUMBER_WORDS: &[&str] = &[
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
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "half",
    "noon",
    "midnight",
];
const DAYS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "today",
    "tomorrow",
    "tonight",
    "yesterday",
];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Number,
    Day,
    Month,
}

/// What kind of thing a word names, for the kinds a correction swaps.
fn kind(key: &str) -> Option<Kind> {
    if key.starts_with(|c: char| c.is_ascii_digit()) || NUMBER_WORDS.contains(&key) {
        Some(Kind::Number)
    } else if DAYS.contains(&key) {
        Some(Kind::Day)
    } else if MONTHS.contains(&key) && key != "may" && key != "march" {
        // "may" and "march" are verbs far more often.
        Some(Kind::Month)
    } else {
        None
    }
}

/// Whether `phrase` is said at `i`, its words not split by a sentence end.
fn said_at(tokens: &[Token], i: usize, phrase: &[&str]) -> bool {
    i + phrase.len() <= tokens.len()
        && phrase.iter().enumerate().all(|(n, w)| {
            let t = &tokens[i + n];
            t.key() == *w && (n + 1 == phrase.len() || !t.ends_sentence())
        })
}

/// Where the sentence holding `i` starts.
fn sentence_start(tokens: &[Token], i: usize) -> usize {
    (0..i)
        .rev()
        .find(|&j| tokens[j].ends_sentence() || tokens[j].brk)
        .map_or(0, |j| j + 1)
}

/// What corrections said aloud left: the tokens, the words taken back, and whether "scratch that"
/// came first, taking back what was typed before this text.
pub(crate) struct Corrected {
    pub tokens: Vec<Token>,
    pub dropped: Vec<String>,
    pub scratch_previous: bool,
}

/// Carries out corrections said aloud:
/// - "Meet at 3, no wait, 4" → "Meet at 4"; "at 3 on Tuesday, sorry, 4" → "at 4 on Tuesday";
///   "we need 2, actually 3 servers" → "we need 3 servers". Only a number, day or month is
///   swapped, and only for one of the same kind before it in the sentence, so "I mean it" and
///   "it actually works" stay as said.
/// - "… five. Scratch that. I'll come at six." drops the sentence before; mid-sentence it drops
///   the sentence so far. Said first, it asks for what was typed before to be taken back.
pub(crate) fn corrections(mut tokens: Vec<Token>) -> Corrected {
    let mut dropped = Vec::new();
    let mut scratch_previous = false;
    let mut i = 0;
    'next: while i < tokens.len() {
        for phrase in SCRATCH {
            // Said as its own words ("scratch that." / "scratch that,"), not "scratch that itch".
            let last = i + phrase.len();
            if !said_at(&tokens, i, phrase) || !(last == tokens.len() || !tokens[last - 1].trail.is_empty()) {
                continue;
            }
            let start = sentence_start(&tokens, i);
            let from = if start < i {
                start
            } else if start > 0 {
                sentence_start(&tokens, start - 1)
            } else {
                scratch_previous = true;
                start
            };
            if from < i {
                dropped.push(words(&tokens[from..i]));
            }
            tokens.drain(from..last);
            i = from;
            continue 'next;
        }
        for phrase in TAKE_BACK {
            if !said_at(&tokens, i, phrase) {
                continue;
            }
            let start = sentence_start(&tokens, i);
            let j = i + phrase.len();
            // A one-word marker ("no", "sorry") counts only set off by a comma.
            let set_off =
                phrase.len() > 1 || i > 0 && tokens[i - 1].trail.contains(',') || tokens[j - 1].trail.contains(',');
            if start == i || j >= tokens.len() || !set_off || tokens[j - 1].ends_sentence() {
                continue;
            }
            let Some(k) = kind(&tokens[j].key()) else { continue };
            let Some(f) = (start.max(i.saturating_sub(LOOK_BACK))..i)
                .rev()
                .find(|&f| kind(&tokens[f].key()) == Some(k))
            else {
                continue;
            };
            // The correction runs to the end of its sentence.
            let end = (j..tokens.len())
                .find(|&e| tokens[e].ends_sentence())
                .map_or(tokens.len(), |e| e + 1);
            if end - j == 1 && f + 1 < i {
                // One word for one word, keeping what was said between: "at 4 on Tuesday".
                dropped.push(words(&tokens[f..f + 1]));
                let mut swap = tokens[j].clone();
                let ending = std::mem::replace(&mut swap.trail, tokens[f].trail.clone());
                tokens[f] = swap;
                tokens[i - 1].trail = ending;
                tokens.drain(i..end);
            } else {
                dropped.push(words(&tokens[f..i]));
                tokens.drain(f..j);
            }
            i = f;
            continue 'next;
        }
        i += 1;
    }
    Corrected {
        tokens,
        dropped,
        scratch_previous,
    }
}

fn words(tokens: &[Token]) -> String {
    tokens
        .iter()
        .map(|t| format!("{}{}{}", t.lead, t.word, t.trail))
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches([',', ' '])
        .to_owned()
}

// ── Line breaks and lists ────────────────────────────────────────────────

/// "New line" and "new paragraph" said as their own words ("Thanks, new paragraph. Anna") become
/// line breaks; "a new line of shoes" stays.
pub(crate) fn breaks(mut tokens: Vec<Token>) -> Vec<Token> {
    let mut i = 0;
    while i + 1 < tokens.len() {
        let second = tokens[i + 1].key();
        let alone_before =
            i == 0 || tokens[i - 1].ends_sentence() || tokens[i - 1].trail.contains(',') || tokens[i - 1].brk;
        let alone_after = i + 2 == tokens.len() || !tokens[i + 1].trail.is_empty();
        if tokens[i].key() == "new" && matches!(second.as_str(), "line" | "paragraph") && alone_before && alone_after {
            let lead = if second == "line" { "\n" } else { "\n\n" };
            tokens.splice(i..i + 2, [Token::brk(lead)]);
        }
        i += 1;
    }
    tokens
}

const ORDINALS: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
];
const ORDINALS_LY: &[&str] = &["firstly", "secondly", "thirdly", "fourthly", "fifthly"];
const CARDINALS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

/// The list number a sentence starting at `i` gives ("First," "Secondly," "Number three"), and
/// how many words say it.
fn ordinal_at(tokens: &[Token], i: usize) -> Option<(usize, usize)> {
    let key = tokens.get(i)?.key();
    let position = |list: &[&str], key: &str| list.iter().position(|w| *w == key).map(|p| p + 1);
    if let Some(n) = position(ORDINALS, &key).or_else(|| position(ORDINALS_LY, &key)) {
        // "First of all" opens a sentence, not a list.
        let of = tokens.get(i + 1).is_some_and(|t| t.key() == "of") && tokens[i].trail.is_empty();
        return (!of).then_some((n, 1));
    }
    if key == "number" && tokens[i].trail.is_empty() {
        let next = tokens.get(i + 1)?.key();
        let n = position(CARDINALS, &next).or_else(|| next.parse().ok().filter(|n| (1..=10).contains(n)))?;
        return Some((n, 2));
    }
    None
}

/// Numbers a list said aloud: three or more sentences opened by "First", "Second", "Third" (or
/// "Number one", …) in order become "1. …" lines. `next` is the number a list typed before this
/// text expects next (0 for none), so a list said across pauses carries on; returns the number
/// this text's list expects next.
pub(crate) fn lists(mut tokens: Vec<Token>, next: usize) -> (Vec<Token>, usize) {
    let starts: Vec<usize> = (0..tokens.len())
        .filter(|&i| i == 0 || tokens[i - 1].ends_sentence() || tokens[i - 1].brk)
        .collect();
    let said: Vec<(usize, usize, usize)> = starts
        .iter()
        .filter_map(|&s| ordinal_at(&tokens, s).map(|(n, len)| (s, n, len)))
        .collect();
    // The run of items numbered on from the first: 1, 2, 3… or, at the very start, `next`, …
    let mut run: Vec<(usize, usize, usize)> = Vec::new();
    let mut runs = Vec::new();
    for &(s, n, len) in &said {
        let follows = run.last().is_some_and(|&(_, m, _)| n == m + 1);
        if !follows {
            if run.len() >= 3
                || run
                    .first()
                    .is_some_and(|&(s0, n0, _)| s0 == 0 && next > 1 && n0 == next)
            {
                runs.push(std::mem::take(&mut run));
            }
            run.clear();
            if n != 1 && !(s == 0 && n == next && next > 1) {
                continue;
            }
        }
        run.push((s, n, len));
    }
    let continues = run
        .first()
        .is_some_and(|&(s0, n0, _)| s0 == 0 && next > 1 && n0 == next);
    let open = run.len() >= 3 || continues;
    let mut expects = if said.is_empty() { next } else { 0 };
    if open {
        expects = run.last().map_or(0, |&(_, n, _)| n + 1);
        runs.push(run);
    }
    // From the back, so earlier positions stay right.
    for &(s, n, len) in runs.iter().flatten().rev() {
        let lead = if s == 0 && n == 1 {
            format!("{n}. ")
        } else {
            format!("\n{n}. ")
        };
        tokens.splice(s..s + len, [Token::brk(&lead)]);
    }
    (tokens, expects)
}

// ── Writing style per app ────────────────────────────────────────────────

/// How formally Dictation writes in a group of apps (Settings → Dictation → Writing style).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Capitals and full stops as said.
    #[default]
    Formal,
    /// No full stop at the very end, as in a chat message.
    Casual,
    /// Also no capital letter starting a sentence, except for "I" and names.
    VeryCasual,
}

/// The style for each group of apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Styles {
    pub messages: Style,
    pub mail: Style,
    pub terminals: Style,
    pub other: Style,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            messages: Style::Casual,
            mail: Style::Formal,
            terminals: Style::Formal,
            other: Style::Formal,
        }
    }
}

const MESSAGES: &[&str] = &[
    "com.tinyspeck.slackmacgap",
    "com.apple.MobileSMS",
    "com.hnc.Discord",
    "net.whatsapp.WhatsApp",
    "desktop.WhatsApp",
    "ru.keepcoder.Telegram",
    "com.tdesktop.Telegram",
    "org.whispersystems.signal-desktop",
    "com.microsoft.teams2",
    "com.microsoft.teams",
    "com.facebook.archon",
    "com.facebook.archon.developerID",
];
const MAIL: &[&str] = &[
    "com.apple.mail",
    "com.microsoft.Outlook",
    "com.readdle.smartemail-Mac",
    "com.superhuman.electron",
    "com.mimestream.Mimestream",
    "it.bloop.airmail2",
    "com.freron.MailMate",
];
const TERMINALS: &[&str] = &[
    "com.mitchellh.ghostty",
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "dev.warp.Warp-Stable",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
];

impl Styles {
    /// The style for the app with this bundle id.
    pub fn for_app(&self, bundle: &str) -> Style {
        if MESSAGES.contains(&bundle) {
            self.messages
        } else if MAIL.contains(&bundle) {
            self.mail
        } else if TERMINALS.contains(&bundle) {
            self.terminals
        } else {
            self.other
        }
    }
}

/// Writes `text` in `style`. `ends` says whether it ends the Dictation: only then does Casual
/// drop the full stop. A word that isn't an ordinary English word (`is_word`) keeps its capital,
/// as it is likely a name.
pub(crate) fn style(text: &str, style: Style, ends: bool, is_word: &dyn Fn(&str) -> bool) -> String {
    let mut out = text.to_owned();
    if style == Style::VeryCasual {
        let mut lowered = String::with_capacity(out.len());
        let mut start = true;
        for piece in out.split_inclusive([' ', '\n']) {
            let word = piece.trim_end();
            let key: String = word
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase();
            let first_upper = word.chars().next().is_some_and(char::is_uppercase);
            let all_caps = word.chars().filter(|c| c.is_alphabetic()).count() > 1
                && word.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase);
            let i_form = key == "i" || word.starts_with("I'") || word.starts_with("I’");
            if start && first_upper && !all_caps && !i_form && is_word(&key) {
                let mut chars = piece.chars();
                if let Some(c) = chars.next() {
                    lowered.extend(c.to_lowercase());
                    lowered.push_str(chars.as_str());
                }
            } else {
                lowered.push_str(piece);
            }
            if !word.is_empty() {
                start = word.ends_with(['.', '?', '!']) || piece.ends_with('\n');
            } else if piece.ends_with('\n') {
                start = true;
            }
        }
        out = lowered;
    }
    if ends && style != Style::Formal && out.ends_with('.') && !out.ends_with("..") {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::{clean_ctx, Ctx};

    fn said(raw: &str) -> String {
        clean_ctx(
            raw,
            &Ctx {
                is_word: &|_| false,
                ..Ctx::default()
            },
        )
        .text
    }

    fn english(word: &str) -> bool {
        ["sounds", "good", "okay", "see", "you", "there", "is", "it", "done"].contains(&word)
    }

    fn styled(raw: &str, style: Style) -> String {
        clean_ctx(
            raw,
            &Ctx {
                style,
                is_word: &english,
                ..Ctx::default()
            },
        )
        .text
    }

    #[test]
    fn a_correction_said_aloud_swaps_the_number_day_or_month() {
        assert_eq!(said("Meet at 3, no wait, 4."), "Meet at 4.");
        assert_eq!(said("Meet at 3 on Tuesday, sorry, 4."), "Meet at 4 on Tuesday.");
        assert_eq!(said("We need 2, actually 3 servers."), "We need 3 servers.");
        assert_eq!(said("I have two kids, no, three kids."), "I have three kids.");
        assert_eq!(said("Let's do Monday, no wait, Friday."), "Let's do Friday.");
    }

    #[test]
    fn words_that_only_sound_like_a_correction_stay() {
        for s in [
            "No, wait for me.",
            "I mean it.",
            "It actually works.",
            "Sorry, 2 people couldn't come.",
            "I've got 2 dogs, no cats.",
            "We may march on Monday, no doubt.",
            "First of all, I need 3, I mean, at least.",
        ] {
            assert_eq!(said(s), s, "{s}");
        }
    }

    #[test]
    fn scratch_that_takes_back_the_sentence_before() {
        assert_eq!(
            said("I'll come at five. Scratch that. I'll come at six."),
            "I'll come at six."
        );
        assert_eq!(
            said("Let's meet Monday, scratch that, let's meet Friday."),
            "Let's meet Friday."
        );
        assert_eq!(said("I scratch that itch daily."), "I scratch that itch daily.");
        let first = clean_ctx(
            "Scratch that. Hello there.",
            &Ctx {
                is_word: &|_| false,
                ..Ctx::default()
            },
        );
        assert!(first.scratch_previous);
        assert_eq!(first.text, "Hello there.");
    }

    #[test]
    fn new_line_and_new_paragraph_said_alone_break_the_line() {
        assert_eq!(
            said("Hi Anna, new line, thanks for the notes."),
            "Hi Anna,\nThanks for the notes."
        );
        assert_eq!(
            said("See you soon. New paragraph. Best, Erik."),
            "See you soon.\n\nBest, Erik."
        );
        assert_eq!(
            said("We launched a new line of shoes."),
            "We launched a new line of shoes."
        );
    }

    #[test]
    fn three_ordinals_in_a_row_make_a_numbered_list() {
        assert_eq!(
            said("Here's the plan. First, test it. Second, merge it. Third, release it."),
            "Here's the plan.\n1. Test it.\n2. Merge it.\n3. Release it."
        );
        assert_eq!(said("First, buy milk. Second, bake."), "First, buy milk. Second, bake.");
        assert_eq!(said("First of all, thanks."), "First of all, thanks.");
        let (_, next) = lists_of("First, a. Second, b. Third, c.", 0);
        assert_eq!(next, 4);
        let (text, next) = lists_of("Fourth, d.", 4);
        assert_eq!((text.as_str(), next), ("\n4. D.", 5));
        let (text, next) = lists_of("Fourth, d.", 0);
        assert_eq!((text.as_str(), next), ("Fourth, d.", 0));
    }

    fn lists_of(raw: &str, next: usize) -> (String, usize) {
        let out = clean_ctx(
            raw,
            &Ctx {
                list_next: next,
                is_word: &|_| false,
                ..Ctx::default()
            },
        );
        (out.text, out.list_next)
    }

    #[test]
    fn writing_style_drops_the_last_full_stop_and_capitals_as_chosen() {
        assert_eq!(
            styled("Sounds good. See you there.", Style::Formal),
            "Sounds good. See you there."
        );
        assert_eq!(
            styled("Sounds good. See you there.", Style::Casual),
            "Sounds good. See you there"
        );
        assert_eq!(styled("Is it done?", Style::Casual), "Is it done?");
        assert_eq!(
            styled("Sounds good. I'll ask Anna. Okay.", Style::VeryCasual),
            "sounds good. I'll ask Anna. okay"
        );
        // Typed while talking, more follows: the full stop stays.
        let live = clean_ctx(
            "Sounds good.",
            &Ctx {
                style: Style::Casual,
                ends: false,
                is_word: &english,
                ..Ctx::default()
            },
        );
        assert_eq!(live.text, "Sounds good.");
    }

    #[test]
    fn apps_fall_in_their_group() {
        let s = Styles::default();
        assert_eq!(s.for_app("com.tinyspeck.slackmacgap"), Style::Casual);
        assert_eq!(s.for_app("com.mitchellh.ghostty"), Style::Formal);
        assert_eq!(s.for_app("com.apple.mail"), Style::Formal);
    }
}
