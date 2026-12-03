//! Dictation: Hotkey → microphone → Parakeet → Cleanup → typed at the Insertion Point, or an
//! Instruction carried out when it starts with the Wake Word.
//!
//! Tap the Hotkey to start and again to finish, or hold it while talking.
//! Long dictations are decoded at pauses while the user is still talking, so
//! finishing only waits for the last stretch.
//!
//! What the user said is never lost silently: if typing it fails, it goes on the clipboard and a
//! hint says so; if the microphone stops sending sound, Dictation finishes with what it heard;
//! and the last transcript stays in memory (never on disk) for the menu's Paste Last Dictation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
/// A microphone that sends nothing for this long has stopped (unplugged, asleep, taken over).
/// A Bluetooth headset can take a couple of seconds to switch to its microphone, so the first
/// sound gets longer.
const FIRST_SOUND: Duration = Duration::from_secs(4);
const STALL: Duration = Duration::from_secs(2);
/// Long enough to read a hint that says where the text went.
const FAILURE_HINT: Duration = Duration::from_secs(8);

const MIC_STOPPED: &str = "The microphone stopped: typed what it heard until then";
const MIC_SILENT: &str = "No sound from the microphone";

pub struct Dictation {
    state: Mutex<State>,
    pub recognizer: Arc<Cached<Recognizer>>,
    /// The last transcript, for Paste Last Dictation and for rescue when typing fails. Memory only,
    /// so it respects History being off.
    last: Mutex<Option<String>>,
}

impl Default for Dictation {
    fn default() -> Self {
        Self {
            state: Mutex::new(State::Idle),
            recognizer: Arc::new(Cached::new("Parakeet")),
            last: Mutex::new(None),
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
    early_thread: JoinHandle<Option<Arc<Recognizer>>>,
}

/// Text decoded at pauses so far, and where the undecoded audio starts.
#[derive(Default)]
struct Early {
    text: Vec<String>,
    cut: usize,
}

/// Locks even after a panic elsewhere: the data is plain text, still worth keeping.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn press(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut state = lock(&dictation.state);
    match &*state {
        State::Idle if models::locate(app, PARAKEET_DIR).is_none() => indicator::hint(app, &setup::model_hint(app)),
        State::Idle => *state = State::Recording(start(app, &dictation)),
        State::Recording(_) => finish(app, &mut state, None),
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
    let mut state = lock(&dictation.state);
    if matches!(&*state, State::Recording(s) if s.pressed_at.elapsed() > HOLD) {
        finish(app, &mut state, None);
    }
}

pub fn cancel(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    let mut state = lock(&dictation.state);
    if let State::Recording(session) = std::mem::replace(&mut *state, State::Idle) {
        session.stop_early.store(true, Ordering::Relaxed);
        session.mic.stop();
        hotkey::grab_escape(app, false);
        indicator::hide(app);
        console::status(app, Status::Ready);
        log::info!("Dictation: cancelled");
    }
}

/// The menu's Paste Last Dictation: types the last transcript again, for when it landed nowhere.
pub fn paste_last(app: &AppHandle) {
    let Some(text) = lock(&app.state::<Dictation>().last).clone() else {
        indicator::hint(app, "Nothing dictated since Zpeak started");
        return;
    };
    // The menu closes first, so the app the user was in gets the paste.
    std::thread::sleep(Duration::from_millis(150));
    if let Err(err) = paste::type_text(&format!("{text} ")) {
        log::warn!("Dictation: paste last: {err}");
        rescue(app, &text, &err);
    } else {
        log::info!("Dictation: pasted the last dictation again");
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
    // Returns the model, so finishing uses the one it held all along: the idle unloader can't
    // take it away between the two, however long the dictation ran.
    let early_thread = std::thread::spawn(move || {
        let model = recognizer
            .get_or_load(|| Recognizer::load(&root.ok_or("Parakeet model not found; run scripts/fetch-models.sh")?));
        match model {
            Ok(model) => {
                decode_at_pauses(&model, &rec, &e, &stop);
                Some(model)
            }
            Err(err) => {
                log::error!("Dictation: {err}");
                None
            }
        }
    });
    watch_mic(app, &mic.recording, pressed_at, &stop_early);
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

/// Finishes Dictation if the microphone stops sending sound, which otherwise looks like
/// listening (the bars idle-wave in silence) while nothing is recorded.
fn watch_mic(app: &AppHandle, rec: &Recording, pressed_at: Instant, stop: &Arc<AtomicBool>) {
    let (app, rec, stop) = (app.clone(), rec.clone(), stop.clone());
    std::thread::spawn(move || {
        let (mut len, mut grew_at) = (0, pressed_at);
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
            let now = rec.len();
            if now != len {
                (len, grew_at) = (now, Instant::now());
                continue;
            }
            let limit = if len == 0 { FIRST_SOUND } else { STALL };
            if grew_at.elapsed() >= limit {
                if !stop.load(Ordering::Relaxed) {
                    stalled(&app, pressed_at, len == 0);
                }
                return;
            }
        }
    });
}

fn stalled(app: &AppHandle, pressed_at: Instant, silent: bool) {
    let dictation = app.state::<Dictation>();
    let mut state = lock(&dictation.state);
    if matches!(&*state, State::Recording(s) if s.pressed_at == pressed_at) {
        log::warn!(
            "Dictation: the microphone sent no sound for {} s, {} s in",
            if silent { FIRST_SOUND } else { STALL }.as_secs(),
            pressed_at.elapsed().as_secs()
        );
        finish(app, &mut state, Some(if silent { MIC_SILENT } else { MIC_STOPPED }));
    }
}

/// `note` replaces the usual quiet ending with a hint, as when the microphone stopped.
fn finish(app: &AppHandle, state: &mut State, note: Option<&'static str>) {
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
    // Also stops the microphone watch, which would otherwise see the stopped stream as a stall.
    stop_early.store(true, Ordering::Relaxed);
    let app = app.clone();
    console::status(&app, Status::Working);
    // Clear the last transcript, so a rescue after a failure never offers an older one.
    *lock(&app.state::<Dictation>().last) = None;
    std::thread::spawn(move || {
        let mut ending = Ending { app: app.clone(), done: false };
        complete(&app, &recording, &early, &stop_early, early_thread, finished_at, note);
        ending.done = true;
    });
}

/// Ends a Dictation however its worker thread ends. If the thread panicked, the pill would
/// otherwise stay on Working and every later Hotkey press be ignored, with what was said lost.
struct Ending {
    app: AppHandle,
    done: bool,
}

impl Drop for Ending {
    fn drop(&mut self) {
        let dictation = self.app.state::<Dictation>();
        if !self.done {
            log::error!("Dictation: failed while finishing");
            match lock(&dictation.last).clone() {
                Some(text) => rescue(&self.app, &text, "Something went wrong"),
                None => indicator::hint_for(&self.app, "Dictation failed before it was transcribed", FAILURE_HINT),
            }
        }
        *lock(&dictation.state) = State::Idle;
        console::status(&self.app, Status::Ready);
    }
}

/// Puts text that couldn't be typed on the clipboard and says so, so it isn't lost.
fn rescue(app: &AppHandle, text: &str, why: &str) {
    paste::copy_text(format!("{text} "));
    log::info!("Dictation: put {} chars on the clipboard instead", text.chars().count());
    indicator::hint_for(app, &format!("{why}. Your text is on the clipboard: press ⌘V"), FAILURE_HINT);
}

fn complete(
    app: &AppHandle,
    recording: &Recording,
    early: &Mutex<Early>,
    stop_early: &AtomicBool,
    early_thread: JoinHandle<Option<Arc<Recognizer>>>,
    finished_at: Instant,
    note: Option<&str>,
) {
    let speech_ms = (recording.len() as u64 * 1000 / u64::from(recording.rate().max(1))) as i64;
    let result = transcribe_rest(app, recording, early, stop_early, early_thread);
    if let Ok(text) = &result {
        if !text.is_empty() {
            *lock(&app.state::<Dictation>().last) = Some(text.clone());
        }
    }
    let settings = app.state::<Store>().get();
    // "Zpeak, translate to Spanish: …" types the rest in Spanish, with or without Commands.
    let once = result
        .as_deref()
        .ok()
        .filter(|_| skills::on(app, skills::Skill::Translate))
        .and_then(|text| instruction::strip_wake(text, &settings.wake_word))
        .and_then(translate::once)
        .map(|(language, said)| (language, said.to_string()));
    // The Wake Word is checked on the raw transcript, before Cleanup. Instructions are
    // carried out, never typed or kept in History.
    if let Some(instruction) = result
        .as_deref()
        .ok()
        .filter(|_| once.is_none())
        .and_then(|text| instruction::wake(app, text))
    {
        log::info!("Dictation: started with the Wake Word, so carried out as an Instruction");
        instruction::carry_out(app, &instruction);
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
                    .filter(|_| skills::on(app, skills::Skill::Translate)),
            ),
        };
        if text.is_empty() {
            return Err("Didn't catch that".into());
        }
        let (cleaned, mut changes) = cleanup::clean_with_changes(&text, &settings.vocabulary);
        let typed = match into {
            Some(to) => match translated(app, &cleaned, to) {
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
                    *lock(&app.state::<Dictation>().last) = Some(cleaned.clone());
                    type_or_rescue(app, &cleaned)?;
                    indicator::hint(app, &hint);
                    return Ok((cleaned, changes));
                }
            },
            None => cleaned,
        };
        *lock(&app.state::<Dictation>().last) = Some(typed.clone());
        indicator::hide(app);
        type_or_rescue(app, &typed).map(|_| (typed, changes))
    });
    match typed {
        Ok((text, changes)) => {
            let process_ms = finished_at.elapsed().as_millis() as i64;
            let typed_into = selection::frontmost().map(|(_, name, _)| name).unwrap_or_default();
            log::info!(
                "Dictation: typed {} chars into {typed_into} {process_ms} ms after finishing",
                text.chars().count()
            );
            if let Some(note) = note {
                indicator::hint_for(app, note, FAILURE_HINT);
            }
            history::record(app, &typed_into, &text, speech_ms, process_ms, &changes);
        }
        // Already on the clipboard, and the hint says so.
        Err(Failure::Rescued) => {}
        Err(Failure::Said(err)) => {
            log::warn!("Dictation: {err}");
            // A stopped microphone explains an empty transcript better than "Didn't catch that".
            indicator::hint_for(app, note.unwrap_or(&err), FAILURE_HINT);
        }
    }
}

enum Failure {
    /// Typing failed and the text went on the clipboard instead.
    Rescued,
    /// Nothing to type; the hint for the user.
    Said(String),
}

impl From<String> for Failure {
    fn from(s: String) -> Self {
        Failure::Said(s)
    }
}

impl From<&str> for Failure {
    fn from(s: &str) -> Self {
        Failure::Said(s.into())
    }
}

/// Types `text`, or when that fails (a password field, no permission), puts it on the clipboard.
fn type_or_rescue(app: &AppHandle, text: &str) -> Result<(), Failure> {
    paste::type_text(&format!("{text} ")).map_err(|err| {
        log::warn!("Dictation: couldn't type: {err}");
        rescue(app, text, "Couldn't type it here");
        Failure::Rescued
    })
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
    early_thread: JoinHandle<Option<Arc<Recognizer>>>,
) -> Result<String, Failure> {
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
    let model = match early_thread.join() {
        Ok(Some(model)) => model,
        Ok(None) => return Err("Parakeet failed to load".into()),
        Err(_) => {
            log::error!("Dictation: the early decoder failed");
            app.state::<Dictation>()
                .recognizer
                .get_or_load(|| Err("Parakeet failed to load".into()))?
        }
    };
    let mut early = lock(early);
    let rest = recording.slice(early.cut, recording.len());
    let started = Instant::now();
    let tail = model.transcribe(&rest, recording.rate());
    log::info!(
        "Dictation: decoded the last {:.1} s in {} ms ({} parts decoded early)",
        rest.len() as f32 / rate.max(1) as f32,
        started.elapsed().as_millis(),
        early.text.len()
    );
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
        let cut = lock(early).cut;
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
            let mut early = lock(early);
            early.text.push(text);
            early.cut = cut + mid;
        }
    }
}
