//! Dictation: Hotkey → microphone → Parakeet → Cleanup → typed at the Insertion Point, or an
//! Instruction carried out when it starts with the Wake Word.
//!
//! Tap the Hotkey to start and again to finish, or hold it while talking.
//! Long dictations are decoded at pauses while the user is still talking, so
//! finishing only waits for the last stretch.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::cache::Cached;
use crate::cleanup::Change;
use crate::console::{self, Status};
use crate::mic::{Mic, Recording};
use crate::recognizer::{Recognizer, PARAKEET_DIR};
use crate::settings::Store;
use crate::translate::{self, Language};
use crate::{cleanup, history, hotkey, indicator, instruction, models, paste, selection, setup, skills};

/// Held longer than this, the Hotkey works push-to-talk: release finishes.
const HOLD: Duration = Duration::from_millis(350);
/// Shorter recordings are treated as an accidental press.
const MIN_SPEECH: Duration = Duration::from_millis(300);
/// Decode early only at a pause this long, after at least `MIN_SEGMENT` of audio.
const PAUSE: Duration = Duration::from_millis(700);
const MIN_SEGMENT: Duration = Duration::from_secs(6);

pub struct Dictation {
    state: Mutex<State>,
    pub recognizer: Arc<Cached<Recognizer>>,
}

impl Default for Dictation {
    fn default() -> Self {
        Self {
            state: Mutex::new(State::Idle),
            recognizer: Arc::new(Cached::new("Parakeet")),
        }
    }
}

enum State {
    Idle,
    Recording(Session),
    Finishing,
}

struct Session {
    mic: Mic,
    pressed_at: Instant,
    early: Arc<Mutex<Early>>,
    stop_early: Arc<AtomicBool>,
    early_thread: JoinHandle<()>,
}

/// Text decoded at pauses so far, and where the undecoded audio starts.
#[derive(Default)]
struct Early {
    text: Vec<String>,
    cut: usize,
}

pub fn press(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut state = dictation.state.lock().unwrap();
    match &*state {
        State::Idle if models::locate(app, PARAKEET_DIR).is_none() => indicator::hint(app, &setup::model_hint(app)),
        State::Idle => *state = State::Recording(start(app, &dictation)),
        State::Recording(_) => finish(app, &mut state),
        State::Finishing => {}
    }
}

/// The Console's Record key: starts Dictation, or finishes it.
#[tauri::command]
pub fn toggle(app: AppHandle) {
    press(&app);
}

pub fn release(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut state = dictation.state.lock().unwrap();
    if matches!(&*state, State::Recording(s) if s.pressed_at.elapsed() > HOLD) {
        finish(app, &mut state);
    }
}

pub fn cancel(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut state = dictation.state.lock().unwrap();
    if let State::Recording(session) = std::mem::replace(&mut *state, State::Idle) {
        session.stop_early.store(true, Ordering::Relaxed);
        session.mic.stop();
        hotkey::grab_escape(app, false);
        indicator::hide(app);
        console::status(app, Status::Ready);
        log::info!("Dictation: cancelled");
    }
}

fn start(app: &AppHandle, dictation: &Dictation) -> Session {
    let pressed_at = Instant::now();
    // Indicator first: it must appear within 50 ms, before the mic is up.
    indicator::listen(app);
    let (level_app, error_app) = (app.clone(), app.clone());
    let mic = Mic::start(
        app.state::<Store>().get().microphone,
        move |rms| {
            indicator::level(&level_app, rms);
            console::level(&level_app, rms);
        },
        move |err| {
            log::error!("Dictation: {err}");
            cancel(&error_app);
            indicator::hint(&error_app, "Microphone unavailable");
        },
    );
    hotkey::grab_escape(app, true);
    console::status(app, Status::Listening);

    // Load Parakeet while the user talks, hiding its load time.
    let recognizer = dictation.recognizer.clone();
    let root = models::locate(app, PARAKEET_DIR);
    let early = Arc::new(Mutex::new(Early::default()));
    let stop_early = Arc::new(AtomicBool::new(false));
    let (rec, e, stop) = (mic.recording.clone(), early.clone(), stop_early.clone());
    let early_thread = std::thread::spawn(move || {
        let model = recognizer
            .get_or_load(|| Recognizer::load(&root.ok_or("Parakeet model not found; run scripts/fetch-models.sh")?));
        match model {
            Ok(model) => decode_at_pauses(&model, &rec, &e, &stop),
            Err(err) => log::error!("Dictation: {err}"),
        }
    });
    log::info!(
        "Dictation: listening {} ms after Hotkey",
        pressed_at.elapsed().as_millis()
    );
    Session {
        mic,
        pressed_at,
        early,
        stop_early,
        early_thread,
    }
}

fn finish(app: &AppHandle, state: &mut State) {
    let State::Recording(session) = std::mem::replace(state, State::Finishing) else {
        return;
    };
    hotkey::grab_escape(app, false);
    let finished_at = Instant::now();
    let Session {
        mic,
        early,
        stop_early,
        early_thread,
        ..
    } = session;
    let recording = mic.stop();
    let app = app.clone();
    console::status(&app, Status::Working);
    std::thread::spawn(move || {
        let speech_ms = (recording.len() as u64 * 1000 / u64::from(recording.rate().max(1))) as i64;
        let result = transcribe_rest(&app, &recording, &early, &stop_early, early_thread);
        let settings = app.state::<Store>().get();
        // "Zpeak, translate to Spanish: …" types the rest in Spanish, with or without Commands.
        let once = result
            .as_deref()
            .ok()
            .filter(|_| skills::on(&app, skills::Skill::Translate))
            .and_then(|text| instruction::strip_wake(text, &settings.wake_word))
            .and_then(translate::once)
            .map(|(language, said)| (language, said.to_string()));
        // The Wake Word is checked on the raw transcript, before Cleanup. Instructions are
        // carried out, never typed or kept in History.
        if let Some(instruction) = result
            .as_deref()
            .ok()
            .filter(|_| once.is_none())
            .and_then(|text| instruction::wake(&app, text))
        {
            instruction::carry_out(&app, &instruction);
            *app.state::<Dictation>().state.lock().unwrap() = State::Idle;
            console::status(&app, Status::Ready);
            return;
        }
        let typed = result.and_then(|text| {
            let (text, into) = match once {
                Some((language, said)) => (said, Some(language)),
                None => (
                    text,
                    settings
                        .translation
                        .type_in
                        .filter(|_| skills::on(&app, skills::Skill::Translate)),
                ),
            };
            if text.is_empty() {
                return Err("Didn't catch that".into());
            }
            let (cleaned, mut changes) = cleanup::clean_with_changes(&text, &settings.vocabulary);
            let typed = match into {
                Some(to) => match translated(&app, &cleaned, to) {
                    Ok(Some((from, out))) => {
                        changes.push(Change::Translated {
                            from: from.code().into(),
                            to: to.code().into(),
                            said: cleaned,
                        });
                        out
                    }
                    Ok(None) => cleaned,
                    // Typed as said rather than lost; the hint says why.
                    Err(hint) => {
                        paste::type_text(&format!("{cleaned} "))?;
                        indicator::hint(&app, &hint);
                        return Ok((cleaned, changes));
                    }
                },
                None => cleaned,
            };
            indicator::hide(&app);
            paste::type_text(&format!("{typed} ")).map(|_| (typed, changes))
        });
        match typed {
            Ok((text, changes)) => {
                let process_ms = finished_at.elapsed().as_millis() as i64;
                log::info!(
                    "Dictation: typed {} chars {process_ms} ms after finishing",
                    text.chars().count()
                );
                let typed_into = selection::frontmost().map(|(_, name, _)| name).unwrap_or_default();
                history::record(&app, &typed_into, &text, speech_ms, process_ms, &changes);
            }
            Err(err) => {
                log::warn!("Dictation: {err}");
                indicator::hint(&app, &err);
            }
        }
        *app.state::<Dictation>().state.lock().unwrap() = State::Idle;
        console::status(&app, Status::Ready);
    });
}

/// `text` in `to`: Ok(None) when it is already in `to`; Err with a hint when it can't be
/// translated now (a missing language starts downloading).
fn translated(app: &AppHandle, text: &str, to: Language) -> Result<Option<(Language, String)>, String> {
    // Dictation is mostly English; a short phrase may not be detected.
    let from = translate::detect(text).unwrap_or(Language::En);
    if from == to {
        return Ok(None);
    }
    let started = Instant::now();
    match translate::translate(app, text, from, to) {
        Ok(out) => {
            log::info!(
                "Dictation: translated {}→{} in {} ms",
                from.code(),
                to.code(),
                started.elapsed().as_millis()
            );
            Ok(Some((from, out)))
        }
        Err(translate::Failure::Missing(language)) => {
            skills::skill_download(app.clone(), skills::Model::Translation(language));
            Err(format!("Typed as said: downloading {} for Translate", language.name()))
        }
        Err(translate::Failure::Other(err)) => {
            log::error!("Dictation: translate: {err}");
            Err("Typed as said: couldn't translate it".into())
        }
    }
}

fn transcribe_rest(
    app: &AppHandle,
    recording: &Recording,
    early: &Mutex<Early>,
    stop_early: &AtomicBool,
    early_thread: JoinHandle<()>,
) -> Result<String, String> {
    let rate = recording.rate() as usize;
    stop_early.store(true, Ordering::Relaxed);
    log::info!(
        "Dictation: heard {:.1} s, peak level {:.4}",
        recording.len() as f32 / rate.max(1) as f32,
        recording.peak()
    );
    if recording.len() < rate * MIN_SPEECH.as_millis() as usize / 1000 {
        indicator::hide(app);
        return Ok(String::new());
    }
    indicator::working(app);
    let _ = early_thread.join();
    let model = app
        .state::<Dictation>()
        .recognizer
        .get_or_load(|| Err("Parakeet failed to load".into()))?;
    let mut early = early.lock().unwrap();
    let rest = recording.slice(early.cut, recording.len());
    let tail = model.transcribe(&rest, recording.rate());
    early.text.push(tail);
    Ok(early
        .text
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" "))
}

/// While recording, decodes everything up to a long pause once enough audio
/// has built up.
fn decode_at_pauses(model: &Recognizer, rec: &Recording, early: &Mutex<Early>, stop: &AtomicBool) {
    while rec.rate() == 0 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let rate = rec.rate() as usize;
    let frame = rate / 50; // 20 ms
    let pause_frames = PAUSE.as_millis() as usize / 20;
    let min_segment = rate * MIN_SEGMENT.as_secs() as usize;
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(150));
        let cut = early.lock().unwrap().cut;
        let audio = rec.slice(cut, rec.len());
        if audio.len() < min_segment + pause_frames * frame {
            continue;
        }
        let rms: Vec<f32> = audio
            .chunks(frame)
            .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
            .collect();
        let peak = rms.iter().cloned().fold(0.0, f32::max);
        let quiet = (peak * 0.1).max(0.004);
        // Find the first long pause after the minimum segment length.
        let start = min_segment / frame;
        let mut run = 0;
        let pause_end = (start..rms.len()).find(|&i| {
            run = if rms[i] < quiet { run + 1 } else { 0 };
            run >= pause_frames
        });
        if let Some(end) = pause_end {
            let mid = (end + 1 - pause_frames / 2) * frame;
            let text = model.transcribe(&audio[..mid], rec.rate());
            let mut early = early.lock().unwrap();
            early.text.push(text);
            early.cut = cut + mid;
        }
    }
}
