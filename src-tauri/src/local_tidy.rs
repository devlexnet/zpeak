//! The Cleanup model pass on Zpeak's own Language Model (ADR 0007), for users without a Model
//! Provider: the same prompt and guard, in process, off by default. Nothing leaves the Mac.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::language_model::{LanguageModel, LANGUAGE_DIR, MODEL_FILE};
use crate::provider::{self, CLEANUP_WITHIN};
use crate::read_aloud::ReadAloud;
use crate::settings::{Settings, Store};
use crate::{models, skills};

/// Whether this Mac's Language Model tidies Dictation: chosen, installed, and no Model Provider
/// doing it already.
pub fn on(app: &AppHandle, settings: &Settings) -> bool {
    settings.local_tidy
        && settings.skills.language_model
        && !(settings.provider.cleanup && settings.provider.kind.is_some())
        && skills::installed(app, skills::Model::Language)
}

/// Loads the model while the user talks: a cold load takes seconds, past the Cleanup limit.
pub fn warm(app: &AppHandle) {
    if !on(app, &app.state::<Store>().get()) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let mut cold = false;
        match load(&app, || cold = true) {
            // The first answer after a load is slow, as the GPU's programs are made then.
            Ok(model) if cold => {
                let _ = model.generate("Reply with OK.", "OK", 1, &AtomicBool::new(false), |_| true);
            }
            Ok(_) => {}
            Err(err) => log::error!("Cleanup: {err}"),
        }
    });
}

fn load(app: &AppHandle, loading: impl FnOnce()) -> Result<Arc<LanguageModel>, String> {
    let root = models::locate(app, LANGUAGE_DIR).ok_or("the Language Model isn't installed")?;
    let cache = app.state::<ReadAloud>().language.clone();
    cache.get_or_load(|| {
        loading();
        LanguageModel::load(&root.join(LANGUAGE_DIR).join(MODEL_FILE))
    })
}

/// The model's version of `text` when it comes in time and the guard accepts it, None to keep
/// the on-device text.
pub fn cleanup(app: &AppHandle, vocabulary: &[String], text: &str) -> Option<String> {
    if text.split_whitespace().count() < provider::CLEANUP_FROM_WORDS {
        return None;
    }
    let started = Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let (app, system, message) = (
        app.clone(),
        provider::cleanup_prompt(vocabulary),
        provider::cleanup_message(text),
    );
    let (stopped, room) = (stop.clone(), provider::cleanup_tokens(text) as usize);
    // On its own thread, as the model may still be loading.
    std::thread::spawn(move || {
        let result = load(&app, || {}).and_then(|model| {
            model
                .generate(&system, &message, room, &stopped, |_| true)
                .map_err(|e| e.to_string())
        });
        let _ = tx.send(result);
    });
    let result = rx.recv_timeout(CLEANUP_WITHIN).unwrap_or_else(|_| {
        stop.store(true, Ordering::Relaxed);
        Err("the Language Model took too long".into())
    });
    provider::accept("the Language Model", text, result, started)
}
