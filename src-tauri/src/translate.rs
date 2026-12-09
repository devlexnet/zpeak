//! Translate (SPEC → Skills, ADR 0008): Firefox's translation models run by fxtranslate. Every
//! model translates to or from English, so Spanish to French goes through English. Each
//! language downloads once, both directions in one archive from Zpeak's own release.

use std::collections::hash_map::{Entry, HashMap};
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use fxtranslate::engine::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::download::Archive;
use crate::models;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Es,
    Fr,
    It,
    Pt,
}

/// The languages besides English, in Settings' order.
pub const OTHERS: [Language; 4] = [Language::Es, Language::Fr, Language::It, Language::Pt];

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Es => "es",
            Language::Fr => "fr",
            Language::It => "it",
            Language::Pt => "pt",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Es => "Spanish",
            Language::Fr => "French",
            Language::It => "Italian",
            Language::Pt => "Portuguese",
        }
    }

    /// "Spanish", "spanish", "español" → Spanish.
    pub fn named(word: &str) -> Option<Language> {
        let w = word.trim().to_lowercase();
        [Language::En, Language::Es, Language::Fr, Language::It, Language::Pt]
            .into_iter()
            .find(|l| {
                let (own, short): (&[&str], &str) = match l {
                    Language::En => (&["english", "inglés", "anglais", "inglese", "inglês"], "en"),
                    Language::Es => (
                        &["spanish", "español", "espagnol", "spagnolo", "espanhol", "castellano"],
                        "es",
                    ),
                    Language::Fr => (&["french", "français", "francés", "francese", "francês"], "fr"),
                    Language::It => (&["italian", "italiano", "italien"], "it"),
                    Language::Pt => (
                        &["portuguese", "português", "portugués", "portugais", "portoghese"],
                        "pt",
                    ),
                };
                own.contains(&w.as_str()) || w == short
            })
    }

    /// The archive holding this language's two models; English has none.
    pub fn archive(self) -> Option<&'static Archive> {
        match self {
            Language::En => None,
            Language::Es => Some(&ES),
            Language::Fr => Some(&FR),
            Language::It => Some(&IT),
            Language::Pt => Some(&PT),
        }
    }
}

macro_rules! archive {
    ($name:ident, $lang:literal, $label:literal, $sha:literal, $size:literal) => {
        pub const $name: Archive = Archive {
            name: concat!("Firefox translation models, English and ", $label),
            url: concat!(
                "https://github.com/devlexnet/zpeak-models/releases/download/translate-models-v1/zpeak-translate-",
                $lang,
                "-v1.tar.bz2"
            ),
            sha256: $sha,
            size: $size,
            dir: concat!("translate-", $lang),
            needs: 200_000_000,
            file: None,
            unused: &[],
        };
    };
}

// Built by tools/translate/package.py from Mozilla's Remote Settings (versions in SOURCE.json).
archive!(
    ES,
    "es",
    "Spanish",
    "959796d69118bc210f32bf29fb13ec250607576c7f5c16a9acde14498f25bed6",
    48_352_513
);
archive!(
    FR,
    "fr",
    "French",
    "6e65d33d4dc045198075284a4c2d48f0d2fcdb34775e4e3fb2acb18afb073a87",
    48_667_024
);
archive!(
    IT,
    "it",
    "Italian",
    "eebd16e58259a1884b21f8edb38922e0ffebd4ab176b000782c58254e552d5c2",
    49_795_750
);
archive!(
    PT,
    "pt",
    "Portuguese",
    "066d68b227cfdd3ff68c13d4489d168dd3b2ff9c649ad8a3f9697052fa318050",
    48_344_934
);

pub fn installed(app: &AppHandle, language: Language) -> bool {
    match language.archive() {
        None => true,
        Some(archive) => models::locate(app, archive.dir).is_some(),
    }
}

/// The detected language of `text`, if it is one Translate knows and the guess is reliable.
pub fn detect(text: &str) -> Option<Language> {
    use whatlang::Lang;
    let options = whatlang::Detector::with_allowlist(vec![Lang::Eng, Lang::Spa, Lang::Fra, Lang::Ita, Lang::Por]);
    let info = options.detect(text)?;
    // Short text gives weak guesses; a few words are still worth trying.
    if !info.is_reliable() && info.confidence() < 0.5 {
        return None;
    }
    Some(match info.lang() {
        Lang::Eng => Language::En,
        Lang::Spa => Language::Es,
        Lang::Fra => Language::Fr,
        Lang::Ita => Language::It,
        Lang::Por => Language::Pt,
        _ => return None,
    })
}

/// Like [`detect`], but a language other than English only when the guess is sure: for Read
/// Aloud, where a wrong guess reads English aloud with another language's rules ("Our café opens
/// at nine" came out French at 0.86).
pub fn detect_surely(text: &str) -> Option<Language> {
    use whatlang::Lang;
    let options = whatlang::Detector::with_allowlist(vec![Lang::Eng, Lang::Spa, Lang::Fra, Lang::Ita, Lang::Por]);
    let info = options.detect(text)?;
    if info.lang() != Lang::Eng && !info.is_reliable() && info.confidence() < 0.9 {
        return Some(Language::En);
    }
    detect(text)
}

/// Unused models are dropped after this long, like the other models (ADR 0003).
const UNLOAD_AFTER: Duration = Duration::from_secs(600);

struct Job {
    dir: PathBuf,
    pair: (Language, Language),
    text: String,
    reply: mpsc::Sender<Result<String, String>>,
}

/// Translate's worker thread. fxtranslate's engine is single-threaded (it isn't `Send`), so
/// one thread owns the loaded models, one per direction, and drops each after
/// `UNLOAD_AFTER` unused.
pub struct Translators {
    jobs: Mutex<mpsc::Sender<Job>>,
}

impl Default for Translators {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("translate".into())
            .spawn(move || work(rx))
            .expect("start the Translate thread");
        Self { jobs: Mutex::new(tx) }
    }
}

fn work(jobs: mpsc::Receiver<Job>) {
    let mut loaded: HashMap<(Language, Language), (Engine, Instant)> = HashMap::new();
    loop {
        match jobs.recv_timeout(Duration::from_secs(60)) {
            Ok(job) => {
                let result = match loaded.entry(job.pair) {
                    Entry::Occupied(e) => Ok(e.into_mut()),
                    Entry::Vacant(e) => {
                        let started = Instant::now();
                        let vocab = job.dir.join("vocab.spm");
                        Engine::load_mmapped(job.dir.join("model.bin"), &vocab, &vocab)
                            .map(|engine| {
                                log::info!("translation model loaded in {} ms", started.elapsed().as_millis());
                                e.insert((engine, Instant::now()))
                            })
                            .map_err(|err| format!("could not load the translation model: {err}"))
                    }
                }
                .map(|(engine, used)| {
                    *used = Instant::now();
                    unbyte(&engine.translate_long(&job.text))
                });
                let _ = job.reply.send(result);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        loaded.retain(|_, (_, used)| used.elapsed() < UNLOAD_AFTER);
    }
}

impl Translators {
    fn run(&self, dir: PathBuf, pair: (Language, Language), text: &str) -> Result<String, String> {
        let (reply, answer) = mpsc::channel();
        self.jobs
            .lock()
            .unwrap()
            .send(Job {
                dir,
                pair,
                text: text.to_string(),
                reply,
            })
            .map_err(|_| "the Translate thread stopped".to_string())?;
        answer.recv().map_err(|_| "the Translate thread stopped".to_string())?
    }
}

/// Why a translation didn't happen. Never quotes the text.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The models for this language aren't downloaded.
    Missing(Language),
    Other(String),
}

/// Translates `text` from `from` into `to`, through English when neither is English.
pub fn translate(app: &AppHandle, text: &str, from: Language, to: Language) -> Result<String, Failure> {
    translate_with(
        &app.state::<Translators>(),
        |dir| models::locate(app, dir),
        text,
        from,
        to,
    )
}

/// `translate` with the model folder lookup passed in (`models::locate` in the app).
pub fn translate_with(
    translators: &Translators,
    locate: impl Fn(&str) -> Option<PathBuf>,
    text: &str,
    from: Language,
    to: Language,
) -> Result<String, Failure> {
    if from == to {
        return Ok(text.to_string());
    }
    let step = |text: &str, a: Language, b: Language| -> Result<String, Failure> {
        let other = if a == Language::En { b } else { a };
        let archive = other.archive().ok_or(Failure::Missing(other))?;
        let root = locate(archive.dir).ok_or(Failure::Missing(other))?;
        let dir = root.join(archive.dir).join(format!("{}-{}", a.code(), b.code()));
        translators.run(dir, (a, b), text).map_err(Failure::Other)
    };
    // Both languages are checked first, so a pivot never half-runs.
    for l in [from, to] {
        if let Some(archive) = l.archive() {
            locate(archive.dir).ok_or(Failure::Missing(l))?;
        }
    }
    if from == Language::En || to == Language::En {
        step(text, from, to)
    } else {
        step(&step(text, from, Language::En)?, Language::En, to)
    }
}

/// "translate to Spanish: see you on Friday" → (Spanish, "see you on Friday"), for the
/// words after the Wake Word. "into" and "in" work too; the colon is optional.
pub fn once(instruction: &str) -> Option<(Language, &str)> {
    let trimmed = instruction.trim_start_matches(|c: char| !c.is_alphanumeric());
    let lower = trimmed.to_lowercase();
    let after = ["translate to ", "translate into ", "translate in "]
        .iter()
        .find(|p| lower.starts_with(*p))?
        .len();
    // Lowercasing can change byte lengths only outside ASCII; the prefixes are ASCII.
    let rest = &trimmed[after..];
    let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
    let language = Language::named(&rest[..end])?;
    let said = rest[end..].trim_start_matches(|c: char| !c.is_alphanumeric());
    Some((language, said))
}

/// Turns SentencePiece byte pieces that fxtranslate 0.5.0 leaves in its output ("HEAD<0x7E>3")
/// back into the characters they encode ("HEAD~3"); invalid sequences are left as they are.
pub fn unbyte(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<0x") {
        out.push_str(&rest[..start]);
        let mut bytes = Vec::new();
        let mut tail = &rest[start..];
        while let Some(b) = tail
            .strip_prefix("<0x")
            .filter(|t| t.len() >= 3 && t.as_bytes()[2] == b'>')
            .and_then(|t| u8::from_str_radix(&t[..2], 16).ok())
        {
            bytes.push(b);
            tail = &tail[6..];
        }
        match (bytes.is_empty(), String::from_utf8(bytes)) {
            (false, Ok(s)) => {
                out.push_str(&s);
                rest = tail;
            }
            _ => {
                out.push_str("<0x");
                rest = &rest[start + 3..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_pieces_become_characters() {
        assert_eq!(unbyte("git rebase -i HEAD<0x7E>3"), "git rebase -i HEAD~3");
        assert_eq!(unbyte("caf<0xC3><0xA9> y <0xF0><0x9F><0x99><0x82>"), "café y 🙂");
        assert_eq!(unbyte("no pieces"), "no pieces");
        // A broken sequence is kept as written rather than dropped.
        assert_eq!(unbyte("half <0xC3> done"), "half <0xC3> done");
        assert_eq!(unbyte("<0xZZ> and <0x"), "<0xZZ> and <0x");
    }

    #[test]
    fn translate_once() {
        assert_eq!(
            once("translate to Spanish: see you on Friday."),
            Some((Language::Es, "see you on Friday."))
        );
        assert_eq!(
            once(", Translate into French. Good morning"),
            Some((Language::Fr, "Good morning"))
        );
        assert_eq!(once("translate to Klingon: hello"), None);
        assert_eq!(once("open Safari"), None);
        assert_eq!(once("translate to Italian"), Some((Language::It, "")));
    }

    #[test]
    fn languages_by_name() {
        assert_eq!(Language::named("Spanish"), Some(Language::Es));
        assert_eq!(Language::named("français"), Some(Language::Fr));
        assert_eq!(Language::named(" Portuguese "), Some(Language::Pt));
        assert_eq!(Language::named("German"), None);
    }

    #[test]
    fn detects_the_four_languages_and_english() {
        assert_eq!(
            detect("The meeting has been moved to Thursday afternoon."),
            Some(Language::En)
        );
        assert_eq!(
            detect("La reunión se ha trasladado al jueves por la tarde."),
            Some(Language::Es)
        );
        assert_eq!(
            detect("La réunion a été déplacée à jeudi après-midi."),
            Some(Language::Fr)
        );
        assert_eq!(
            detect("La riunione è stata spostata a giovedì pomeriggio."),
            Some(Language::It)
        );
        assert_eq!(
            detect("A reunião foi transferida para quinta-feira à tarde."),
            Some(Language::Pt)
        );
    }
}

#[cfg(test)]
mod detect_tests {
    use super::{detect_surely, Language};

    /// Short English, as people mark it: Read Aloud must not switch to another language's Voice.
    const ENGLISH: &[&str] = &[
        "Press the button to continue.",
        "The build failed on main again today.",
        "Marie and Antoine will join the call later.",
        "Run cargo test before you push the branch.",
        "Pizza, pasta and gelato for dinner tonight.",
        "The restaurant menu is in the attached file.",
        "Please review the pull request when possible.",
        "Our café opens at nine on Saturdays.",
        "Install the package with pnpm install.",
        "The meeting moved to Tuesday afternoon.",
        "Giovanni sent the invoice to Paris yesterday.",
        "Set the volume to fifty percent.",
        "This function returns an optional value.",
        "Bonjour is how you say hello in French.",
        "Our team uses Rust, TypeScript and Tauri.",
        "Merge the main branch into your feature branch.",
        "La Scala is an opera house in Milan.",
        "The deadline is the end of the month.",
        "Click Settings, then choose a different voice.",
        "We visited Lyon, Torino and Genova last summer.",
        "The quick brown fox jumps over the lazy dog.",
        "Grazie for the tip about the espresso machine.",
        "Download the model before you start dictation.",
        "Restart the computer and try the update again.",
        "Coffee with croissants at the airport lounge.",
        "Open the terminal and type the command.",
        "Her résumé lists experience in finance and design.",
        "The concert in Verona sold out within an hour.",
        "Turn on dark mode in the system settings.",
        "Send me the notes from the standup meeting.",
    ];

    #[test]
    fn plain_foreign_sentences_are_still_recognised() {
        assert_eq!(
            detect_surely("Le chien de mon voisin aboie chaque matin."),
            Some(Language::Fr)
        );
        assert_eq!(
            detect_surely("Il cane del mio vicino abbaia ogni mattina."),
            Some(Language::It)
        );
        assert_eq!(
            detect_surely("Hola, ¿cómo estás? Hoy hace buen tiempo."),
            Some(Language::Es)
        );
    }

    #[test]
    fn short_english_is_not_taken_for_french_or_italian() {
        let wrong: Vec<(&str, Language)> = ENGLISH
            .iter()
            .filter_map(|s| {
                detect_surely(s)
                    .filter(|l| matches!(l, Language::Fr | Language::It | Language::Es | Language::Pt))
                    .map(|l| (*s, l))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
