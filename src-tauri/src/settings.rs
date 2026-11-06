//! User settings, stored as JSON in the app config folder.

use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// What a Hotkey triggers. Only the Actions built so far are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    ReadAloud,
    Dictation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkeys: Vec<(Target, String)>,
    pub vocabulary: Vec<String>,
    /// Read Aloud speed, 1.0 = natural.
    pub speed: f32,
    /// Kokoro speaker id; 3 is af_heart.
    pub voice: i32,
    /// Setup was finished once; until then it opens at launch.
    pub set_up: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: vec![
                (Target::ReadAloud, "Control+Alt+Space".into()),
                (Target::Dictation, "Control+Alt+KeyD".into()),
            ],
            vocabulary: vec!["Zpeak".into()],
            speed: 1.0,
            voice: 3,
            set_up: false,
        }
    }
}

impl Settings {
    pub fn hotkey(&self, target: Target) -> Option<&str> {
        self.hotkeys.iter().find(|(t, _)| *t == target).map(|(_, k)| k.as_str())
    }
}

pub struct Store {
    path: Option<PathBuf>,
    settings: RwLock<Settings>,
}

impl Store {
    pub fn load(app: &AppHandle) -> Self {
        let path = app.path().app_config_dir().ok().map(|d| d.join("settings.json"));
        let settings = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| {
                serde_json::from_str(&s)
                    .map_err(|e| log::warn!("ignoring unreadable settings: {e}"))
                    .ok()
            })
            .unwrap_or_default();
        Self {
            path,
            settings: RwLock::new(settings),
        }
    }

    pub fn get(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    pub fn update(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.write().unwrap();
        change(&mut settings);
        let Some(path) = &self.path else { return };
        let write = std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(path, serde_json::to_string_pretty(&*settings).unwrap()));
        if let Err(err) = write {
            log::error!("could not save settings: {err}");
        }
    }
}

#[tauri::command]
pub fn get_settings(store: tauri::State<'_, Store>) -> Settings {
    store.get()
}

#[tauri::command]
pub fn set_vocabulary(store: tauri::State<'_, Store>, words: Vec<String>) {
    let words = words
        .into_iter()
        .map(|w| w.trim().to_owned())
        .filter(|w| !w.is_empty())
        .collect();
    store.update(|s| s.vocabulary = words);
}

#[tauri::command]
pub fn set_speed(store: tauri::State<'_, Store>, speed: f32) {
    store.update(|s| s.speed = speed.clamp(0.5, 2.0));
}
