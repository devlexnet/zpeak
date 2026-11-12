//! Read Aloud: Hotkey → Selection → Kokoro → speakers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::cache::Cached;
use crate::console::{self, Status};
use crate::player::{Output, Player};
use crate::settings::Store;
use crate::voice::{Voice, KOKORO_DIR};
use crate::{history, indicator, models, pronounce, selection, summarize, voices};

/// How often the Console's meter hears the output level.
const LEVEL_EVERY: Duration = Duration::from_millis(33);

/// What Read Aloud does with the Selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    #[default]
    AsWritten,
    Summary,
}

pub struct ReadAloud {
    playing: Mutex<Option<Playing>>,
    pub voice: Cached<Voice>,
    output: Output,
}

struct Playing {
    /// The Selection as captured, not what is spoken, so pressing again stops.
    text: String,
    stop: Arc<AtomicBool>,
}

impl ReadAloud {
    pub fn new(app: &AppHandle) -> Self {
        let output = Output::new(app.state::<Store>().get().volume);
        // The audio thread only stores the level; this thread sends it on.
        let (level_app, level) = (app.clone(), output.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(LEVEL_EVERY);
            let playing = level_app
                .try_state::<ReadAloud>()
                .is_some_and(|s| s.playing.lock().unwrap().is_some());
            if playing {
                console::level(&level_app, level.level());
            }
        });
        Self {
            playing: Mutex::new(None),
            voice: Cached::new("Kokoro Voice"),
            output,
        }
    }
}

pub fn set_volume(app: &AppHandle, volume: f32) {
    app.state::<ReadAloud>().output.set_volume(volume);
}

pub fn trigger(app: &AppHandle, skill: Skill) {
    let started = Instant::now();
    // Accessibility can't reliably read Zpeak's own web views, so a Zpeak
    // window (Setup's practice text) sends its Selection back through `read_text`.
    if selection::frontmost().is_some_and(|(pid, _, _)| pid == std::process::id() as i32) {
        if let Some(window) = app
            .webview_windows()
            .into_values()
            .find(|w| w.is_focused().unwrap_or(false))
        {
            let _ = window.emit_to(window.label(), "read-selection", skill);
        }
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = run(&app, started, selection::capture(), skill, None) {
            log::error!("Read Aloud: {err}");
        }
    });
}

/// The Selection in one of Zpeak's own windows, sent back for `read-selection`.
#[tauri::command]
pub fn read_text(app: AppHandle, text: String, skill: Option<Skill>) {
    let text = text.trim().to_owned();
    let app2 = app.clone();
    std::thread::spawn(move || {
        let selection = (!text.is_empty()).then_some(text);
        if let Err(err) = run(&app2, Instant::now(), selection, skill.unwrap_or_default(), None) {
            log::error!("Read Aloud: {err}");
        }
    });
}

/// The Console's Play: resumes when paused, otherwise reads `text` unless
/// something is already playing.
#[tauri::command]
pub fn play(app: AppHandle, text: String) {
    let state = app.state::<ReadAloud>();
    if state.output.paused.swap(false, Ordering::Relaxed) {
        console::status(&app, Status::Speaking);
        return;
    }
    if state.playing.lock().unwrap().is_some() {
        return;
    }
    read_text(app, text, None);
}

/// The Console's Pause; acts on whatever is playing.
#[tauri::command]
pub fn pause(app: AppHandle) {
    let state = app.state::<ReadAloud>();
    if state.playing.lock().unwrap().is_some() {
        let paused = !state.output.paused.fetch_xor(true, Ordering::Relaxed);
        console::status(&app, if paused { Status::Paused } else { Status::Speaking });
    }
}

/// The Console's Stop.
#[tauri::command]
pub fn stop(app: AppHandle) {
    let state = app.state::<ReadAloud>();
    if let Some(current) = state.playing.lock().unwrap().take() {
        current.stop.store(true, Ordering::Relaxed);
        log::info!("Read Aloud: stopped");
    }
    state.output.paused.store(false, Ordering::Relaxed);
    console::status(&app, Status::Ready);
}

/// Speaks a short sample in `voice`, for the Voice and Pronunciation pickers.
#[tauri::command]
pub fn preview(app: AppHandle, text: String, voice: Option<String>) {
    std::thread::spawn(move || {
        if let Err(err) = run(&app, Instant::now(), Some(text), Skill::AsWritten, voice) {
            log::error!("Read Aloud: {err}");
        }
    });
}

/// Reads `text` as if it were the Selection; Setup uses it for its sample.
pub fn say(app: &AppHandle, text: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = run(&app, Instant::now(), Some(text), Skill::AsWritten, None) {
            log::error!("Read Aloud: {err}");
        }
    });
}

/// `voice` overrides the chosen Voice, for previews.
fn run(
    app: &AppHandle,
    started: Instant,
    selection: Option<String>,
    skill: Skill,
    voice: Option<String>,
) -> Result<(), String> {
    let state = app.state::<ReadAloud>();
    let (text, stop) = {
        let mut playing = state.playing.lock().unwrap();
        if let Some(current) = playing.take() {
            current.stop.store(true, Ordering::Relaxed);
            // Pressing again stops; a new Selection replaces what is playing.
            if selection.as_ref().is_none_or(|s| *s == current.text) {
                log::info!("Read Aloud: stopped");
                return Ok(());
            }
        }
        let Some(text) = selection else {
            indicator::hint(app, "No text selected");
            return Ok(());
        };
        let stop = Arc::new(AtomicBool::new(false));
        state.output.paused.store(false, Ordering::Relaxed);
        *playing = Some(Playing {
            text: text.clone(),
            stop: stop.clone(),
        });
        (text, stop)
    };
    log::info!(
        "Read Aloud: {} chars captured in {} ms",
        text.chars().count(),
        started.elapsed().as_millis()
    );

    let spoken = match skill {
        Skill::AsWritten => text,
        Skill::Summary => summary(app, text),
    };
    console::status(app, Status::Speaking);
    let result = speak(app, &spoken, voice, &stop, started);
    let mut playing = state.playing.lock().unwrap();
    // Ended by itself or stopped by the Hotkey; a newer Selection keeps playing.
    if playing.as_ref().is_none_or(|p| Arc::ptr_eq(&p.stop, &stop)) {
        *playing = None;
        state.output.paused.store(false, Ordering::Relaxed);
        console::status(app, Status::Ready);
    }
    result
}

/// Quick Summarize's key sentences, or the whole Selection when it is already short.
/// Only counts are logged, never the text.
fn summary(app: &AppHandle, text: String) -> String {
    let started = Instant::now();
    let length = app.state::<Store>().get().summary_length;
    match summarize::quick(&text, length) {
        Ok(s) => {
            log::info!(
                "Summarize: kept {} of {} sentences in {} ms",
                s.kept,
                s.of,
                started.elapsed().as_millis()
            );
            s.text
        }
        Err(why) => {
            log::info!("Summarize: read as written ({why:?})");
            indicator::hint(
                app,
                match why {
                    summarize::Unsummarized::Short => "Short enough to read in full",
                    summarize::Unsummarized::NoProse => "No sentences to summarize, so reading it all",
                },
            );
            text
        }
    }
}

fn speak(
    app: &AppHandle,
    text: &str,
    voice_name: Option<String>,
    stop: &Arc<AtomicBool>,
    started: Instant,
) -> Result<(), String> {
    let voice = app.state::<ReadAloud>().voice.get_or_load(|| {
        let root = models::locate(app, KOKORO_DIR).ok_or("Kokoro model not found; run scripts/fetch-models.sh")?;
        Voice::load(&root)
    })?;
    let settings = app.state::<Store>().get();
    let (text, used) = pronounce::apply(text, &settings.pronunciations);
    if used.iter().any(|&n| n > 0) {
        let now = history::now_ms();
        history::with(app, |h| {
            for (entry, n) in settings.pronunciations.iter().zip(used).filter(|(_, n)| *n > 0) {
                h.note_use(&entry.word, n, now);
            }
        });
    }
    let speaker = voices::id(app, voice_name.as_deref().unwrap_or(&settings.voice));
    let output = app.state::<ReadAloud>().output.clone();
    let player = Arc::new(Player::start(voice.sample_rate(), stop.clone(), output, move || {
        log::info!(
            "Read Aloud: first audio {} ms after Hotkey",
            started.elapsed().as_millis()
        );
    }));
    let (p, s) = (player.clone(), stop.clone());
    voice.speak(&text, speaker, settings.speed, move |samples| {
        if s.load(Ordering::Relaxed) {
            return false;
        }
        p.push(samples);
        true
    });
    player.finish();
    Ok(())
}
