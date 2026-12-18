//! The Skills section of Settings: each Skill's switch, and the Decision Model and Language
//! Model downloads they need (SPEC → Skills). A Skill is on when its switch is on and its model,
//! if it needs one, is installed; a Skill that is off has no Hotkey and is never chosen.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::download::{self, Archive, DECISION, KEYWORDS, LANGUAGE, LANGUAGE_ID, WHISPER};
use crate::settings::{Skills, Store, Target, Translation};
use crate::summarize::Length;
use crate::{hotkey, listen, models, power, translate};

/// A model a Skill downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// Commands (ADR 0006).
    Decision,
    /// Better Summarize and Explain (ADR 0007).
    Language,
    /// Translate's two models for English and one other language (ADR 0008).
    Translation(translate::Language),
    /// The keyword spotter for Voice Phrases.
    Keywords,
    /// Dictation in languages Parakeet doesn't know, and the language ID that auto-detect uses
    /// (SPEC → Languages).
    Whisper,
}

impl Model {
    /// What it downloads, in order.
    fn archives(self) -> Vec<&'static Archive> {
        match self {
            Model::Decision => vec![&DECISION],
            Model::Language => vec![&LANGUAGE],
            Model::Translation(l) => l.archive().into_iter().collect(),
            Model::Keywords => vec![&KEYWORDS],
            Model::Whisper => vec![&WHISPER, &LANGUAGE_ID],
        }
    }

    fn name(self) -> &'static str {
        self.archives().first().map_or("model", |a| a.name)
    }

    pub fn size(self) -> u64 {
        self.archives().iter().map(|a| a.size).sum()
    }
}

pub fn installed(app: &AppHandle, model: Model) -> bool {
    model.archives().iter().all(|a| models::locate(app, a.dir).is_some())
}

/// Whether a Skill is on: its switch, and its model where it needs one.
pub fn on(app: &AppHandle, skill: Skill) -> bool {
    let settings = app.state::<Store>().get();
    let s = settings.skills;
    // A Model Provider set to answer stands in for the local Language Model.
    let answers = settings.provider.answers && settings.provider.kind.is_some();
    let local = s.language_model && installed(app, Model::Language);
    match skill {
        Skill::Summarize => s.summarize,
        Skill::Better => s.summarize && (answers || local),
        Skill::Explain => s.explain && (answers || local),
        Skill::Command => s.command && installed(app, Model::Decision),
        Skill::Translate => s.translate,
        Skill::VoicePhrases => s.voice_phrases && installed(app, Model::Keywords),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Summarize,
    /// Summarize through the Language Model.
    Better,
    Explain,
    Command,
    /// On without a download; each language downloads the first time it is used or from
    /// Settings.
    Translate,
    /// "Zpeak start", "Zpeak stop" and "Zpeak read" instead of Hotkeys.
    VoicePhrases,
}

/// Whether a Hotkey's target is on. While Zpeak is on, Read Aloud and Dictation always are;
/// while it is off, only the Hotkey that turns it on again is.
pub fn target_on(app: &AppHandle, target: Target) -> bool {
    if target != Target::Power && !power::on(app) {
        return false;
    }
    match target {
        Target::Summarize => on(app, Skill::Summarize),
        Target::Explain => on(app, Skill::Explain),
        Target::Translate => on(app, Skill::Translate),
        Target::DictationOther => app.state::<Store>().get().languages.len() > 1,
        Target::ReadAloud | Target::Dictation | Target::Power => true,
    }
}

/// A download in progress, for the Settings page.
#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    pub model: Model,
    pub read: u64,
    pub total: u64,
}

#[derive(Default)]
pub struct Downloads {
    running: Mutex<Vec<Progress>>,
    cancel: Mutex<HashMap<Model, Arc<AtomicBool>>>,
}

fn cancel_flag(downloads: &Downloads, model: Model) -> Arc<AtomicBool> {
    downloads.cancel.lock().unwrap().entry(model).or_default().clone()
}

/// A Translate language in Settings.
#[derive(Clone, Debug, Serialize)]
pub struct LanguageStatus {
    pub language: translate::Language,
    pub name: &'static str,
    pub installed: bool,
    pub size: u64,
}

/// Everything the Skills section shows.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub switches: Skills,
    pub summary_length: Length,
    pub language_installed: bool,
    pub decision_installed: bool,
    pub language_size: u64,
    pub decision_size: u64,
    pub keywords_installed: bool,
    pub keywords_size: u64,
    pub whisper_installed: bool,
    pub whisper_size: u64,
    pub downloading: Vec<Progress>,
    pub translation: Translation,
    pub languages: Vec<LanguageStatus>,
    /// Dictation's model pass on the Language Model.
    pub local_tidy: bool,
}

#[tauri::command]
pub fn skills_status(app: AppHandle) -> Status {
    let settings = app.state::<Store>().get();
    Status {
        local_tidy: settings.local_tidy,
        switches: settings.skills,
        summary_length: settings.summary_length,
        language_installed: installed(&app, Model::Language),
        decision_installed: installed(&app, Model::Decision),
        language_size: LANGUAGE.size,
        decision_size: DECISION.size,
        keywords_installed: installed(&app, Model::Keywords),
        keywords_size: KEYWORDS.size,
        whisper_installed: installed(&app, Model::Whisper),
        whisper_size: Model::Whisper.size(),
        downloading: app.state::<Downloads>().running.lock().unwrap().clone(),
        translation: settings.translation,
        languages: translate::OTHERS
            .iter()
            .map(|&l| LanguageStatus {
                language: l,
                name: l.name(),
                installed: translate::installed(&app, l),
                size: l.archive().map_or(0, |a| a.size),
            })
            .collect(),
    }
}

/// Sets the switches and brings the Skills' Hotkeys in line with them.
#[tauri::command]
pub fn set_skills(app: AppHandle, skills: Skills) -> Status {
    app.state::<Store>().update(|s| s.skills = skills);
    log::info!("Skills: {skills:?}");
    hotkey::sync_skills(&app);
    listen::sync(&app);
    changed(&app)
}

/// Turning it on turns the Language Model on too; the web view starts the download if needed.
#[tauri::command]
pub fn set_local_tidy(app: AppHandle, on: bool) -> Status {
    app.state::<Store>().update(|s| {
        s.local_tidy = on;
        s.skills.language_model |= on;
    });
    log::info!(
        "Cleanup: tidying with the Language Model {}",
        if on { "on" } else { "off" }
    );
    hotkey::sync_skills(&app);
    changed(&app)
}

#[tauri::command]
pub fn set_translation(app: AppHandle, translation: Translation) -> Status {
    app.state::<Store>().update(|s| s.translation = translation);
    changed(&app)
}

#[tauri::command]
pub fn set_summary_length(app: AppHandle, length: Length) {
    app.state::<Store>().update(|s| s.summary_length = length);
}

/// Downloads `model` into the app's folder unless it is installed or already downloading.
/// Progress and the result arrive as `skills-changed`; errors also as `skill-download-error`.
#[tauri::command]
pub fn skill_download(app: AppHandle, model: Model) {
    let downloads = app.state::<Downloads>();
    {
        let mut running = downloads.running.lock().unwrap();
        if installed(&app, model) || running.iter().any(|p| p.model == model) {
            return;
        }
        running.push(Progress {
            model,
            read: 0,
            total: model.size(),
        });
    }
    let cancel = cancel_flag(&downloads, model);
    cancel.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let downloads = app.state::<Downloads>();
        let result = app.path().app_data_dir().map_err(|e| e.to_string()).and_then(|data| {
            let mut last = Instant::now();
            // Bytes of the archives before this one, so progress runs once from 0 to the total.
            let mut before = 0;
            for archive in model.archives() {
                if models::locate(&app, archive.dir).is_none() {
                    download::install(archive, &data.join("models"), &cancel, |read| {
                        if last.elapsed() > Duration::from_millis(200) {
                            last = Instant::now();
                            for p in downloads
                                .running
                                .lock()
                                .unwrap()
                                .iter_mut()
                                .filter(|p| p.model == model)
                            {
                                p.read = before + read;
                            }
                            changed(&app);
                        }
                    })?;
                }
                before += archive.size;
            }
            Ok(())
        });
        downloads.running.lock().unwrap().retain(|p| p.model != model);
        match result {
            Ok(()) => log::info!("Skills: {} installed", model.name()),
            Err(message) => {
                log::error!("Skills: {} download: {message}", model.name());
                if message != "Cancelled" {
                    // A language download starts from a Hotkey, whose hint said "Downloading":
                    // say where it ended, not only in Settings.
                    if let Model::Translation(language) = model {
                        crate::indicator::hint(
                            &app,
                            &format!("Couldn't download {} for Translate. Try again", language.name()),
                        );
                    }
                    let _ = app.emit("skill-download-error", (model, message));
                }
            }
        }
        hotkey::sync_skills(&app);
        listen::sync(&app);
        changed(&app);
    });
}

#[tauri::command]
pub fn skill_cancel(app: AppHandle, model: Model) {
    cancel_flag(&app.state::<Downloads>(), model).store(true, Ordering::Relaxed);
}

/// Deletes a downloaded model from the app's folder; a bundled or developer copy elsewhere is
/// left alone.
#[tauri::command]
pub fn skill_delete(app: AppHandle, model: Model) -> Result<Status, String> {
    let models = app.path().app_data_dir().map_err(|e| e.to_string())?.join("models");
    for archive in model.archives() {
        let dir = models.join(archive.dir);
        if dir.is_dir() {
            // A loaded model holds the file open; macOS frees it once it unloads.
            std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not delete the model: {e}"))?;
            log::info!("Skills: {} deleted", archive.name);
        }
    }
    hotkey::sync_skills(&app);
    listen::sync(&app);
    Ok(changed(&app))
}

fn changed(app: &AppHandle) -> Status {
    let status = skills_status(app.clone());
    let _ = app.emit("skills-changed", status.clone());
    status
}
