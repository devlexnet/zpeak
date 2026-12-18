//! Dictation: Hotkey → microphone → Parakeet → Cleanup → typed at the Insertion Point, or an
//! Instruction carried out when it starts with the Wake Word.
//!
//! Tap the Hotkey to start and again to finish, or hold it while talking.
//! Dictations are decoded at pauses while the user is still talking: each settled phrase is
//! typed at once (Settings: "Type as I speak"), the words not yet settled show in the Listening
//! Indicator, and finishing only waits for the last stretch.
//!
//! What the user said is never lost silently: if typing it fails, it goes on the clipboard and a
//! hint says so; if the microphone stops sending sound, Dictation finishes with what it heard;
//! and the last transcript stays in memory (never on disk) for the menu's Paste Last Dictation.
//! The last recording with speech stays in memory too, never on disk and only until the next
//! one, for the menu's Transcribe Again: what was said is never gone after a failure.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::cache::Cached;
use crate::cleanup::Change;
use crate::console::{self, Status};
use crate::languages::{self, Engine};
use crate::mic::{Mic, Recording};
use crate::recognizer::{Detector, Recognizer, LANGUAGE_ID_DIR, PARAKEET_DIR, WHISPER_DIR};
use crate::settings::Store;
use crate::translate::{self, Language};
use crate::{cleanup, history, hotkey, indicator, instruction, listen, models, paste, power, selection, setup, skills};

/// Held longer than this, the Hotkey works push-to-talk: release finishes.
const HOLD: Duration = Duration::from_millis(350);
/// Shorter recordings are treated as an accidental press.
const MIN_SPEECH: Duration = Duration::from_millis(300);
/// Settle a phrase at a pause this long, after at least `MIN_SEGMENT` of audio.
const PAUSE: Duration = Duration::from_millis(600);
const MIN_SEGMENT: Duration = Duration::from_secs(3);
/// Without a pause, settle at the quietest moment once this much is waiting, so the preview's
/// re-decoding stays short and no stretch is decoded all at once at the end.
const MAX_SEGMENT: Duration = Duration::from_secs(20);
/// How often the preview is decoded again, at most.
const PREVIEW_EVERY: Duration = Duration::from_millis(600);
/// A microphone that sends nothing for this long has stopped (unplugged, asleep, taken over).
/// A Bluetooth headset can take a couple of seconds to switch to its microphone, so the first
/// sound gets longer.
const FIRST_SOUND: Duration = Duration::from_secs(4);
const STALL: Duration = Duration::from_secs(2);
/// Recording goes on this long after the Hotkey finishes Dictation: the headset's last audio is
/// still on its way, and people press as they say the last word.
const TAIL: Duration = Duration::from_millis(400);
/// Long enough to read a hint that says where the text went.
const FAILURE_HINT: Duration = Duration::from_secs(8);

const MIC_STOPPED: &str = "The microphone stopped: typed what it heard until then";
const MIC_SILENT: &str = "No sound from the microphone";
/// Shown while listening when what the microphone sends makes no words.
const NO_WORDS: &str = "⚠ Hearing sound but no words. Check the microphone, then stop with your Hotkey";
/// After finishing, when a recording with sound made no words even decoded again.
const NO_WORDS_AT_ALL: &str = "Heard sound but no words. It is kept: Zpeak menu → Transcribe Again";
/// When decoding failed and the recording is kept.
const KEPT: &str = "Your recording is kept: Zpeak menu → Transcribe Again";

pub struct Dictation {
    state: Mutex<State>,
    pub recognizer: Arc<Cached<Recognizer>>,
    /// Whisper in one language at a time, for the languages Parakeet doesn't know.
    pub whisper: Arc<Cached<Recognizer>>,
    /// Language ID for auto-detect between Parakeet's languages and Whisper's.
    pub detector: Arc<Cached<Detector>>,
    /// The last transcript, for Paste Last Dictation and for rescue when typing fails. Memory only,
    /// so it respects History being off.
    last: Mutex<Option<String>>,
    /// The last recording with speech, for Transcribe Again. Memory only, never written to disk,
    /// and replaced by the next recording with speech.
    kept: Mutex<Option<Kept>>,
}

/// A recording kept for Transcribe Again, and the model that heard it.
struct Kept {
    audio: Vec<f32>,
    rate: u32,
    /// Where its phrases settled, to decode it in the same pieces.
    starts: Vec<usize>,
    /// The Whisper language it was decoded with ("" to tell it); None for Parakeet.
    whisper: Option<String>,
}

impl Default for Dictation {
    fn default() -> Self {
        Self {
            state: Mutex::new(State::Idle),
            recognizer: Arc::new(Cached::new("Parakeet")),
            whisper: Arc::new(Cached::new("Whisper")),
            detector: Arc::new(Cached::new("Language ID")),
            last: Mutex::new(None),
            kept: Mutex::new(None),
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

/// Text decoded at pauses so far, where the undecoded audio starts, and what was typed of it.
#[derive(Default)]
struct Early {
    text: Vec<String>,
    /// Where each of `text` starts in the recording.
    starts: Vec<usize>,
    cut: usize,
    /// How many of `text` were typed while the user talked.
    typed: usize,
    /// What was typed, after Cleanup.
    typed_text: Vec<String>,
    changes: Vec<Change>,
    live: Live,
    /// The clipboard, saved once for all of this Dictation's pastes.
    batch: Option<paste::Batch>,
    /// Decoded by Whisper, not Parakeet.
    whisper: bool,
    /// The language Whisper was set to; None when not known (Parakeet, auto-detect).
    language: Option<String>,
    /// The number a list typed while talking expects next; 0 for none.
    list_next: usize,
    /// What the last paste while talking typed, for "scratch that" to take back.
    last_paste: Option<String>,
    /// The bundle id of the app in front when Dictation started.
    typed_into: Option<String>,
    /// That app's writing style.
    style: crate::polish::Style,
    /// Names and terms around the Insertion Point when Dictation started.
    screen: crate::context::Screen,
}

/// Whether settled phrases are typed while the user talks.
#[derive(Default, PartialEq)]
enum Live {
    /// Not until the first phrase shows whether this is an Instruction.
    #[default]
    Undecided,
    On,
    Off,
}

/// What typing while the user talks needs.
struct Typing {
    app: AppHandle,
    allowed: bool,
    vocabulary: Vec<String>,
    wake_word: String,
    /// The Voice Phrase that ends Dictation, removed from what is typed.
    stop: Option<String>,
    /// Which Dictation this is, so a stop phrase heard late never ends the next one.
    pressed_at: Instant,
    /// The writing style of the app Dictation types into.
    style: crate::polish::Style,
}

/// Locks even after a panic elsewhere: the data is plain text, still worth keeping.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn press(app: &AppHandle) {
    press_in(app, false);
}

/// The second language's Hotkey: Dictation in the user's second language.
pub fn press_other(app: &AppHandle) {
    press_in(app, true);
}

fn press_in(app: &AppHandle, other: bool) {
    let dictation = app.state::<Dictation>();
    let mut state = lock(&dictation.state);
    match &*state {
        // The Console's Record, or a Voice Phrase heard as Zpeak was turned off.
        State::Idle if !power::on(app) => indicator::hint(app, power::OFF),
        State::Idle => {
            let settings = app.state::<Store>().get();
            let chosen = match other {
                true => settings.languages.get(1).cloned().unwrap_or_default(),
                false => settings.dictation_language.clone(),
            };
            let engine = languages::engine(&chosen, &settings.languages);
            if models::locate(app, PARAKEET_DIR).is_none() {
                indicator::hint(app, &setup::model_hint(app));
            } else if match engine {
                Engine::Whisper(_) => models::locate(app, WHISPER_DIR).is_none(),
                Engine::Detect(_) => !skills::installed(app, skills::Model::Whisper),
                Engine::Parakeet => false,
            } {
                let what = languages::name(&chosen).unwrap_or("Auto-detect");
                indicator::hint(
                    app,
                    &format!("{what} needs Whisper: download it in Settings → Dictation"),
                );
            } else {
                *state = State::Recording(start(app, &dictation, engine));
            }
        }
        State::Recording(_) => finish(app, &mut state, None),
        State::Finishing => {}
    }
}

/// Finishes a Dictation that is listening, for when Zpeak is turned off: the microphone closes
/// and what was said is typed. Returns whether a Dictation is still being finished.
pub fn finish_now(app: &AppHandle) -> bool {
    let dictation = app.state::<Dictation>();
    let mut state = lock(&dictation.state);
    if matches!(&*state, State::Recording(_)) {
        finish(app, &mut state, None);
    }
    !matches!(&*state, State::Idle)
}

/// Whether Dictation is listening.
pub fn recording(app: &AppHandle) -> bool {
    matches!(&*lock(&app.state::<Dictation>().state), State::Recording(_))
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
        // What was already typed stays; the clipboard goes back.
        if let Some(batch) = lock(&session.early).batch.take() {
            batch.end();
        }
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
    if let Err(err) = paste::type_text(&cleanup::spaced(&text)) {
        log::warn!("Dictation: paste last: {err}");
        rescue(app, &text, &err);
    } else {
        log::info!("Dictation: pasted the last dictation again");
    }
}

fn start(app: &AppHandle, dictation: &Dictation, engine: Engine) -> Session {
    let pressed_at = Instant::now();
    // Indicator first: it must appear within 50 ms, before the mic is up.
    indicator::listen(app);
    crate::provider::warm(&app.state::<Store>().get().provider);
    crate::local_tidy::warm(app);
    // Cleanup asks the English word list (180,000 words) which language a Dictation is in;
    // reading it here keeps that off the finish.
    std::thread::spawn(|| crate::words::is_word("a"));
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

    // Load the model while the user talks, hiding its load time: Whisper's 1.3 s ends before
    // the first phrase settles, at 3 s at the earliest.
    let parakeet = dictation.recognizer.clone();
    let whisper = dictation.whisper.clone();
    let root = models::locate(app, PARAKEET_DIR);
    let whisper_root = models::locate(app, WHISPER_DIR);
    let detect = match &engine {
        Engine::Detect(languages) => Some(Detect {
            languages: languages.clone(),
            detector: dictation.detector.clone(),
            whisper: whisper.clone(),
            detector_root: models::locate(app, LANGUAGE_ID_DIR),
            whisper_root: whisper_root.clone(),
        }),
        _ => None,
    };
    log::info!("Dictation: {engine:?}");
    if !selection::trusted(false) {
        log::warn!("Dictation: no Accessibility permission, so the text goes on the clipboard");
    }
    let early = Arc::new(Mutex::new(Early {
        typed_into: selection::frontmost().map(|(_, _, bundle)| bundle),
        style: app_style(app),
        whisper: matches!(engine, Engine::Whisper(_)),
        language: match &engine {
            Engine::Whisper(l) if !l.is_empty() => Some(l.clone()),
            _ => None,
        },
        ..Early::default()
    }));
    let stop_early = Arc::new(AtomicBool::new(false));
    let (rec, e, stop) = (mic.recording.clone(), early.clone(), stop_early.clone());
    let settings = app.state::<Store>().get();
    let typing = Typing {
        app: app.clone(),
        // A Dictation translated before typing is typed whole at the end.
        allowed: settings.type_live
            && !(settings.translation.type_in.is_some() && skills::on(app, skills::Skill::Translate)),
        vocabulary: settings.vocabulary,
        wake_word: settings.wake_word,
        stop: stop_phrase(app),
        pressed_at,
        style: lock(&early).style,
    };
    // Returns the model, so finishing uses the one it held all along: the idle unloader can't
    // take it away between the two, however long the dictation ran.
    let screen_on = settings.screen_context;
    let early_thread = std::thread::spawn(move || {
        // Before the model loads, so the first phrase already spells names right.
        if screen_on {
            let screen = crate::context::read();
            lock(&e).screen = screen;
        }
        let model = match &engine {
            Engine::Parakeet | Engine::Detect(_) => parakeet.get_or_load(|| {
                Recognizer::load(&root.ok_or("Parakeet model not found; run scripts/fetch-models.sh")?)
            }),
            Engine::Whisper(language) => load_whisper(&whisper, whisper_root.as_deref(), language),
        };
        match model {
            Ok(model) => Some(decode_while_talking(model, &rec, &e, &stop, &typing, detect)),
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
    // Also stops the microphone watch, which would otherwise see the stopped stream as a stall.
    stop_early.store(true, Ordering::Relaxed);
    let app = app.clone();
    console::status(&app, Status::Working);
    // Clear the last transcript, so a rescue after a failure never offers an older one.
    *lock(&app.state::<Dictation>().last) = None;
    std::thread::spawn(move || {
        let mut ending = Ending {
            app: app.clone(),
            done: false,
            kept: false,
        };
        // A stopped microphone has nothing more to send.
        if note.is_none() {
            std::thread::sleep(TAIL);
        }
        let recording = mic.stop();
        // Kept before decoding, so even a failure while decoding leaves it to transcribe again.
        ending.kept = keep(&app, &recording, &early);
        let kept = ending.kept;
        complete(&app, &recording, &early, early_thread, finished_at, note, kept);
        ending.done = true;
    });
}

/// Ends a Dictation however its worker thread ends. If the thread panicked, the pill would
/// otherwise stay on Working and every later Hotkey press be ignored, with what was said lost.
struct Ending {
    app: AppHandle,
    done: bool,
    /// This Dictation's recording is kept for Transcribe Again.
    kept: bool,
}

impl Drop for Ending {
    fn drop(&mut self) {
        let dictation = self.app.state::<Dictation>();
        if !self.done {
            log::error!("Dictation: failed while finishing");
            match lock(&dictation.last).clone() {
                Some(text) => rescue(&self.app, &text, "Something went wrong"),
                None => indicator::hint_for(
                    &self.app,
                    &match self.kept {
                        true => format!("Dictation failed before it was transcribed. {KEPT}"),
                        false => "Dictation failed before it was transcribed".into(),
                    },
                    FAILURE_HINT,
                ),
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
    indicator::hint_for(
        app,
        &format!("{why}. Your text is on the clipboard: press ⌘V"),
        FAILURE_HINT,
    );
}

fn complete(
    app: &AppHandle,
    recording: &Recording,
    early: &Mutex<Early>,
    early_thread: JoinHandle<Option<Arc<Recognizer>>>,
    finished_at: Instant,
    note: Option<&str>,
    kept: bool,
) {
    let speech_ms = (recording.len() as u64 * 1000 / u64::from(recording.rate().max(1))) as i64;
    let heard = transcribe_rest(app, recording, early, early_thread);
    let (language, style) = {
        let early = lock(early);
        (early.language.clone(), early.style)
    };
    if kept {
        heard_with(app, &heard);
    }
    let stop = stop_phrase(app);
    let unstopped = |text: &str| match &stop {
        Some(phrase) => listen::strip_end(text, phrase).to_string(),
        None => text.to_string(),
    };
    let mut heard = heard;
    if let Ok(heard) = &mut heard {
        let audio = recording.slice(0, recording.len());
        if heard.all.trim().is_empty() && has_speech(&audio, recording.rate() as usize) {
            if let Some(model) = &heard.model {
                let started = Instant::now();
                let again = decode_all_again(model, recording, &heard.starts);
                log::warn!(
                    "Dictation: no words from {:.1} s with sound; decoded all of it again in {} ms: {} chars",
                    audio.len() as f32 / recording.rate().max(1) as f32,
                    started.elapsed().as_millis(),
                    again.chars().count()
                );
                if again.is_empty() {
                    let hint = match (note, kept) {
                        (Some(note), true) => format!("{note}. {KEPT}"),
                        (Some(note), false) => note.into(),
                        (None, _) => NO_WORDS_AT_ALL.into(),
                    };
                    indicator::hint_for(app, &hint, FAILURE_HINT);
                    return;
                }
                heard.all = again.clone();
                heard.rest = again;
                heard.typed.clear();
                heard.live = false;
            }
        }
        if !heard.all.is_empty() {
            *lock(&app.state::<Dictation>().last) = Some(heard.all.clone());
        }
        // Started and stopped without a word, or only the stop phrase: nothing went wrong, so
        // Dictation ends quietly. "Didn't catch that" is for speech that made no words.
        let silent = heard.all.is_empty() && !has_speech(&audio, recording.rate() as usize);
        let only_stop = !heard.all.is_empty() && !heard.live && unstopped(&heard.all).trim().is_empty();
        if note.is_none() && (silent || only_stop) {
            log::info!("Dictation: nothing said");
            indicator::hide(app);
            return;
        }
    }
    let screen = match &mut heard {
        Ok(h) if !h.live => std::mem::take(&mut h.screen),
        _ => crate::context::Screen::default(),
    };
    let heard = match heard {
        Ok(heard) if heard.live => {
            let rest = unstopped(&heard.rest);
            return finish_live(app, heard, &rest, language.as_deref(), speech_ms, finished_at, note);
        }
        Ok(heard) => Ok(unstopped(&heard.all)),
        Err(err) => Err(err),
    };
    let result = heard;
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
        let english = cleanup::is_english(language.as_deref(), &text);
        let out = cleanup::clean_ctx(
            &text,
            &cleanup::Ctx {
                vocabulary: &with_terms(&settings.vocabulary, &screen),
                english,
                style,
                ..cleanup::Ctx::default()
            },
        );
        let mut changes = out.changes;
        if out.text.trim().is_empty() {
            // Only fillers, or all of it taken back: nothing to type, and nothing went wrong.
            log::info!("Dictation: nothing left to type after Cleanup");
            indicator::hide(app);
            return Err(Failure::Rescued);
        }
        let cleaned = model_pass(app, &settings, out.text, &mut changes, &screen, style);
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
            crate::context::watch(app, &text);
        }
        // Already on the clipboard, and the hint says so; or nothing was left to type.
        Err(Failure::Rescued) => {}
        Err(Failure::Said(err)) => {
            log::warn!("Dictation: {err}");
            // A stopped microphone explains an empty transcript better than "Didn't catch that".
            let said = note.unwrap_or(&err);
            let hint = match kept {
                true => format!("{said}. {KEPT}"),
                false => said.to_string(),
            };
            indicator::hint_for(app, &hint, FAILURE_HINT);
        }
    }
}

/// Keeps `recording` for Transcribe Again when it has speech, replacing the one kept before,
/// and says whether it did. A quick press or a silent one after a failure never replaces the
/// recording worth having.
fn keep(app: &AppHandle, recording: &Recording, early: &Mutex<Early>) -> bool {
    let audio = recording.slice(0, recording.len());
    let rate = recording.rate();
    if !worth_keeping(&audio, rate as usize) {
        return false;
    }
    let early = lock(early);
    *lock(&app.state::<Dictation>().kept) = Some(Kept {
        audio,
        rate,
        starts: early.starts.clone(),
        whisper: early.whisper.then(|| early.language.clone().unwrap_or_default()),
    });
    true
}

/// Notes on the kept recording where its phrases settled and which model heard it.
fn heard_with(app: &AppHandle, heard: &Result<Heard, Failure>) {
    let Ok(heard) = heard else { return };
    if let Some(kept) = lock(&app.state::<Dictation>().kept).as_mut() {
        kept.starts = heard.starts.clone();
        if let Some(model) = &heard.model {
            kept.whisper = model.whisper_language().map(str::to_owned);
        }
    }
}

/// Long enough not to be an accidental press, and with speech in it.
fn worth_keeping(audio: &[f32], rate: usize) -> bool {
    audio.len() >= rate * MIN_SPEECH.as_millis() as usize / 1000 && has_speech(audio, rate)
}

/// The menu's Transcribe Again: decodes the kept recording again with no speech gate, with
/// Whisper too when Parakeet makes no words of it and Whisper is downloaded, then types it like
/// a Dictation. For getting the words back, so the Wake Word is not carried out.
pub fn transcribe_again(app: &AppHandle) {
    let dictation = app.state::<Dictation>();
    {
        let mut state = lock(&dictation.state);
        if !matches!(&*state, State::Idle) {
            indicator::hint(app, "Finish the Dictation first");
            return;
        }
        if lock(&dictation.kept).is_none() {
            indicator::hint(app, "No recording kept since Zpeak started");
            return;
        }
        // No Dictation starts while the model decodes this.
        *state = State::Finishing;
    }
    let mut ending = Ending {
        app: app.clone(),
        done: false,
        kept: true,
    };
    // The menu closes first, so the app the user was in gets the text.
    std::thread::sleep(Duration::from_millis(150));
    console::status(app, Status::Working);
    indicator::working(app);
    let started = Instant::now();
    let guard = lock(&dictation.kept);
    let Some(kept) = guard.as_ref() else {
        ending.done = true;
        return;
    };
    let speech_ms = (kept.audio.len() as u64 * 1000 / u64::from(kept.rate.max(1))) as i64;
    let mut text = match decoder(app, kept.whisper.as_deref()) {
        Ok(model) => decode_pieces(&model, &kept.audio, kept.rate, &kept.starts),
        Err(err) => {
            log::error!("Dictation: transcribe again: {err}");
            String::new()
        }
    };
    let parakeet_empty = text.is_empty() && kept.whisper.is_none();
    if parakeet_empty && skills::installed(app, skills::Model::Whisper) {
        match decoder(app, Some("")) {
            Ok(model) => text = decode_pieces(&model, &kept.audio, kept.rate, &kept.starts),
            Err(err) => log::error!("Dictation: transcribe again: {err}"),
        }
    }
    let seconds = kept.audio.len() as f32 / kept.rate.max(1) as f32;
    drop(guard);
    log::info!(
        "Dictation: transcribed {seconds:.1} s again in {} ms: {} chars",
        started.elapsed().as_millis(),
        text.chars().count()
    );
    if text.is_empty() {
        indicator::hint_for(
            app,
            "Still no words in it: the microphone likely sent noise. Check it in the Console",
            FAILURE_HINT,
        );
        ending.done = true;
        return;
    }
    let settings = app.state::<Store>().get();
    let english = cleanup::is_english(None, &text);
    let style = app_style(app);
    let screen = match settings.screen_context {
        true => crate::context::read(),
        false => crate::context::Screen::default(),
    };
    let out = cleanup::clean_ctx(
        &text,
        &cleanup::Ctx {
            vocabulary: &with_terms(&settings.vocabulary, &screen),
            english,
            style,
            ..cleanup::Ctx::default()
        },
    );
    let mut changes = out.changes;
    let cleaned = model_pass(app, &settings, out.text, &mut changes, &screen, style);
    *lock(&dictation.last) = Some(cleaned.clone());
    indicator::hide(app);
    if type_or_rescue(app, &cleaned).is_ok() {
        let process_ms = started.elapsed().as_millis() as i64;
        let typed_into = selection::frontmost().map(|(_, name, _)| name).unwrap_or_default();
        log::info!(
            "Dictation: typed {} chars into {typed_into} after transcribing again",
            cleaned.chars().count()
        );
        history::record(app, &typed_into, &cleaned, speech_ms, process_ms, &changes);
        crate::context::watch(app, &cleaned);
    }
    ending.done = true;
}

/// The Console's Transcribe Again, for when a notch hides the menu-bar icon.
#[tauri::command]
pub fn transcribe_kept(app: AppHandle) {
    std::thread::spawn(move || transcribe_again(&app));
}

/// Parakeet, or Whisper in `whisper` ("" to tell the language), loaded or from the cache.
fn decoder(app: &AppHandle, whisper: Option<&str>) -> Result<Arc<Recognizer>, String> {
    let dictation = app.state::<Dictation>();
    match whisper {
        Some(language) => load_whisper(
            &dictation.whisper,
            models::locate(app, WHISPER_DIR).as_deref(),
            language,
        ),
        None => {
            let root = models::locate(app, PARAKEET_DIR);
            dictation
                .recognizer
                .get_or_load(|| Recognizer::load(&root.ok_or("Parakeet model not found; run scripts/fetch-models.sh")?))
        }
    }
}

/// The Cleanup model pass over on-device Cleanup's text, by the Model Provider or this Mac's
/// Language Model, when either is on and the guard accepts what came back.
/// Gets the screen's terms, and its text when the user allowed it; the app's writing style holds
/// for what comes back.
fn model_pass(
    app: &AppHandle,
    settings: &crate::settings::Settings,
    cleaned: String,
    changes: &mut Vec<Change>,
    screen: &crate::context::Screen,
    style: crate::polish::Style,
) -> String {
    let vocabulary = with_terms(&settings.vocabulary, screen);
    let better = if crate::local_tidy::on(app, settings) {
        crate::local_tidy::cleanup(app, &vocabulary, &cleaned)
    } else {
        crate::provider::cleanup(&settings.provider, &vocabulary, &cleaned, Some(&screen.nearby))
    };
    match better {
        // A model that ran a list or paragraphs together is not used.
        Some(better) if better.matches('\n').count() != cleaned.matches('\n').count() => cleaned,
        Some(better) => {
            changes.push(Change::Model { before: cleaned });
            crate::polish::style(&better, style, true, &crate::words::is_word)
        }
        None => cleaned,
    }
}

/// The Vocabulary and, for this Dictation only, the names and terms on the screen.
fn with_terms(vocabulary: &[String], screen: &crate::context::Screen) -> Vec<String> {
    vocabulary.iter().chain(&screen.terms).cloned().collect()
}

/// The Voice Phrase that ends Dictation, when Voice Phrases are on.
fn stop_phrase(app: &AppHandle) -> Option<String> {
    skills::on(app, skills::Skill::VoicePhrases).then(|| app.state::<Store>().get().phrases.stop)
}

/// Ends a Dictation that was partly typed while the user talked: types the rest.
fn finish_live(
    app: &AppHandle,
    heard: Heard,
    rest: &str,
    language: Option<&str>,
    speech_ms: i64,
    finished_at: Instant,
    note: Option<&str>,
) {
    let settings = app.state::<Store>().get();
    let mut heard = heard;
    let mut left = None;
    let (cleaned, mut changes) = if rest.trim().is_empty() {
        (String::new(), Vec::new())
    } else {
        let english = cleanup::is_english(language, &heard.all);
        let out = cleanup::clean_ctx(
            rest,
            &cleanup::Ctx {
                vocabulary: &with_terms(&settings.vocabulary, &heard.screen),
                english,
                style: heard.style,
                list_next: heard.list_next,
                ..cleanup::Ctx::default()
            },
        );
        if out.scratch_previous {
            left = scratch(&mut heard.last_paste, &heard.typed_into, &mut heard.typed);
        }
        let mut changes = out.changes;
        let cleaned = model_pass(app, &settings, out.text, &mut changes, &heard.screen, heard.style);
        (cleaned, changes)
    };
    let mut all = std::mem::take(&mut heard.typed);
    if !cleaned.is_empty() {
        all.push(cleaned.clone());
    }
    let text = join_parts(&all);
    *lock(&app.state::<Dictation>().last) = Some(text.clone());
    indicator::hide(app);
    let mut batch = heard.batch.unwrap_or_else(paste::Batch::begin);
    let typed = if cleaned.is_empty() {
        Ok(())
    } else {
        batch.type_text(&cleanup::spaced(&cleaned))
    };
    batch.end();
    if let Err(err) = typed {
        log::warn!("Dictation: couldn't type the end: {err}");
        rescue(app, &cleaned, &held_or(&err, "Couldn't type the end of it"));
        return;
    }
    let note = left.as_deref().or(note);
    if text.is_empty() {
        log::info!("Dictation: all of it was taken back");
        return;
    }
    let process_ms = finished_at.elapsed().as_millis() as i64;
    let typed_into = selection::frontmost().map(|(_, name, _)| name).unwrap_or_default();
    log::info!(
        "Dictation: typed {} chars into {typed_into}, {} of them while talking, {process_ms} ms after finishing",
        text.chars().count(),
        text.chars().count() - cleaned.chars().count()
    );
    if let Some(note) = note {
        indicator::hint_for(app, note, FAILURE_HINT);
    }
    let mut all_changes = heard.changes;
    all_changes.append(&mut changes);
    history::record(app, &typed_into, &text, speech_ms, process_ms, &all_changes);
    crate::context::watch(app, &text);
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

/// The hint's reason: a key held down too long (named), no Accessibility, or `otherwise`.
fn held_or(err: &str, otherwise: &str) -> String {
    if err.contains("modifier key") {
        // "a modifier key was held down (⌥)"
        let keys = err.split_once('(').map_or("", |(_, k)| k.trim_end_matches(')'));
        match keys {
            "" => "A key was still held down".into(),
            keys => format!("{keys} was still held down"),
        }
    } else if err.contains("Accessibility") {
        "Zpeak can't type without Accessibility (System Settings → Privacy & Security)".into()
    } else {
        otherwise.into()
    }
}

/// Types `text`, or when that fails (a password field, no permission), puts it on the clipboard.
fn type_or_rescue(app: &AppHandle, text: &str) -> Result<(), Failure> {
    paste::type_text(&cleanup::spaced(text)).map_err(|err| {
        log::warn!("Dictation: couldn't type: {err}");
        rescue(app, text, &held_or(&err, "Couldn't type it here"));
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

/// Everything heard, and what of it was typed while the user talked.
struct Heard {
    /// All of it, as Parakeet wrote it.
    all: String,
    /// The phrases typed while talking, after Cleanup; empty when none were.
    typed: Vec<String>,
    changes: Vec<Change>,
    /// The part not typed yet, as Parakeet wrote it.
    rest: String,
    batch: Option<paste::Batch>,
    /// Something was typed while talking, even if "scratch that" took it all back since.
    live: bool,
    /// The model that decoded it, to decode it all again when it made no words.
    model: Option<Arc<Recognizer>>,
    /// Where each settled phrase starts in the recording.
    starts: Vec<usize>,
    list_next: usize,
    last_paste: Option<String>,
    typed_into: Option<String>,
    style: crate::polish::Style,
    screen: crate::context::Screen,
}

fn transcribe_rest(
    app: &AppHandle,
    recording: &Recording,
    early: &Mutex<Early>,
    early_thread: JoinHandle<Option<Arc<Recognizer>>>,
) -> Result<Heard, Failure> {
    // `finish` has already told the early decoder to stop.
    let rate = recording.rate() as usize;
    log::info!(
        "Dictation: heard {:.1} s, peak level {:.4}",
        recording.len() as f32 / rate.max(1) as f32,
        recording.peak()
    );
    let model = if recording.len() < rate * MIN_SPEECH.as_millis() as usize / 1000 {
        None
    } else {
        indicator::working(app);
        Some(match early_thread.join() {
            Ok(Some(model)) => model,
            Ok(None) => return Err("The speech model failed to load".into()),
            Err(_) => {
                log::error!("Dictation: the early decoder failed");
                let dictation = app.state::<Dictation>();
                let cache = if lock(early).whisper {
                    &dictation.whisper
                } else {
                    &dictation.recognizer
                };
                cache.get_or_load(|| Err("The speech model failed to load".into()))?
            }
        })
    };
    let mut early = lock(early);
    if let Some(model) = &model {
        // What isn't typed yet is decoded again in one piece when it is short: a phrase cut at
        // a pause loses its sense ("What is left" | "to build" came out without its "?").
        let typed = early.typed.min(early.text.len());
        let from = whole_from(&early.starts, typed, early.cut, recording.len(), rate);
        let rest = recording.slice(from, recording.len());
        let started = Instant::now();
        let tail = transcribe_speech(model, &rest, recording.rate());
        log::info!(
            "Dictation: decoded the last {:.1} s in {} ms ({} parts decoded while talking, {} typed{})",
            rest.len() as f32 / rate.max(1) as f32,
            started.elapsed().as_millis(),
            early.text.len(),
            early.typed,
            if from < early.cut {
                ", the rest again as one"
            } else {
                ""
            }
        );
        if from < early.cut {
            early.text.truncate(typed);
            early.starts.truncate(typed);
        }
        early.text.push(tail);
    } else if early.typed == 0 {
        indicator::hide(app);
    }
    let join = |parts: &[String]| {
        parts
            .iter()
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    Ok(Heard {
        all: join(&early.text),
        rest: join(&early.text[early.typed.min(early.text.len())..]),
        typed: std::mem::take(&mut early.typed_text),
        changes: std::mem::take(&mut early.changes),
        live: early.batch.is_some(),
        batch: early.batch.take(),
        model,
        starts: early.starts.clone(),
        list_next: early.list_next,
        last_paste: early.last_paste.take(),
        typed_into: early.typed_into.clone(),
        style: early.style,
        screen: std::mem::take(&mut early.screen),
    })
}

/// Decodes all of `recording` again with no speech gate, in pieces of at most `MAX_SEGMENT`
/// split where its phrases settled: the last try before saying it made no words.
fn decode_all_again(model: &Recognizer, recording: &Recording, starts: &[usize]) -> String {
    decode_pieces(model, &recording.slice(0, recording.len()), recording.rate(), starts)
}

fn decode_pieces(model: &Recognizer, audio: &[f32], rate: u32, starts: &[usize]) -> String {
    pieces(starts, audio.len(), rate as usize * MAX_SEGMENT.as_secs() as usize)
        .into_iter()
        .map(|(from, to)| model.transcribe(&audio[from..to], rate))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `0..len` cut at `starts` into pieces no longer than `max` where the cuts allow, and cut at
/// `max` where a phrase is longer than that.
fn pieces(starts: &[usize], len: usize, max: usize) -> Vec<(usize, usize)> {
    let mut cuts: Vec<usize> = starts.iter().copied().filter(|&s| s > 0 && s < len).collect();
    cuts.push(len);
    let mut out = Vec::new();
    let mut from = 0;
    let mut end = 0;
    for cut in cuts {
        if cut - from > max && end > from {
            out.push((from, end));
            from = end;
        }
        while cut - from > max {
            out.push((from, from + max));
            from += max;
        }
        end = cut;
    }
    if end > from {
        out.push((from, end));
    }
    out
}

/// What auto-detect needs to switch a Dictation from Parakeet to Whisper.
struct Detect {
    languages: Vec<String>,
    detector: Arc<Cached<Detector>>,
    whisper: Arc<Cached<Recognizer>>,
    detector_root: Option<PathBuf>,
    whisper_root: Option<PathBuf>,
}

impl Detect {
    /// Language ID on all of `rec` so far, then the model for what it heard: `model` (Parakeet)
    /// for one of the user's Parakeet languages, otherwise Whisper telling the language itself.
    /// Returns the model and, with Parakeet, the language heard; None while nothing is said.
    fn decide(&self, model: &Arc<Recognizer>, rec: &Recording) -> Option<(Arc<Recognizer>, Option<String>)> {
        let audio = rec.slice(0, rec.len());
        if !has_speech(&audio, rec.rate() as usize) {
            return None;
        }
        let model = model.clone();
        let started = Instant::now();
        let heard = self
            .detector
            .get_or_load(|| Detector::load(self.detector_root.as_deref().ok_or("language ID not downloaded")?))
            .map_err(|err| log::error!("Dictation: {err}"))
            .ok()
            .and_then(|d| d.language(&audio, rec.rate()));
        let engine = languages::detected(heard.as_deref(), &self.languages);
        log::info!(
            "Dictation: language ID heard {} in {} ms: {engine:?}",
            heard.as_deref().unwrap_or("nothing"),
            started.elapsed().as_millis()
        );
        Some(match engine {
            Engine::Whisper(language) => match load_whisper(&self.whisper, self.whisper_root.as_deref(), &language) {
                Ok(whisper) => (whisper, None),
                Err(err) => {
                    log::error!("Dictation: {err}");
                    (model, None)
                }
            },
            _ => (model, heard),
        })
    }
}

fn load_whisper(cache: &Cached<Recognizer>, root: Option<&Path>, language: &str) -> Result<Arc<Recognizer>, String> {
    cache.get_or_load_where(
        |w| w.whisper_language() == Some(language),
        || Recognizer::whisper(root.ok_or("Whisper not downloaded")?, language),
    )
}

/// At most this much not yet typed is decoded again as one piece when Dictation finishes:
/// 0.39 s for 5 s of speech, 0.65 s for 10 s, 1.0 s for 20 s on the test Mac
/// (`examples/punctuation.rs`), against the 0.5 s budget. Longer, only the tail is decoded.
const WHOLE_UP_TO: Duration = Duration::from_secs(8);

/// Where finishing decodes from: the start of the first phrase not typed (`starts[typed]`), so
/// those phrases and the tail are heard together, when that is at most `WHOLE_UP_TO`; otherwise
/// `cut`, the end of the phrases decoded while talking.
fn whole_from(starts: &[usize], typed: usize, cut: usize, len: usize, rate: usize) -> usize {
    match starts.get(typed) {
        Some(&from) if len - from <= rate * WHOLE_UP_TO.as_millis() as usize / 1000 => from,
        _ => cut,
    }
}

/// While recording: settles each phrase at a pause and types it, and shows the words not yet
/// settled in the Listening Indicator. One thread, so the model never decodes twice at once.
/// With `detect`, Parakeet starts and language ID decides on the first seconds, before the
/// first phrase settles; returns the model that ended up decoding.
fn decode_while_talking(
    mut model: Arc<Recognizer>,
    rec: &Recording,
    early: &Mutex<Early>,
    stop: &AtomicBool,
    typing: &Typing,
    mut detect: Option<Detect>,
) -> Arc<Recognizer> {
    while rec.rate() == 0 {
        if stop.load(Ordering::Relaxed) {
            return model;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let rate = rec.rate() as usize;
    let mut previewed = Instant::now();
    let mut preview_took = Duration::ZERO;
    let mut shown = false;
    // Settled phrases in a row that had sound but made no words: past two, the user is told
    // while still talking, not after a long thought is gone.
    let mut wordless = 0;
    let decide = |model: &mut Arc<Recognizer>, detect: &mut Option<Detect>, shown: bool| {
        if let Some(d) = detect.take() {
            let Some((chosen, heard)) = d.decide(model, rec) else {
                *detect = Some(d);
                return;
            };
            let mut early = lock(early);
            early.whisper = chosen.whisper_language().is_some();
            early.language = heard;
            if early.whisper && shown && !stop.load(Ordering::Relaxed) {
                // Parakeet's guess at another language: gone until Whisper's phrase settles.
                indicator::preview(&typing.app, &heard_so_far(&early, ""));
            }
            *model = chosen;
        }
    };
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(150));
        if detect.is_some() && crate::recognizer::ready_to_detect(&rec.slice(0, rec.len()), rate) {
            decide(&mut model, &mut detect, shown);
        }
        let cut = lock(early).cut;
        let audio = rec.slice(cut, rec.len());
        if let Some(mid) = settle_point(&audio, rate) {
            decide(&mut model, &mut detect, shown);
            let part = &audio[..mid];
            let text = transcribe_speech(&model, part, rec.rate());
            let loud = crate::recognizer::loud_frames(part, rate);
            // Counts only: what was said is never logged.
            log::info!(
                "Dictation: phrase {:.1} s, {loud} loud frames, {} chars",
                part.len() as f32 / rate.max(1) as f32,
                text.trim().chars().count()
            );
            wordless = if text.trim().is_empty() && loud >= 12 {
                wordless + 1
            } else {
                0
            };
            {
                let mut early = lock(early);
                early.text.push(text);
                early.starts.push(cut);
                early.cut = cut + mid;
            }
            if typing
                .stop
                .as_ref()
                .is_some_and(|p| listen::ends_with(&lock(early).text.last().cloned().unwrap_or_default(), p))
            {
                stop_by_voice(typing);
            }
            type_settled(typing, early, stop);
            // The phrase stays in view, typed or not: the panel shows the last sentences heard.
            if !stop.load(Ordering::Relaxed) {
                let text = heard_so_far(&lock(early), "");
                if wordless >= 2 {
                    log::warn!("Dictation: {wordless} phrases with sound made no words");
                    indicator::preview(&typing.app, NO_WORDS);
                    shown = true;
                } else {
                    indicator::preview(&typing.app, &text);
                    shown = !text.is_empty();
                }
            }
            continue;
        }
        // Phrases held back while a modifier was down.
        type_settled(typing, early, stop);
        if !model.previews() {
            continue;
        }
        let wait = PREVIEW_EVERY.max(preview_took * 2);
        if previewed.elapsed() < wait || audio.len() < rate * 4 / 10 {
            continue;
        }
        let started = Instant::now();
        // Only what was said since the last pause, so silence after a phrase shows nothing.
        let words = transcribe_speech(&model, &audio, rec.rate());
        preview_took = started.elapsed();
        previewed = Instant::now();
        // Finishing has begun: the Indicator now shows Working.
        if stop.load(Ordering::Relaxed) {
            break;
        }
        // The stop phrase, then a pause: the keyword spotter may have missed it.
        let pause = rate * 6 / 10;
        if typing.stop.as_ref().is_some_and(|p| listen::ends_with(&words, p))
            && audio.len() > pause
            && !has_speech(&audio[audio.len() - pause..], rate)
        {
            stop_by_voice(typing);
        }
        let text = heard_so_far(&lock(early), &words);
        // The warning stays until words come again.
        if wordless >= 2 && words.trim().is_empty() {
            continue;
        }
        if !words.trim().is_empty() {
            wordless = 0;
        }
        indicator::preview(&typing.app, &text);
        shown = !text.is_empty();
    }
    // A short Dictation: decided on all of it.
    decide(&mut model, &mut detect, false);
    model
}

/// What the Listening Indicator shows: the end of what was heard, settled phrases (typed or
/// not) then the words not settled yet. The page keeps the last sentence or two of it.
fn heard_so_far(early: &Early, unsettled: &str) -> String {
    let parts = early.text.iter().map(String::as_str).chain([unsettled]);
    let text = parts
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // Enough for two long sentences; the page trims to what fits.
    const KEEP: usize = 400;
    match text.char_indices().rev().nth(KEEP) {
        Some((cut, _)) => text[cut..].to_owned(),
        None => text,
    }
}

/// Whether `audio` holds speech, not only room noise: some 240 ms of 20 ms frames well above the
/// quietest ones. Parakeet makes up words ("Yeah.", "Okay.") for audio without speech, so that is
/// never decoded.
fn has_speech(audio: &[f32], rate: usize) -> bool {
    crate::recognizer::loud_frames(audio, rate) >= 12
}

/// Transcribes `audio`, or nothing when it holds no speech.
fn transcribe_speech(model: &Recognizer, audio: &[f32], rate: u32) -> String {
    if has_speech(audio, rate as usize) {
        model.transcribe(audio, rate)
    } else {
        String::new()
    }
}

/// Finishes this Dictation because its transcript ends with the stop phrase. From another
/// thread: finishing waits for the decoding thread, which is the one that heard it.
fn stop_by_voice(typing: &Typing) {
    let (app, pressed_at) = (typing.app.clone(), typing.pressed_at);
    std::thread::spawn(move || {
        let dictation = app.state::<Dictation>();
        let mut state = lock(&dictation.state);
        if matches!(&*state, State::Recording(s) if s.pressed_at == pressed_at) {
            log::info!("Dictation: the stop phrase is in the transcript, so finishing");
            let _ = app.emit("phrase-heard", "stop");
            finish(&app, &mut state, None);
        }
    });
}

/// Where to settle the audio waiting to be decoded, if anywhere yet: the middle of the first
/// long pause after `MIN_SEGMENT`, or past `MAX_SEGMENT` the quietest moment.
fn settle_point(audio: &[f32], rate: usize) -> Option<usize> {
    let frame = rate / 50; // 20 ms
    let pause_frames = PAUSE.as_millis() as usize / 20;
    let min_segment = rate * MIN_SEGMENT.as_secs() as usize;
    if audio.len() < min_segment + pause_frames * frame {
        return None;
    }
    let rms: Vec<f32> = audio
        .chunks(frame)
        .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
        .collect();
    let peak = rms.iter().cloned().fold(0.0, f32::max);
    let quiet = (peak * 0.1).max(0.004);
    let start = min_segment / frame;
    let mut run = 0;
    let pause_end = (start..rms.len()).find(|&i| {
        run = if rms[i] < quiet { run + 1 } else { 0 };
        run >= pause_frames
    });
    if let Some(end) = pause_end {
        return Some((end + 1 - pause_frames / 2) * frame);
    }
    if audio.len() < rate * MAX_SEGMENT.as_secs() as usize {
        return None;
    }
    // No pause: the quietest 200 ms in the second half, so a word is unlikely to be split.
    let window = 10;
    let from = rms.len() / 2;
    let quietest = (from..rms.len().saturating_sub(window))
        .min_by(|&a, &b| {
            let sum = |i: usize| rms[i..i + window].iter().sum::<f32>();
            sum(a).total_cmp(&sum(b))
        })
        .unwrap_or(rms.len() - 1);
    Some((quietest + window / 2) * frame)
}

/// Types the settled phrases not typed yet, as one paste, unless typing while talking is off,
/// the Dictation is an Instruction, a modifier is held (they wait for its release), or Dictation
/// is finishing or cancelled (`stop`): finishing types them itself, and Esc types nothing more.
fn type_settled(typing: &Typing, early: &Mutex<Early>, stop: &AtomicBool) {
    if !typing.allowed {
        return;
    }
    let mut early = lock(early);
    if early.live == Live::Undecided {
        let Some(first) = early.text.first() else { return };
        // An Instruction ("Zpeak, open Safari") or a one-off translation is never typed as said.
        early.live = if instruction::strip_wake(first, &typing.wake_word).is_some() {
            Live::Off
        } else {
            Live::On
        };
    }
    if early.live != Live::On || early.typed >= early.text.len() || paste::modifiers_held() {
        return;
    }
    let mut parts: Vec<String> = Vec::new();
    let mut changes = Vec::new();
    // Decided on all of it so far, as one short phrase can't tell.
    let english = cleanup::is_english(early.language.as_deref(), &early.text.join(" "));
    let mut list_next = early.list_next;
    let vocabulary: Vec<String> = typing.vocabulary.iter().chain(&early.screen.terms).cloned().collect();
    // "Scratch that" said first in a phrase takes back the phrase typed before it.
    let mut erase_last = false;
    for raw in &early.text[early.typed..] {
        let raw = match &typing.stop {
            Some(phrase) => listen::strip_end(raw, phrase),
            None => raw.as_str(),
        };
        if raw.trim().is_empty() {
            continue;
        }
        let out = cleanup::clean_ctx(
            raw,
            &cleanup::Ctx {
                vocabulary: &vocabulary,
                english,
                style: typing.style,
                ends: false,
                list_next,
                ..cleanup::Ctx::default()
            },
        );
        list_next = out.list_next;
        if out.scratch_previous && parts.pop().is_none() {
            erase_last = true;
        }
        if !out.text.is_empty() {
            parts.push(out.text);
        }
        changes.extend(out.changes);
    }
    let pending = early.text.len();
    if stop.load(Ordering::Relaxed) {
        return;
    }
    if erase_last {
        if let Some(hint) = scratch_last(&mut early) {
            indicator::preview(&typing.app, &hint);
        }
    }
    early.list_next = list_next;
    if parts.is_empty() {
        early.typed = pending;
        early.changes.extend(changes);
        return;
    }
    let text = cleanup::spaced(&join_parts(&parts));
    let batch = early.batch.get_or_insert_with(paste::Batch::begin);
    match batch.type_text(&text) {
        Ok(()) => {
            early.typed = pending;
            // One entry per paste, as "scratch that" takes back a whole paste.
            early.typed_text.push(join_parts(&parts));
            early.changes.extend(changes);
            early.last_paste = Some(text);
        }
        // The rest is typed, or rescued, when Dictation finishes.
        Err(err) => {
            log::warn!("Dictation: couldn't type while talking: {err}");
            early.live = Live::Off;
        }
    }
}

/// Takes back the last paste typed while talking, for "scratch that" said at the start of the
/// next phrase: erased only while the app it went into is still in front.
fn scratch_last(early: &mut Early) -> Option<String> {
    scratch(&mut early.last_paste, &early.typed_into, &mut early.typed_text)
}

/// Returns a hint when nothing was erased, so the user knows the phrase is still there.
fn scratch(
    last_paste: &mut Option<String>,
    typed_into: &Option<String>,
    typed_text: &mut Vec<String>,
) -> Option<String> {
    const LEFT: &str = "Left the last phrase in place";
    let text = last_paste.take()?;
    if selection::frontmost().map(|(_, _, bundle)| bundle) != *typed_into {
        log::info!("Dictation: \"scratch that\" after the app changed; nothing erased");
        return Some(format!("{LEFT}: another app is in front"));
    }
    // Where the app shows its text, erase only what is really still before the cursor: the user
    // may have typed or clicked elsewhere since.
    let before = selection::Field::focused().and_then(|f| f.around_cursor(text.chars().count(), 0));
    if before.is_some_and(|b| b.trim() != text.trim()) {
        log::info!("Dictation: \"scratch that\" after the text changed; nothing erased");
        return Some(format!("{LEFT}: the text or cursor changed"));
    }
    match paste::erase(text.chars().count()) {
        Ok(()) => {
            typed_text.pop();
            log::info!("Dictation: \"scratch that\" erased {} chars", text.chars().count());
            None
        }
        Err(err) => {
            log::warn!("Dictation: couldn't erase for \"scratch that\": {err}");
            Some(format!("{LEFT}: {}", held_or(&err, "couldn't erase it")))
        }
    }
}

/// Phrases joined by a space, except next to a line break.
fn join_parts(parts: &[String]) -> String {
    let mut out = String::new();
    for part in parts {
        if !out.is_empty() && !out.ends_with('\n') && !part.starts_with('\n') {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// The writing style for the app in front (Settings → Dictation → Writing style).
fn app_style(app: &AppHandle) -> crate::polish::Style {
    let bundle = selection::frontmost().map(|(_, _, bundle)| bundle).unwrap_or_default();
    app.state::<Store>().get().styles.for_app(&bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 16_000;

    fn speech(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| 0.2 * ((i as f32) * 0.05).sin())
            .collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (seconds * RATE as f32) as usize]
    }

    #[test]
    fn finishing_hears_what_is_not_typed_as_one() {
        let rate = 16_000;
        // Two phrases settled at 0 s and 3 s, none typed, tail from 5 s, 6 s in all: all again.
        assert_eq!(whole_from(&[0, rate * 3], 0, rate * 5, rate * 6, rate), 0);
        // The first typed: from the second.
        assert_eq!(whole_from(&[0, rate * 3], 1, rate * 5, rate * 6, rate), rate * 3);
        // Everything typed: only the tail.
        assert_eq!(whole_from(&[0, rate * 3], 2, rate * 5, rate * 6, rate), rate * 5);
        // Too long to decode again in time: only the tail.
        assert_eq!(whole_from(&[0], 0, rate * 9, rate * 10, rate), rate * 9);
    }

    #[test]
    fn hears_speech_but_not_room_noise() {
        let noise: Vec<f32> = (0..RATE * 2)
            .map(|i| 0.0008 * ((i * 7919 % 13) as f32 - 6.0) / 6.0)
            .collect();
        assert!(!has_speech(&noise, RATE));
        assert!(!has_speech(&silence(2.0), RATE));
        assert!(has_speech(&[noise.clone(), speech(0.6), noise].concat(), RATE));
    }

    #[test]
    fn decoding_again_cuts_where_phrases_settled_and_never_past_the_limit() {
        // Phrases at 0, 4, 9 and 15 s of 30 s, pieces up to 10 s.
        assert_eq!(pieces(&[0, 4, 9, 15], 30, 10), [(0, 9), (9, 15), (15, 25), (25, 30)]);
        // One long phrase.
        assert_eq!(pieces(&[0], 25, 10), [(0, 10), (10, 20), (20, 25)]);
        assert_eq!(pieces(&[], 5, 10), [(0, 5)]);
        assert!(pieces(&[], 0, 10).is_empty());
    }

    #[test]
    fn keeps_speech_but_never_a_quick_or_silent_press_over_it() {
        assert!(worth_keeping(&speech(2.0), RATE));
        assert!(!worth_keeping(&silence(5.0), RATE));
        assert!(!worth_keeping(&speech(0.2), RATE));
    }

    #[test]
    fn hears_a_phrase_of_steady_talking_as_speech() {
        // A settled phrase is mostly talking, with little pause: its own quietest frames are
        // speech, so it can't be its own measure of quiet.
        assert!(has_speech(&speech(3.0), RATE));
        assert!(has_speech(&[speech(3.5), silence(0.3)].concat(), RATE));
    }

    #[test]
    fn settles_at_the_first_pause_after_three_seconds() {
        assert_eq!(
            settle_point(&[speech(2.0), silence(1.0), speech(0.5)].concat(), RATE),
            None
        );
        let audio = [speech(4.0), silence(1.0), speech(2.0)].concat();
        let at = settle_point(&audio, RATE).expect("a pause") as f32 / RATE as f32;
        assert!((4.0..4.7).contains(&at), "settled at {at} s");
        // Still talking: wait.
        assert_eq!(
            settle_point(&[speech(4.0), silence(0.3), speech(2.0)].concat(), RATE),
            None
        );
    }

    #[test]
    fn settles_long_speech_without_a_pause_at_its_quietest() {
        let mut audio = speech(25.0);
        for s in &mut audio[16 * RATE..(16 * RATE + RATE / 4)] {
            *s *= 0.5;
        }
        assert_eq!(settle_point(&speech(15.0), RATE), None);
        let at = settle_point(&audio, RATE).expect("a cut") as f32 / RATE as f32;
        assert!((16.0..16.3).contains(&at), "cut at {at} s");
    }
}
