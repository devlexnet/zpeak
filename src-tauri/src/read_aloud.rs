//! Read Aloud: Hotkey → Selection → Kokoro → speakers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::cache::Cached;
use crate::player::Player;
use crate::settings::Store;
use crate::voice::{Voice, KOKORO_DIR};
use crate::{indicator, models, selection};

pub struct ReadAloud {
    playing: Mutex<Option<Playing>>,
    pub voice: Cached<Voice>,
}

struct Playing {
    text: String,
    stop: Arc<AtomicBool>,
}

impl Default for ReadAloud {
    fn default() -> Self {
        Self {
            playing: Mutex::new(None),
            voice: Cached::new("Kokoro Voice"),
        }
    }
}

pub fn trigger(app: &AppHandle) {
    let started = Instant::now();
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = run(&app, started, selection::capture()) {
            log::error!("Read Aloud: {err}");
        }
    });
}

/// Reads `text` as if it were the Selection; Setup uses it for its sample.
pub fn say(app: &AppHandle, text: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = run(&app, Instant::now(), Some(text)) {
            log::error!("Read Aloud: {err}");
        }
    });
}

fn run(app: &AppHandle, started: Instant, selection: Option<String>) -> Result<(), String> {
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

    let result = speak(app, &text, &stop, started);
    let mut playing = state.playing.lock().unwrap();
    if playing.as_ref().is_some_and(|p| Arc::ptr_eq(&p.stop, &stop)) {
        *playing = None;
    }
    result
}

fn speak(app: &AppHandle, text: &str, stop: &Arc<AtomicBool>, started: Instant) -> Result<(), String> {
    let voice = app.state::<ReadAloud>().voice.get_or_load(|| {
        let root = models::locate(app, KOKORO_DIR).ok_or("Kokoro model not found; run scripts/fetch-models.sh")?;
        Voice::load(&root)
    })?;
    let settings = app.state::<Store>().get();
    let player = Arc::new(Player::start(voice.sample_rate(), stop.clone(), move || {
        log::info!(
            "Read Aloud: first audio {} ms after Hotkey",
            started.elapsed().as_millis()
        );
    }));
    let (p, s) = (player.clone(), stop.clone());
    voice.speak(text, settings.voice, settings.speed, move |samples| {
        if s.load(Ordering::Relaxed) {
            return false;
        }
        p.push(samples);
        true
    });
    player.finish();
    Ok(())
}
