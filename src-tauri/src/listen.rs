//! Voice Phrases: "Zpeak start", "Zpeak stop" and "Zpeak read", said instead of pressing a Hotkey.
//!
//! While the Skill is on, a small streaming keyword spotter listens to the microphone all the
//! time, on this Mac only; audio is never kept, and only which phrase was heard is logged. The
//! words of each phrase become the model's own pieces here (`pieces`), so the user can change them.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineModelConfig, OnlineTransducerModelConfig};
use tauri::{AppHandle, Emitter, Manager};

use crate::mic::Mic;
use crate::settings::{Phrases, Store};
use crate::skills::{self, Skill};
use crate::{dictation, models, power, read_aloud};

pub const KEYWORDS_DIR: &str = "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01";
const MODEL: &str = "epoch-12-avg-2-chunk-16-left-64.int8.onnx";
/// How sure the spotter must be. Measured with Kokoro's Voices (examples/kws.rs): every phrase
/// heard and no ordinary sentence taken for one at 0.15 and 0.25.
const THRESHOLD: f32 = 0.25;
/// One phrase does one thing: what follows it is ignored this long.
const COOLDOWN: Duration = Duration::from_millis(1500);
/// A microphone that sends nothing this long is opened again (unplugged, asleep, switched).
const SILENT: Duration = Duration::from_secs(3);

/// The running listener, if any.
#[derive(Default)]
pub struct Listener(Mutex<Option<Arc<AtomicBool>>>);

/// Starts or stops listening to match the Voice Phrases switch, its model and the off switch.
pub fn sync(app: &AppHandle) {
    let want = power::on(app) && skills::on(app, Skill::VoicePhrases);
    let listener = app.state::<Listener>();
    let mut running = listener.0.lock().unwrap();
    match (want, running.is_some()) {
        (true, false) => *running = Some(start(app)),
        (false, true) => {
            if let Some(stop) = running.take() {
                stop.store(true, Ordering::Relaxed);
            }
            log::info!("Voice Phrases: stopped listening");
        }
        _ => {}
    }
}

/// Listens again with new phrases or a new microphone.
pub fn restart(app: &AppHandle) {
    let listener = app.state::<Listener>();
    if let Some(stop) = listener.0.lock().unwrap().take() {
        stop.store(true, Ordering::Relaxed);
    }
    sync(app);
}

/// Whether `text` ends with the stop phrase.
pub fn ends_with(text: &str, phrase: &str) -> bool {
    strip_end(text, phrase).len() != text.len()
}

/// Whether the keyword spotter can listen for these phrases.
pub fn check(phrases: &[&str]) -> Result<(), String> {
    for (i, phrase) in phrases.iter().enumerate() {
        let words: Vec<&str> = phrase.split_whitespace().collect();
        if words.len() < 2 || words.len() > 4 {
            return Err(format!(
                "\"{phrase}\": use two to four words, so it isn't said by accident."
            ));
        }
        if !phrase.chars().all(|c| c.is_ascii_alphabetic() || " ',.!?-".contains(c)) {
            return Err(format!(
                "\"{phrase}\": use English letters only; the listener knows English words."
            ));
        }
        if let Some(word) = phrase.split_whitespace().find(|w| {
            let known = |p: &String| VOCAB.lines().any(|l| l.split('\t').next() == Some(p.as_str()));
            let letters: String = w.chars().filter(|c| c.is_ascii_alphabetic() || *c == '\'').collect();
            !letters.is_empty() && !pieces(&letters.to_uppercase()).iter().all(known)
        }) {
            return Err(format!(
                "\"{phrase}\": the listener can't spell \"{word}\". Try another word."
            ));
        }
        let squashed = squash(phrase);
        if phrases[..i].iter().any(|p| squash(p) == squashed) {
            return Err(format!("\"{phrase}\" is used twice. Each phrase must be different."));
        }
    }
    Ok(())
}

fn start(app: &AppHandle) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let (app, flag) = (app.clone(), stop.clone());
    std::thread::spawn(move || {
        if let Err(err) = listen(&app, &flag) {
            log::error!("Voice Phrases: {err}");
            crate::indicator::hint(&app, "Voice Phrases couldn't start listening");
        }
    });
    stop
}

/// The keyword spotter in `dir` (the model folder), listening for `phrases`.
pub fn spotter(dir: &Path, phrases: &Phrases) -> Result<KeywordSpotter, String> {
    let file = |name: String| Some(dir.join(name).to_string_lossy().into_owned());
    let config = KeywordSpotterConfig {
        model_config: OnlineModelConfig {
            transducer: OnlineTransducerModelConfig {
                encoder: file(format!("encoder-{MODEL}")),
                decoder: file(format!("decoder-{MODEL}")),
                joiner: file(format!("joiner-{MODEL}")),
            },
            tokens: file("tokens.txt".into()),
            num_threads: 1,
            ..Default::default()
        },
        keywords_threshold: THRESHOLD,
        keywords_buf: Some(keywords(&[&phrases.start, &phrases.stop, &phrases.read])),
        ..Default::default()
    };
    KeywordSpotter::create(&config).ok_or_else(|| "could not load the keyword spotter".into())
}

fn listen(app: &AppHandle, stop: &AtomicBool) -> Result<(), String> {
    let root = models::locate(app, KEYWORDS_DIR).ok_or("the keyword spotter isn't installed")?;
    let settings = app.state::<Store>().get();
    let spotter = spotter(&root.join(KEYWORDS_DIR), &settings.phrases)?;
    let mut stream = spotter.create_stream();
    let mut rate = 0;
    let mut reopened = 0;
    let open = || {
        Mic::start(
            settings.microphone.clone(),
            |_| {},
            |err| log::warn!("Voice Phrases: {err}"),
        )
    };
    let mut mic = open();
    let mut quiet_since = Instant::now();
    let mut cooldown_until = Instant::now();
    log::info!("Voice Phrases: listening");
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
        let samples = mic.recording.drain();
        if samples.is_empty() {
            // After a few tries, try only every half minute: there may be no microphone at all.
            let wait = if reopened < 3 { SILENT } else { Duration::from_secs(30) };
            if quiet_since.elapsed() > wait {
                if reopened < 3 {
                    log::info!("Voice Phrases: the microphone sent nothing; opening it again");
                }
                reopened += 1;
                mic.stop();
                mic = open();
                quiet_since = Instant::now();
            }
            continue;
        }
        quiet_since = Instant::now();
        reopened = 0;
        // Another microphone can have another sample rate; a stream keeps its first one.
        if mic.recording.rate() != rate {
            rate = mic.recording.rate();
            stream = spotter.create_stream();
        }
        if Instant::now() < cooldown_until {
            continue;
        }
        stream.accept_waveform(rate as i32, &samples);
        while spotter.is_ready(&stream) {
            spotter.decode(&stream);
            let Some(found) = spotter.get_result(&stream).filter(|r| !r.keyword.is_empty()) else {
                continue;
            };
            spotter.reset(&stream);
            cooldown_until = Instant::now() + COOLDOWN;
            act(app, found.keyword.parse().unwrap_or(usize::MAX));
        }
    }
    mic.stop();
    Ok(())
}

fn act(app: &AppHandle, phrase: usize) {
    let dictating = dictation::recording(app);
    let reading = read_aloud::playing(app);
    let name = ["start", "stop", "read"].get(phrase).copied().unwrap_or("unknown");
    log::info!("Voice Phrases: heard {name} (dictating: {dictating}, reading: {reading})");
    // Setup ticks off each phrase as it is heard.
    let _ = app.emit("phrase-heard", name);
    match phrase {
        0 if !dictating => {
            if reading {
                read_aloud::stop(app.clone());
            }
            dictation::press(app);
        }
        1 if dictating => dictation::press(app),
        1 if reading => read_aloud::stop(app.clone()),
        2 if !dictating && !reading => read_aloud::trigger(app, read_aloud::Skill::AsWritten),
        _ => {}
    }
}

/// The phrase `text` ends with removed, when it does: Dictation hears the stop phrase that ended
/// it. Words are compared without case or punctuation, and the default Wake Word also matches
/// as "Z peak", "Zee peak" and "Speak", which is how Parakeet writes it.
pub fn strip_end<'a>(text: &'a str, phrase: &str) -> &'a str {
    let mut wanted: Vec<String> = ending(phrase)
        .iter()
        .flat_map(|p| variants(p))
        .map(|v| squash(&v))
        .collect();
    // Parakeet writes "Zpeak end" as "Speak and".
    let and: Vec<String> = wanted
        .iter()
        .filter_map(|w| w.strip_suffix("end").map(|h| format!("{h}and")))
        .collect();
    wanted.extend(and);
    let words: Vec<(usize, &str)> = text
        .split_whitespace()
        .map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w))
        .collect();
    for take in 1..=words.len().min(6) {
        let tail = &words[words.len() - take..];
        let heard: String = tail.iter().map(|(_, w)| squash(w)).collect();
        if wanted.contains(&heard) {
            return text[..tail[0].0].trim_end_matches(|c: char| c.is_whitespace() || ",;:-–—".contains(c));
        }
    }
    text
}

fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The keyword spotter's keyword list for `phrases`, one line per way of saying each, tagged with
/// the phrase's index, as the model's BPE pieces.
/// The default Wake Word is no English word, so it is also listened for as people say it and as
/// speech models hear it: "Z peak", "Zee peak" and "Speak".
pub fn keywords(phrases: &[&str]) -> String {
    let mut lines = Vec::new();
    for (i, phrase) in phrases.iter().enumerate() {
        let sayings = if i == 1 {
            ending(phrase)
        } else {
            vec![phrase.to_string()]
        };
        for said in sayings.iter().flat_map(|p| variants(p)) {
            lines.push(format!("{} @{i}", pieces(&said).join(" ")));
        }
    }
    lines.join("\n")
}

/// The stop phrase and its other ways of saying it: a phrase ending in "stop", "end" or "done"
/// takes all three, as people say "Zpeak end" as readily as "Zpeak stop".
fn ending(phrase: &str) -> Vec<String> {
    const ENDS: [&str; 3] = ["stop", "end", "done"];
    let Some((head, last)) = phrase.trim().rsplit_once(' ') else {
        return vec![phrase.to_string()];
    };
    if !ENDS.contains(&squash(last).as_str()) {
        return vec![phrase.to_string()];
    }
    ENDS.iter().map(|end| format!("{head} {end}")).collect()
}

fn variants(phrase: &str) -> Vec<String> {
    let words: Vec<String> = phrase
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .collect::<String>()
                .to_uppercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let rest = words[1..].join(" ");
    let mut out = vec![words.join(" ")];
    if words.first().is_some_and(|w| w == "ZPEAK") {
        for first in ["Z PEAK", "ZEE PEAK", "SPEAK"] {
            out.push(format!("{first} {rest}"));
        }
    }
    out
}

/// The keyword model's SentencePiece vocabulary, "piece<TAB>score" in token order, made from the
/// `bpe.model` of the pinned download (download::KEYWORDS).
const VOCAB: &str = include_str!("listen.vocab");

/// SentencePiece's unigram segmentation (the file is named bpe.model, but the model is unigram):
/// each word, as "▁" and its letters, is split into the pieces whose scores (log probabilities)
/// add up highest.
fn pieces(text: &str) -> Vec<String> {
    let scores: std::collections::HashMap<&str, f32> = VOCAB
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(p, s)| s.parse().ok().map(|s| (p, s)))
        .collect();
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let chars: Vec<char> = std::iter::once('▁').chain(word.chars()).collect();
        // best[i]: the best score of chars[..i], and where its last piece starts.
        let mut best: Vec<Option<(f32, usize)>> = vec![None; chars.len() + 1];
        best[0] = Some((0.0, 0));
        for end in 1..=chars.len() {
            for start in 0..end {
                let Some((before, _)) = best[start] else { continue };
                let piece: String = chars[start..end].iter().collect();
                if let Some(score) = scores.get(piece.as_str()) {
                    let total = before + score;
                    if best[end].is_none_or(|(b, _)| total > b) {
                        best[end] = Some((total, start));
                    }
                }
            }
        }
        let mut parts = Vec::new();
        let mut end = chars.len();
        if best[end].is_none() {
            // A letter the model doesn't know: it can't be spotted, so it is left as it is.
            out.extend(chars.iter().map(|c| c.to_string()));
            continue;
        }
        while end > 0 {
            let (_, start) = best[end].expect("reachable");
            parts.push(chars[start..end].iter().collect::<String>());
            end = start;
        }
        parts.reverse();
        out.extend(parts);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_the_stop_phrase_at_the_end_only() {
        let stop = "Zpeak stop";
        assert_eq!(strip_end("That is all. Speak stop.", stop), "That is all.");
        assert_eq!(strip_end("That is all, Zpeak, stop!", stop), "That is all");
        assert_eq!(strip_end("That is all. Z peak stop", stop), "That is all.");
        assert_eq!(strip_end("Zpeak stop.", stop), "");
        assert_eq!(
            strip_end("Speak stop and listen to Anna.", stop),
            "Speak stop and listen to Anna."
        );
        assert_eq!(strip_end("Please don't stop.", stop), "Please don't stop.");
        assert_eq!(strip_end("We are done. Over and out.", "over and out"), "We are done.");
        assert_eq!(strip_end("That is all. Speak end.", stop), "That is all.");
        assert_eq!(strip_end("That is all. Speak and", stop), "That is all.");
        assert_eq!(strip_end("That is all. Zpeak done.", stop), "That is all.");
        assert_eq!(
            strip_end("We need more time to speak and", "Zpeak start"),
            "We need more time to speak and"
        );
    }

    #[test]
    fn listens_for_every_ending() {
        let k = keywords(&["Zpeak start", "Zpeak stop", "Zpeak read"]);
        assert_eq!(k.lines().filter(|l| l.ends_with("@1")).count(), 12);
        for end in ["END", "DONE"] {
            assert!(k.contains(&format!("{} @1", pieces(end).join(" "))), "{end} missing");
        }
        let k = keywords(&["Zpeak start", "Over and out", "Zpeak read"]);
        assert_eq!(k.lines().filter(|l| l.ends_with("@1")).count(), 1);
    }

    #[test]
    fn checks_phrases() {
        assert!(check(&["Zpeak start", "Zpeak stop", "Zpeak read"]).is_ok());
        assert!(check(&["start", "Zpeak stop", "Zpeak read"]).is_err());
        assert!(check(&["Zpeak start", "Zpeak, start", "Zpeak read"]).is_err());
        assert!(check(&["Zpeak börja", "Zpeak stop", "Zpeak read"]).is_err());
        assert!(check(&["Zpeak, let's go", "Over and out", "Read it out"]).is_ok());
    }

    #[test]
    fn splits_words_into_pieces() {
        assert_eq!(pieces("HELLO WORLD"), ["▁HE", "LL", "O", "▁WORLD"]);
        assert_eq!(pieces("HEY SIRI"), ["▁HE", "Y", "▁S", "I", "RI"]);
        assert_eq!(pieces("LOVE AND PEACE"), ["▁LOVE", "▁AND", "▁P", "E", "A", "CE"]);
    }
}
