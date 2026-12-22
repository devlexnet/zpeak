//! User settings, stored as JSON in the app config folder.

use std::path::PathBuf;
use std::sync::RwLock;

use crate::translate::Language;
use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter, Manager};

/// What a Hotkey triggers. Only the Actions built so far are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    ReadAloud,
    Dictation,
    /// Read Aloud's Summarize Skill.
    Summarize,
    /// Read Aloud's Explain Skill.
    Explain,
    /// Read Aloud's Translate Skill.
    Translate,
    /// Dictation in the user's second language (SPEC → Languages); on while there is one.
    DictationOther,
    /// Turns Zpeak off and on (SPEC → Off switch); the one Hotkey that works while it is off.
    Power,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Off: no microphone, and no Hotkeys but the one that turns Zpeak on again.
    pub enabled: bool,
    pub hotkeys: Vec<(Target, String)>,
    pub vocabulary: Vec<String>,
    /// Read Aloud speed, 1.0 = natural.
    pub speed: f32,
    /// Read Aloud volume, 1.0 = as synthesised, up to 1.5.
    pub volume: f32,
    /// The Kokoro Voice's name, e.g. "af_heart".
    #[serde(deserialize_with = "voice_name")]
    pub voice: String,
    pub pronunciations: Vec<Pronunciation>,
    /// Dictation History is opt-in.
    pub history: bool,
    pub retention: Retention,
    /// Setup was finished once; until then it opens at launch.
    pub set_up: bool,
    /// The chosen microphone's name; None picks one automatically.
    pub microphone: Option<String>,
    /// A Dictation starting with this word is an Instruction.
    pub wake_word: String,
    pub summary_length: crate::summarize::Length,
    pub skills: Skills,
    pub translation: Translation,
    /// Dictation types each settled phrase while the user is still talking.
    pub type_live: bool,
    /// What to say instead of pressing a Hotkey, when the Voice Phrases Skill is on.
    pub phrases: Phrases,
    /// Where on the screen the Listening Indicator shows.
    pub indicator: Place,
    /// Read Aloud reads what was copied in the last few seconds when nothing is marked, for
    /// terminals that draw their own selection (herdr, tmux mouse mode). Off: never the clipboard.
    pub read_copied: bool,
    /// Check GitHub for a newer Zpeak once a day (only in builds with the updater key).
    pub check_updates: bool,
    /// The user's own Commands ("Zpeak, standup").
    pub commands: Vec<crate::own_commands::OwnCommand>,
    /// The Model Provider; its key is in the Keychain, never here.
    pub provider: crate::provider::Provider,
    /// The languages the user dictates in, as Whisper codes; the first is the main one and the
    /// second has its own Hotkey.
    pub languages: Vec<String>,
    /// The Dictation Hotkey's language: one of `languages`, or "auto".
    pub dictation_language: String,
    /// How formally Dictation writes in each group of apps.
    pub styles: crate::polish::Styles,
    /// Spell names and terms like the text around the Insertion Point (read on this Mac only).
    pub screen_context: bool,
    /// Add a word the user corrects after Dictation typed it to the Vocabulary.
    pub learn_words: bool,
    /// Tidy Dictation with this Mac's Language Model, when no Model Provider does it.
    pub local_tidy: bool,
}

/// A corner or edge of the screen's usable area (inside the menu bar and the Dock).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

/// The Voice Phrases (SPEC → Voice Phrases).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phrases {
    /// Starts Dictation.
    pub start: String,
    /// Finishes Dictation, or stops Read Aloud.
    pub stop: String,
    /// Reads the Selection aloud.
    pub read: String,
}

impl Default for Phrases {
    fn default() -> Self {
        Self {
            start: "Zpeak start".into(),
            stop: "Zpeak stop".into(),
            read: "Zpeak read".into(),
        }
    }
}

/// Translate's languages (GLOSSARY: Target Language, Fallback Language).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Translation {
    pub target: Language,
    /// Used instead when the text is already in the Target Language.
    pub fallback: Language,
    /// Dictation types every Dictation in this language ("Type in: Spanish"); None types as said.
    pub type_in: Option<Language>,
}

impl Default for Translation {
    fn default() -> Self {
        Self {
            target: Language::En,
            fallback: Language::Es,
            type_in: None,
        }
    }
}

/// The Skills' switches in Settings. A Skill whose model is missing stays off whatever its
/// switch says (see `skills::on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skills {
    pub summarize: bool,
    pub explain: bool,
    pub translate: bool,
    pub command: bool,
    /// The shared Language Model: Better Summarize and Explain.
    pub language_model: bool,
    /// Voice Phrases keep the microphone open, so they are off until the user turns them on.
    pub voice_phrases: bool,
}

impl Default for Skills {
    fn default() -> Self {
        Self {
            summarize: true,
            explain: true,
            translate: true,
            command: true,
            language_model: true,
            voice_phrases: false,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            hotkeys: vec![
                (Target::ReadAloud, "Control+Alt+KeyR".into()),
                (Target::Dictation, "Control+Alt+KeyS".into()),
                (Target::Summarize, "Control+Alt+KeyM".into()),
                (Target::Explain, "Control+Alt+KeyX".into()),
                (Target::Translate, "Control+Alt+KeyL".into()),
                (Target::DictationOther, "Control+Alt+KeyN".into()),
                (Target::Power, "Control+Alt+KeyZ".into()),
            ],
            vocabulary: vec!["Zpeak".into()],
            speed: 1.0,
            volume: 1.0,
            voice: crate::voices::DEFAULT.into(),
            pronunciations: Vec::new(),
            history: false,
            retention: Retention::default(),
            set_up: false,
            microphone: None,
            wake_word: "Zpeak".into(),
            summary_length: Default::default(),
            skills: Skills::default(),
            translation: Translation::default(),
            type_live: true,
            phrases: Phrases::default(),
            indicator: Place::default(),
            read_copied: false,
            check_updates: true,
            commands: Vec::new(),
            provider: Default::default(),
            languages: vec!["en".into()],
            dictation_language: "en".into(),
            styles: crate::polish::Styles::default(),
            screen_context: true,
            learn_words: true,
            local_tidy: false,
        }
    }
}

/// A word or phrase and how Read Aloud should say it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pronunciation {
    pub word: String,
    pub say: String,
    #[serde(default)]
    pub match_case: bool,
}

/// How long History keeps a Dictation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Retention {
    Week,
    #[default]
    Month,
    Year,
    Forever,
}

impl Retention {
    pub fn days(self) -> Option<u64> {
        match self {
            Retention::Week => Some(7),
            Retention::Month => Some(30),
            Retention::Year => Some(365),
            Retention::Forever => None,
        }
    }
}

/// Before 0.2 the Voice was stored as Kokoro's speaker id, and only 3
/// (af_heart) was ever offered; any number becomes the default Voice.
fn voice_name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Name(String),
        Id(serde::de::IgnoredAny),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Name(name) => name,
        Stored::Id(_) => crate::voices::DEFAULT.into(),
    })
}

impl Settings {
    pub fn hotkey(&self, target: Target) -> Option<&str> {
        self.hotkeys.iter().find(|(t, _)| *t == target).map(|(_, k)| k.as_str())
    }

    /// Settings saved before a Hotkey existed get its default keys, unless the user has
    /// already given those keys to another Hotkey.
    fn add_new_hotkeys(&mut self) {
        for (target, keys) in Settings::default().hotkeys {
            let taken = self.hotkeys.iter().any(|(_, k)| k.eq_ignore_ascii_case(&keys));
            if self.hotkey(target).is_none() && !taken {
                self.hotkeys.push((target, keys));
            }
        }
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
            .map(|mut s: Settings| {
                s.add_new_hotkeys();
                s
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

#[tauri::command]
pub fn set_volume(app: AppHandle, volume: f32) {
    let volume = volume.clamp(0.0, 1.5);
    app.state::<Store>().update(|s| s.volume = volume);
    crate::read_aloud::set_volume(&app, volume);
}

#[tauri::command]
pub fn set_voice(store: tauri::State<'_, Store>, voice: String) {
    store.update(|s| s.voice = voice);
}

#[tauri::command]
pub fn set_pronunciations(store: tauri::State<'_, Store>, entries: Vec<Pronunciation>) -> Result<(), String> {
    if let Some(bad) = entries.iter().find(|p| !crate::pronounce::matchable(&p.word)) {
        return Err(format!(
            "\"{}\" has symbols Read Aloud can't match yet. Use letters, digits and spaces.",
            bad.word.trim()
        ));
    }
    for p in &entries {
        if let Some(ipa) = crate::pronounce::in_phonemes(&p.say) {
            crate::pronounce::phonemes(ipa, false).map_err(crate::pronounce::unknown)?;
        }
    }
    let entries = entries
        .into_iter()
        .map(|p| Pronunciation {
            word: p.word.split_whitespace().collect::<Vec<_>>().join(" "),
            say: p.say.trim().to_owned(),
            match_case: p.match_case,
        })
        .filter(|p| !p.word.is_empty() && !p.say.is_empty())
        .collect();
    store.update(|s| s.pronunciations = entries);
    Ok(())
}

#[derive(Serialize)]
pub struct Microphones {
    /// The user's choice; None is automatic.
    chosen: Option<String>,
    /// The microphone that recording would use now.
    current: Option<String>,
    names: Vec<String>,
}

#[tauri::command]
pub fn microphones(store: tauri::State<'_, Store>) -> Microphones {
    let chosen = store.get().microphone;
    Microphones {
        current: crate::mic::current(chosen.as_deref()),
        chosen,
        names: crate::mic::names(),
    }
}

#[tauri::command]
pub fn set_microphone(app: AppHandle, name: Option<String>) {
    app.state::<Store>().update(|s| s.microphone = name);
    // Voice Phrases listen on the chosen microphone too.
    crate::listen::restart(&app);
}

/// Moves the Listening Indicator, and shows it there for a moment.
#[tauri::command]
pub fn set_indicator_place(app: AppHandle, place: Place) {
    app.state::<Store>().update(|s| s.indicator = place);
    crate::indicator::hint(&app, "Zpeak shows here");
}

/// Sets the languages the user dictates in and the Dictation Hotkey's language; returns them as
/// kept (known, once each, the choice still among them).
#[tauri::command]
pub fn set_languages(app: AppHandle, languages: Vec<String>, chosen: String) -> (Vec<String>, String) {
    let (languages, chosen) = crate::languages::tidy(&languages, &chosen);
    let (l, c) = (languages.clone(), chosen.clone());
    app.state::<Store>().update(|s| {
        s.languages = l;
        s.dictation_language = c;
    });
    log::info!("Dictation languages: {languages:?}, Hotkey in {chosen}");
    languages_changed(&app);
    (languages, chosen)
}

#[tauri::command]
pub fn set_dictation_language(app: AppHandle, language: String) {
    choose_dictation_language(&app, &language);
}

/// The Dictation Hotkey's language, from Settings or the Tray.
pub fn choose_dictation_language(app: &AppHandle, language: &str) {
    let languages = app.state::<Store>().get().languages;
    set_languages(app.clone(), languages, language.to_owned());
}

/// The second language's Hotkey comes and goes with it; the Tray and an open Console follow.
fn languages_changed(app: &AppHandle) {
    crate::hotkey::sync_skills(app);
    crate::tray::sync_languages(app);
    let _ = app.emit("languages-changed", ());
}

#[tauri::command]
pub fn set_check_updates(store: tauri::State<'_, Store>, on: bool) {
    store.update(|s| s.check_updates = on);
}

#[tauri::command]
pub fn set_own_commands(
    store: tauri::State<'_, Store>,
    commands: Vec<crate::own_commands::OwnCommand>,
) -> Result<(), String> {
    let commands = crate::own_commands::tidy(commands)?;
    store.update(|s| s.commands = commands);
    Ok(())
}

#[tauri::command]
pub fn set_provider(store: tauri::State<'_, Store>, provider: crate::provider::Provider) {
    store.update(|s| s.provider = provider);
}

/// Saves the key straight into the Keychain; it is never sent back to the web view.
#[tauri::command]
pub fn set_provider_key(kind: crate::provider::Kind, key: String) -> Result<(), String> {
    crate::provider::set_key(kind, &key)
}

/// The models an Ollama server has pulled, for the Model field's suggestions.
#[tauri::command]
pub async fn ollama_models(url: String) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let base = if url.trim().is_empty() {
            crate::provider::Kind::Ollama.default_url().to_owned()
        } else {
            url.trim().to_owned()
        };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(3)))
            .build()
            .into();
        let body = agent
            .get(&format!("{}/api/tags", base.trim_end_matches('/')))
            .call()
            .ok()
            .and_then(|r| r.into_body().read_to_string().ok())
            .unwrap_or_default();
        serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("models").and_then(|m| m.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(str::to_owned))
            .filter(|n| !n.contains("embed"))
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub fn provider_has_key(kind: crate::provider::Kind) -> bool {
    crate::provider::key(kind).is_some()
}

/// Sends a short test request; how long it took, or why it failed.
#[tauri::command]
pub async fn test_provider(provider: crate::provider::Provider) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let key = provider.kind.filter(|k| k.takes_key()).and_then(crate::provider::key);
        let ask = crate::provider::Ask {
            system: "Reply with the single word OK.",
            user: "Test",
            max_tokens: 16,
            quick: true,
        };
        crate::provider::complete(&provider, key.as_deref(), &ask, std::time::Duration::from_secs(30))
            .map(|_| started.elapsed().as_millis() as u64)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn set_read_copied(store: tauri::State<'_, Store>, on: bool) {
    store.update(|s| s.read_copied = on);
    crate::selection::watch_clipboard(on && store.get().enabled);
}

#[tauri::command]
pub fn set_type_live(store: tauri::State<'_, Store>, on: bool) {
    store.update(|s| s.type_live = on);
}

#[tauri::command]
pub fn set_styles(store: tauri::State<'_, Store>, styles: crate::polish::Styles) {
    store.update(|s| s.styles = styles);
}

#[tauri::command]
pub fn set_screen_context(store: tauri::State<'_, Store>, on: bool) {
    store.update(|s| s.screen_context = on);
}

#[tauri::command]
pub fn set_learn_words(store: tauri::State<'_, Store>, on: bool) {
    store.update(|s| s.learn_words = on);
}

/// Saves the Voice Phrases after checking the keyword spotter can listen for them.
#[tauri::command]
pub fn set_phrases(app: AppHandle, phrases: Phrases) -> Result<Phrases, String> {
    let tidy = |p: &str| p.split_whitespace().collect::<Vec<_>>().join(" ");
    let phrases = Phrases {
        start: tidy(&phrases.start),
        stop: tidy(&phrases.stop),
        read: tidy(&phrases.read),
    };
    crate::listen::check(&[&phrases.start, &phrases.stop, &phrases.read])?;
    app.state::<Store>().update(|s| s.phrases = phrases.clone());
    crate::listen::restart(&app);
    Ok(phrases)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings file written by 0.1, as found on the first test Mac.
    const V0_1: &str = r#"{
  "hotkeys": [["read_aloud", "Mouse5"], ["dictation", "Mouse4"]],
  "vocabulary": ["Zpeak"],
  "speed": 1.0,
  "voice": 3,
  "set_up": true,
  "microphone": null
}"#;

    #[test]
    fn loads_0_1_settings_without_losing_anything() {
        let s: Settings = serde_json::from_str(V0_1).unwrap();
        assert_eq!(s.hotkey(Target::ReadAloud), Some("Mouse5"));
        assert_eq!(s.hotkey(Target::Dictation), Some("Mouse4"));
        assert_eq!(s.vocabulary, ["Zpeak"]);
        assert!(s.set_up);
        assert!(s.enabled, "an update never turns Zpeak off");
        assert_eq!(s.microphone, None);
        assert_eq!(s.voice, "af_heart");
        assert_eq!(s.volume, 1.0);
        assert!(!s.history);
        assert_eq!(s.retention, Retention::Month);
    }

    #[test]
    fn older_settings_get_new_hotkeys_unless_their_keys_are_taken() {
        let mut s: Settings = serde_json::from_str(V0_1).unwrap();
        s.add_new_hotkeys();
        assert_eq!(s.hotkey(Target::Summarize), Some("Control+Alt+KeyM"));
        assert_eq!(s.hotkey(Target::ReadAloud), Some("Mouse5"));

        let mut s: Settings =
            serde_json::from_str(r#"{"hotkeys": [["read_aloud", "control+alt+KeyM"], ["dictation", "Mouse4"]]}"#)
                .unwrap();
        s.add_new_hotkeys();
        assert_eq!(s.hotkey(Target::Summarize), None);
        assert_eq!(s.hotkey(Target::Explain), Some("Control+Alt+KeyX"));
        assert_eq!(s.hotkey(Target::DictationOther), Some("Control+Alt+KeyN"));
        assert_eq!(s.hotkey(Target::Power), Some("Control+Alt+KeyZ"));
        assert_eq!(s.hotkeys.len(), 6);
    }

    #[test]
    fn voice_round_trips_by_name() {
        let s = Settings {
            voice: "am_michael".into(),
            ..Default::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.voice, "am_michael");
    }
}
