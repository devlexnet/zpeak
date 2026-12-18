//! Read Aloud: Hotkey → Selection → Kokoro → speakers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::cache::Cached;
use crate::console::{self, Status};
use crate::language_model::{Failure, LanguageModel, Task, LANGUAGE_DIR, MODEL_FILE};
use crate::player::{Output, Player};
use crate::settings::Store;
use crate::translate::{self, Language};
use crate::voice::{Voice, KOKORO_DIR};
use crate::{history, indicator, models, power, pronounce, selection, skills, spoken, summarize, voices};

/// How often the Console's meter hears the output level.
const LEVEL_EVERY: Duration = Duration::from_millis(33);

/// What Read Aloud does with the Selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    #[default]
    AsWritten,
    Summary,
    /// What the Selection is or means; needs the Language Model.
    Explain,
    /// The Selection in the Target Language (ADR 0008).
    Translate,
    /// Phonemes as they are, to hear a Pronunciation before saving it.
    Sounds,
}

pub struct ReadAloud {
    playing: Mutex<Option<Playing>>,
    pub voice: Cached<Voice>,
    /// Better Summarize's Language Model, when it is installed.
    pub language: Arc<Cached<LanguageModel>>,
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
            language: Arc::new(Cached::new("Language Model")),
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
pub fn play(app: AppHandle, text: String, skill: Option<Skill>) {
    if !power::on(&app) {
        return indicator::hint(&app, power::OFF);
    }
    let state = app.state::<ReadAloud>();
    if state.output.paused.swap(false, Ordering::Relaxed) {
        console::status(&app, Status::Speaking);
        return;
    }
    if state.playing.lock().unwrap().is_some() {
        return;
    }
    read_text(app, text, skill);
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

/// Whether Read Aloud is speaking, or about to.
pub fn playing(app: &AppHandle) -> bool {
    app.state::<ReadAloud>().playing.lock().unwrap().is_some()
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

/// Plays a Pronunciation written in phonemes ("/ˈɔynəs/"), or says which sign it doesn't know.
#[tauri::command]
pub fn preview_phonemes(app: AppHandle, say: String) -> Result<(), String> {
    let british = crate::british::is_british(&app.state::<Store>().get().voice);
    let sounds = pronounce::phonemes(&say, british).map_err(pronounce::unknown)?;
    std::thread::spawn(move || {
        if let Err(err) = run(&app, Instant::now(), Some(sounds), Skill::Sounds, None) {
            log::error!("Read Aloud: {err}");
        }
    });
    Ok(())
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

    console::status(app, Status::Speaking);
    if skill != Skill::AsWritten {
        // Until the first audio, which shows Speaking again.
        crate::tray::show(app, crate::tray::State::Thinking);
    }
    let result = match skill {
        Skill::AsWritten => {
            console::result(app, None);
            let language = written_in(&text);
            speak_in(app, language, std::iter::once(text), voice, &stop, started, false)
        }
        Skill::Sounds => sound_out(app, &text, &stop, started),
        Skill::Summary => match summary(app, text, &stop) {
            Spoken::All(text) => {
                let language = written_in(&text);
                speak_in(app, language, std::iter::once(text), voice, &stop, started, false)
            }
            Spoken::Quick(text) => {
                console::result(app, Some(("Summary", &text)));
                let language = written_in(&text);
                speak_in(app, language, std::iter::once(text), voice, &stop, started, false)
            }
            Spoken::Better(sentences) => speak(app, shown(app, "Summary", sentences), voice, &stop, started, true),
        },
        Skill::Explain => match explain(app, text, &stop) {
            Some(sentences) => speak(app, shown(app, "Explained", sentences), voice, &stop, started, true),
            None => Ok(()),
        },
        Skill::Translate => match translated(app, &text) {
            Some((language, text)) if language == Language::En || rules(language).is_some() => {
                console::result(app, Some((&format!("In {}", language.name()), &text)));
                speak_in(app, language, std::iter::once(text), voice, &stop, started, false)
            }
            // A language Zpeak has no spelling rules for (ADR 0008): the Console shows it.
            Some((language, text)) => {
                // Say why it is silent where the user is looking, not only on the Indicator.
                let label = format!("In {}: not spoken, Zpeak can't speak it yet", language.name());
                console::result(app, Some((&label, &text)));
                if let Err(err) = console::open(app, None) {
                    log::error!("Translate: could not open the Console: {err}");
                }
                indicator::hint(
                    app,
                    &format!(
                        "Zpeak can't speak {} yet: the translation is in the Console",
                        language.name()
                    ),
                );
                Ok(())
            }
            None => Ok(()),
        },
    };
    let mut playing = state.playing.lock().unwrap();
    // Ended by itself or stopped by the Hotkey; a newer Selection keeps playing.
    if playing.as_ref().is_none_or(|p| Arc::ptr_eq(&p.stop, &stop)) {
        *playing = None;
        state.output.paused.store(false, Ordering::Relaxed);
        console::status(app, Status::Ready);
    }
    result
}

enum Spoken {
    /// The Selection as written, as it is already short or has no sentences.
    All(String),
    /// Quick Summarize's key sentences.
    Quick(String),
    /// Better Summarize's sentences, arriving as the Language Model writes them.
    Better(std::sync::mpsc::Receiver<String>),
}

/// What Summarize speaks: the whole Selection when it is already short; else Better's sentences
/// when the Language Model is installed, falling back to Quick's if it fails before its first
/// sentence. Only counts and timings are logged, never the text.
fn summary(app: &AppHandle, text: String, stop: &Arc<AtomicBool>) -> Spoken {
    let started = Instant::now();
    let length = app.state::<Store>().get().summary_length;
    let quick = match summarize::quick(&text, length) {
        Ok(s) => s,
        Err(why) => {
            log::info!("Summarize: read as written ({why:?})");
            indicator::hint(
                app,
                match why {
                    summarize::Unsummarized::Short => "Short enough to read in full",
                    summarize::Unsummarized::NoProse => "No sentences to summarize, so reading it all",
                },
            );
            return Spoken::All(text);
        }
    };
    if !skills::on(app, skills::Skill::Better) {
        log::info!(
            "Summarize: Quick kept {} of {} sentences in {} ms",
            quick.kept,
            quick.of,
            started.elapsed().as_millis()
        );
        return Spoken::Quick(quick.text);
    }

    match from_model(app, Task::Summarize(length), text, stop, started) {
        Some(sentences) => Spoken::Better(sentences),
        None if stop.load(Ordering::Relaxed) => Spoken::All(String::new()),
        None => {
            log::info!(
                "Summarize: falling back to Quick, {} of {} sentences",
                quick.kept,
                quick.of
            );
            Spoken::Quick(quick.text)
        }
    }
}

/// Explain's sentences, or None when the Language Model is missing or failed (the Listening
/// Indicator says which). Only counts and timings are logged, never the text.
/// The Selection in the Target Language, or the Fallback Language when it is already in the
/// Target Language; None after telling the user why not. Starts a missing language's download.
fn translated(app: &AppHandle, text: &str) -> Option<(Language, String)> {
    if !skills::on(app, skills::Skill::Translate) {
        indicator::hint(app, "Translate is off: turn it on in Settings → Skills");
        return None;
    }
    let Some(from) = translate::detect(text) else {
        indicator::hint(
            app,
            "Couldn't tell the language. Translate knows English, Spanish, French, Italian and Portuguese",
        );
        return None;
    };
    let languages = app.state::<Store>().get().translation;
    let to = if from == languages.target {
        languages.fallback
    } else {
        languages.target
    };
    if from == to {
        indicator::hint(app, &format!("Already in {}", to.name()));
        return None;
    }
    let started = Instant::now();
    match translate::translate(app, text, from, to) {
        Ok(out) => {
            log::info!(
                "Translate: {}→{} in {} ms",
                from.code(),
                to.code(),
                started.elapsed().as_millis()
            );
            Some((to, out))
        }
        Err(translate::Failure::Missing(language)) => {
            skills::skill_download(app.clone(), skills::Model::Translation(language));
            indicator::hint(
                app,
                &format!("Downloading {} for Translate. Try again in a moment", language.name()),
            );
            None
        }
        Err(translate::Failure::Other(err)) => {
            log::error!("Translate: {err}");
            indicator::hint(app, "Couldn't translate that. Try again");
            None
        }
    }
}

fn explain(app: &AppHandle, text: String, stop: &Arc<AtomicBool>) -> Option<std::sync::mpsc::Receiver<String>> {
    if !skills::on(app, skills::Skill::Explain) {
        log::info!("Explain: off, or the Language Model is not installed");
        indicator::hint(app, "Explain needs the Language Model: turn it on in Settings → Skills");
        return None;
    }
    let sentences = from_model(app, Task::Explain, text, stop, Instant::now());
    if sentences.is_none() && !stop.load(Ordering::Relaxed) {
        indicator::hint(app, "Couldn't explain that. Try again");
    }
    sentences
}

/// Runs `task` on the Language Model on its own thread and hands back its sentences as they
/// are written, so the second is written while the first is heard. Waits for the first
/// sentence, showing the Listening Indicator working meanwhile; None if the model is missing,
/// fails or is stopped before it. Once a sentence is out, a later failure just ends the answer.
fn from_model(
    app: &AppHandle,
    task: Task,
    text: String,
    stop: &Arc<AtomicBool>,
    started: Instant,
) -> Option<std::sync::mpsc::Receiver<String>> {
    let provider = app.state::<Store>().get().provider;
    if provider.answers && provider.kind.is_some() {
        return from_provider(app, provider, task, text, stop, started);
    }
    let root = models::locate(app, LANGUAGE_DIR)?;
    let name = match task {
        Task::Summarize(_) => "Summarize",
        Task::Explain => "Explain",
    };
    indicator::working(app);
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (first_tx, first_rx) = std::sync::mpsc::channel::<bool>();
    let cache = app.state::<ReadAloud>().language.clone();
    let writing = stop.clone();
    std::thread::spawn(move || {
        let model = match cache.get_or_load(|| LanguageModel::load(&root.join(LANGUAGE_DIR).join(MODEL_FILE))) {
            Ok(model) => model,
            Err(err) => {
                log::error!("{name}: {err}");
                let _ = first_tx.send(false);
                return;
            }
        };
        let mut count = 0;
        let result = model.answer(task, &text, &writing, |sentence| {
            if count == 0 {
                log::info!(
                    "{name}: first sentence {} ms after the Hotkey",
                    started.elapsed().as_millis()
                );
                let _ = first_tx.send(true);
            }
            count += 1;
            let _ = tx.send(sentence);
        });
        match result {
            Ok(n) => log::info!(
                "{name}: spoke {n} sentences, written in {} ms",
                started.elapsed().as_millis()
            ),
            Err(Failure::Stopped) => log::info!("{name}: stopped while writing"),
            Err(err) => log::error!("{name}: Language Model failed after {count} sentences: {err}"),
        }
        if count == 0 {
            let _ = first_tx.send(false);
        }
    });
    // The Voice loads while the model writes, so a cold Voice adds nothing to the wait.
    if let Err(err) = load_voice(app) {
        log::error!("Read Aloud: {err}");
    }
    if first_rx.recv().unwrap_or(false) {
        Some(rx)
    } else {
        indicator::hide(app);
        None
    }
}

/// Like `from_model`, through the Model Provider: one request, then its sentences in order.
/// More of the Selection fits than the local model takes, and the answer may run longer.
fn from_provider(
    app: &AppHandle,
    provider: crate::provider::Provider,
    task: Task,
    text: String,
    stop: &Arc<AtomicBool>,
    started: Instant,
) -> Option<std::sync::mpsc::Receiver<String>> {
    let name = match task {
        Task::Summarize(_) => "Summarize",
        Task::Explain => "Explain",
    };
    indicator::working(app);
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (first_tx, first_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let stopped = stop.clone();
    let panel_app = app.clone();
    std::thread::spawn(move || {
        let key = provider.kind.filter(|k| k.takes_key()).and_then(crate::provider::key);
        let system = task.system();
        let input = task.input(&text, PROVIDER_SENTENCES);
        let ask = crate::provider::Ask {
            system: &system,
            user: &input,
            max_tokens: 4000,
            quick: false,
        };
        let answer = match crate::provider::complete(&provider, key.as_deref(), &ask, PROVIDER_WITHIN) {
            Ok(answer) => answer,
            Err(err) => {
                log::warn!("{name}: the Model Provider failed: {err}");
                let _ = first_tx.send(Err(err));
                return;
            }
        };
        if stopped.load(Ordering::Relaxed) {
            let _ = first_tx.send(Err(String::new()));
            return;
        }
        let mut stream = crate::summarize::SentenceStream::default();
        let mut sentences = stream.push(&answer);
        sentences.extend(stream.finish());
        let sentences: Vec<String> = sentences
            .iter()
            .filter_map(|s| crate::summarize::tidy(s))
            .take(task.most() * 2)
            .collect();
        log::info!(
            "{name}: the Model Provider answered {} sentences {} ms after the Hotkey",
            sentences.len(),
            started.elapsed().as_millis()
        );
        if !sentences.is_empty() {
            let label = match task {
                Task::Summarize(_) => "Summary",
                Task::Explain => "Explain",
            };
            crate::result_panel::show(&panel_app, label, &sentences.join(" "));
        }
        let _ = first_tx.send(if sentences.is_empty() {
            Err("the answer was empty".into())
        } else {
            Ok(())
        });
        for s in sentences {
            let _ = tx.send(s);
        }
    });
    if let Err(err) = load_voice(app) {
        log::error!("Read Aloud: {err}");
    }
    match first_rx.recv() {
        Ok(Ok(())) => Some(rx),
        Ok(Err(err)) if !err.is_empty() => {
            indicator::hint(app, &format!("Model Provider: {err}"));
            None
        }
        _ => {
            indicator::hide(app);
            None
        }
    }
}

/// How much of the Selection goes to the Model Provider, in sentences, and how long an answer
/// may take.
const PROVIDER_SENTENCES: usize = 400;
const PROVIDER_WITHIN: std::time::Duration = std::time::Duration::from_secs(45);

/// Passes each sentence on to be spoken, showing it on the Console screen as it starts.
fn shown(
    app: &AppHandle,
    label: &'static str,
    sentences: std::sync::mpsc::Receiver<String>,
) -> impl Iterator<Item = String> {
    let app = app.clone();
    let mut so_far = String::new();
    sentences.into_iter().inspect(move |s| {
        if !so_far.is_empty() {
            so_far.push(' ');
        }
        so_far.push_str(s);
        console::result(&app, Some((label, &so_far)));
    })
}

fn load_voice(app: &AppHandle) -> Result<Arc<Voice>, String> {
    app.state::<ReadAloud>().voice.get_or_load(|| {
        let root = models::locate(app, KOKORO_DIR).ok_or("Kokoro model not found; run scripts/fetch-models.sh")?;
        Voice::load(&root)
    })
}

/// Speaks `parts` one after another through one Player, so they run on without a gap; a part
/// may still be on its way while the one before is heard. `working` hides the Listening
/// Indicator's working state when the first audio starts.
/// The language Read Aloud speaks `text` in: one Zpeak speaks by rules when the text is
/// clearly in it, else English.
fn written_in(text: &str) -> Language {
    // A few words are too few to tell, and English is the safe guess for Zpeak's users.
    if text.split_whitespace().count() < 4 {
        return Language::En;
    }
    translate::detect_surely(text)
        .filter(|&l| rules(l).is_some())
        .unwrap_or(Language::En)
}

/// The spelling rules Zpeak speaks `language` by (ADR 0008), for the languages Kokoro has no
/// lexicon for.
fn rules(language: Language) -> Option<&'static spoken::Rules> {
    match language {
        Language::Es => Some(&crate::spanish::RULES),
        Language::Pt => Some(&crate::portuguese::RULES),
        Language::Fr => Some(&crate::french::RULES),
        Language::It => Some(&crate::italian::RULES),
        Language::En => None,
    }
}

/// Speaks phonemes with the chosen Voice.
fn sound_out(app: &AppHandle, phonemes: &str, stop: &Arc<AtomicBool>, started: Instant) -> Result<(), String> {
    let voice = load_voice(app)?;
    let settings = app.state::<Store>().get();
    let player = player(app, &voice, stop, started, false);
    let (p, s) = (player.clone(), stop.clone());
    voice.speak_sounds(
        phonemes,
        voices::id(app, &settings.voice),
        settings.speed,
        move |samples| {
            p.push(samples);
            !s.load(Ordering::Relaxed)
        },
    );
    player.finish();
    Ok(())
}

/// A Player for `voice` that logs and shows when the first audio comes.
fn player(app: &AppHandle, voice: &Voice, stop: &Arc<AtomicBool>, started: Instant, working: bool) -> Arc<Player> {
    let output = app.state::<ReadAloud>().output.clone();
    let hide = app.clone();
    Arc::new(Player::start(voice.sample_rate(), stop.clone(), output, move || {
        log::info!(
            "Read Aloud: first audio {} ms after Hotkey",
            started.elapsed().as_millis()
        );
        crate::tray::show(&hide, crate::tray::State::Speaking);
        if working {
            indicator::hide(&hide);
        }
    }))
}

fn speak(
    app: &AppHandle,
    parts: impl Iterator<Item = String>,
    voice_name: Option<String>,
    stop: &Arc<AtomicBool>,
    started: Instant,
    working: bool,
) -> Result<(), String> {
    speak_in(app, Language::En, parts, voice_name, stop, started, working)
}

/// Speaks `parts` in `language`: English, or Spanish or Portuguese (ADR 0008) with that
/// language's Voice of the English Voice's gender. Pronunciations are English respellings, so only English uses them.
fn speak_in(
    app: &AppHandle,
    language: Language,
    parts: impl Iterator<Item = String>,
    voice_name: Option<String>,
    stop: &Arc<AtomicBool>,
    started: Instant,
    working: bool,
) -> Result<(), String> {
    let voice = load_voice(app)?;
    let settings = app.state::<Store>().get();
    let name = voice_name.as_deref().unwrap_or(&settings.voice);
    let by_rules = rules(language).zip(voices::spoken_id(app, language, name));
    let mut speaker = by_rules.map_or_else(|| voices::id(app, name), |(_, id)| id);
    // A British Voice reads English with the British lexicon; without it, the default Voice reads.
    let british = match (language, crate::british::is_british(name)) {
        (Language::En, true) => match voice.british() {
            Ok(lexicon) => Some(lexicon),
            Err(err) => {
                log::error!("Read Aloud: {err}; reading with the American Voice");
                speaker = voices::id(app, voices::DEFAULT);
                None
            }
        },
        _ => None,
    };
    let player = player(app, &voice, stop, started, working);
    // The phonemes of each Pronunciation written in them, by its index.
    let marks: Vec<String> = settings
        .pronunciations
        .iter()
        .map(|p| pronounce::in_phonemes(&p.say).and_then(|ipa| pronounce::phonemes(ipa, british.is_some()).ok()))
        .map(Option::unwrap_or_default)
        .collect();
    for part in parts {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some((rules, speaker)) = by_rules {
            let (p, s) = (player.clone(), stop.clone());
            voice.speak_by_rules(&part, rules, speaker, settings.speed, move |samples| {
                if s.load(Ordering::Relaxed) {
                    return false;
                }
                p.push(samples);
                true
            });
            continue;
        }
        let (text, used) = pronounce::apply(&part, &settings.pronunciations);
        if used.iter().any(|&n| n > 0) {
            let now = history::now_ms();
            history::with(app, |h| {
                for (entry, n) in settings.pronunciations.iter().zip(used).filter(|(_, n)| *n > 0) {
                    h.note_use(&entry.word, n, now);
                }
            });
        }
        let (p, s) = (player.clone(), stop.clone());
        let on_audio = move |samples: &[f32]| {
            if s.load(Ordering::Relaxed) {
                return false;
            }
            p.push(samples);
            true
        };
        // Text with a Pronunciation in phonemes is looked up here, as sherpa-onnx takes none.
        let lexicon = match british {
            None if text.contains(|c| pronounce::marked(c).is_some()) => Some(voice.american()?),
            chosen => chosen,
        };
        match lexicon {
            Some(lexicon) => voice.speak_by_lexicon(lexicon, &text, &marks, speaker, settings.speed, on_audio),
            None => voice.speak(&text, speaker, settings.speed, on_audio),
        }
    }
    player.finish();
    Ok(())
}
