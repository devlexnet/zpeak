//! Instructions: a Dictation whose first word is the Wake Word is carried out instead of typed.
//!
//! The Decision Model picks the operation (Open, Run, System and Apps; Translate comes later),
//! rules find its target, and until the model passes
//! its held-out test (ADR 0006) every Command asks first: the Listening Indicator shows what
//! will happen and waits for Return (or 1–3 when it offers a choice); Esc cancels.
//! Instructions are never logged or kept in History; the log records timings and kinds only.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::Code;

use crate::cache::Cached;
use crate::command::{self, Action, Catalog};
use crate::control::{self, Control, Playback};
use crate::decision::{self, DecisionModel, Guess, DECISION_DIR};
use crate::settings::Store;
use crate::{hotkey, indicator, models, selection};

/// At or above this confidence the best guess is offered on its own.
const ACT: f64 = 0.9;
/// Below this, Zpeak says it didn't understand.
const PICK: f64 = 0.6;
/// The question goes away unanswered after this long.
const ASK_FOR: Duration = Duration::from_secs(10);
const KEYS: [Code; 5] = [Code::Enter, Code::Escape, Code::Digit1, Code::Digit2, Code::Digit3];

pub struct Instructions {
    pub model: Arc<Cached<DecisionModel>>,
    pub catalog: Catalog,
    pending: Mutex<Option<Vec<Action>>>,
}

impl Default for Instructions {
    fn default() -> Self {
        Self {
            model: Arc::new(Cached::new("Decision Model")),
            catalog: Catalog::default(),
            pending: Mutex::new(None),
        }
    }
}

/// Bumped on every question, so a timeout never cancels a newer one.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The Instruction after the Wake Word, if `transcript` starts with it. Commands are on when
/// their switch is on and the Decision Model is installed, or the user has own Commands;
/// otherwise Dictation types as always.
pub fn wake(app: &AppHandle, transcript: &str) -> Option<String> {
    let settings = app.state::<Store>().get();
    // The user's own Commands need no Decision Model, only the Commands switch.
    let own = settings.skills.command && !settings.commands.is_empty();
    if !own && !crate::skills::on(app, crate::skills::Skill::Command) {
        return None;
    }
    strip_wake(transcript, &settings.wake_word).map(str::to_string)
}

/// "Zpeak, open Safari." → "open Safari". "Z peak" and "Zee peak" count for the default Wake
/// Word; "speak" never does, so "Speak to Anna" still types.
pub fn strip_wake<'a>(transcript: &'a str, wake_word: &str) -> Option<&'a str> {
    let squash = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let wanted = squash(wake_word);
    if wanted.is_empty() {
        return None;
    }
    let spoken: Vec<String> = match wanted.as_str() {
        "zpeak" => vec![wanted.clone(), "zeepeak".into()],
        _ => vec![wanted],
    };
    let mut heard = String::new();
    let mut end = 0;
    for word in transcript.split_whitespace().take(3) {
        // Word positions in the original text, so the rest keeps its spelling.
        let at = transcript[end..].find(word)? + end;
        end = at + word.len();
        heard += &squash(word);
        if spoken.contains(&heard) {
            let rest = transcript[end..].trim_start_matches(|c: char| c.is_whitespace() || ",.:;!-–—".contains(c));
            return Some(rest.trim_end_matches(['.', '!', '?']).trim());
        }
        if !spoken.iter().any(|s| s.starts_with(&heard)) {
            return None;
        }
    }
    None
}

/// What Zpeak will do about an Instruction.
#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Ask before doing one of these, best first.
    Ask(Vec<Action>),
    /// Nothing to do; say this instead.
    Say(String),
}

/// Decides what `instruction` asks for and asks the user before doing it. Runs on Dictation's
/// worker thread.
pub fn carry_out(app: &AppHandle, instruction: &str) {
    let started = Instant::now();
    if instruction.is_empty() {
        indicator::private_hint(app, "Say what to do after the Wake Word");
        return;
    }
    let instructions = app.state::<Instructions>();
    // The user's own Commands come first and don't need the Decision Model.
    let own = app.state::<Store>().get().commands;
    if let Some(own) = crate::own_commands::find(instruction, &own) {
        log::info!("Instruction: one of the user's own Commands");
        match own_action(&own.does, &instructions.catalog.apps()) {
            Ok(action) if own.ask => ask(app, vec![action]),
            Ok(action) => run(app, action),
            Err(say) => indicator::private_hint(app, &say),
        }
        return;
    }
    let Some(root) = models::locate(app, DECISION_DIR) else {
        log::warn!("Instruction: the Decision Model isn't installed");
        indicator::private_hint(app, "Instructions need the Decision Model: see Settings → Skills");
        return;
    };
    let model = match instructions
        .model
        .get_or_load(|| DecisionModel::load(&root.join(DECISION_DIR)))
    {
        Ok(model) => model,
        Err(err) => {
            log::error!("Instruction: {err}");
            indicator::private_hint(app, "The Decision Model didn't load");
            return;
        }
    };
    let planned = plan(
        &model,
        &instructions.catalog.apps(),
        &instructions.catalog.shortcuts(),
        instruction,
    );
    drop(model);
    log::info!(
        "Instruction: planned {} ms after finishing",
        started.elapsed().as_millis()
    );
    // Shortcuts may have changed since launch; the next Instruction sees the new list.
    let refresh = app.clone();
    std::thread::spawn(move || refresh.state::<Instructions>().catalog.refresh_shortcuts());
    match planned {
        Ok(Plan::Ask(actions)) => ask(app, actions),
        Ok(Plan::Say(text)) => indicator::private_hint(app, &text),
        // The error could quote the Instruction, so only that it failed is logged.
        Err(_) => {
            log::error!("Instruction: the Decision Model failed");
            indicator::private_hint(app, "The Decision Model failed");
        }
    }
}

/// Decides and resolves an Instruction against what is on the Mac, without running anything.
pub fn plan(
    model: &DecisionModel,
    apps: &[command::App],
    shortcuts: &[String],
    instruction: &str,
) -> Result<Plan, String> {
    let names: Vec<String> = apps.iter().map(|a| a.name.clone()).collect();
    let decision = model.decide(&decision::hint(instruction, &names, shortcuts))?;
    let top = decision.guesses.first().cloned();
    log::info!(
        "Instruction: {} at confidence {:.2}",
        top.as_ref().map_or("nothing", |g| g.operation.as_str()),
        decision.confidence
    );
    let Some(top) = top.filter(|g| decision.confidence >= PICK && g.group != "none") else {
        return Ok(Plan::Say(format!("Didn't understand: “{instruction}”")));
    };
    let guesses: Vec<&Guess> = if decision.confidence >= ACT {
        vec![&decision.guesses[0]]
    } else {
        decision.guesses.iter().filter(|g| g.group != "none").take(3).collect()
    };
    let mut actions: Vec<Action> = Vec::new();
    for guess in guesses {
        for action in resolve(&guess.operation, instruction, apps, shortcuts) {
            if !actions.contains(&action) {
                actions.push(action);
            }
        }
    }
    actions.truncate(3);
    Ok(if actions.is_empty() {
        Plan::Say(miss(&top, instruction))
    } else {
        Plan::Ask(actions)
    })
}

/// The things `operation` could mean for this Instruction, best first.
fn resolve(operation: &str, instruction: &str, apps: &[command::App], shortcuts: &[String]) -> Vec<Action> {
    match operation {
        "open_app" => command::find_apps(instruction, apps)
            .into_iter()
            .map(Action::OpenApp)
            .collect(),
        "open_file" => command::find_files(instruction)
            .into_iter()
            .map(Action::OpenPath)
            .collect(),
        "open_website" => command::website(instruction).map(Action::OpenUrl).into_iter().collect(),
        "web_search" => command::search_query(instruction)
            .map(Action::Search)
            .into_iter()
            .collect(),
        "run_shortcut" => command::find_shortcuts(instruction, shortcuts)
            .into_iter()
            .map(Action::RunShortcut)
            .collect(),
        "volume_up" => control(Control::VolumeUp),
        "volume_down" => control(Control::VolumeDown),
        "mute" => control(Control::Mute),
        "dark_mode_on" | "dark_mode_off" => control(Control::DarkMode(control::dark_wanted(instruction))),
        "lock_screen" => control(Control::LockScreen),
        "sleep_display" => control(Control::SleepDisplay),
        "media_play" | "media_pause" | "media_next" => {
            let playback = match operation {
                "media_play" => Playback::Play,
                "media_pause" => Playback::Pause,
                _ => Playback::Next,
            };
            control::players(control::running)
                .into_iter()
                .map(|p| Action::Control(Control::Media(p, playback)))
                .collect()
        }
        "new_tab" => {
            let front = selection::frontmost().map(|(_, name, _)| name);
            control(Control::NewTab(control::browser(front.as_deref(), control::running)))
        }
        "finder_new_window" => control(Control::FinderWindow),
        "finder_show_file" => command::find_files(instruction)
            .into_iter()
            .map(|p| Action::Control(Control::ShowInFinder(p)))
            .collect(),
        "mail_new" => match command::recipient(instruction) {
            None => control(Control::NewMail(None)),
            // Contacts is asked only now that a name was said.
            Some(name) => match crate::contacts::find(&name, 3) {
                Ok(found) if !found.is_empty() => found
                    .into_iter()
                    .map(|to| Action::Control(Control::NewMail(Some(to))))
                    .collect(),
                Ok(_) => {
                    log::info!("Mail: no contact with an email address matches the name said");
                    control(Control::NewMail(None))
                }
                Err(err) => {
                    log::warn!("Mail: {err}; the To field stays empty");
                    control(Control::NewMail(None))
                }
            },
        },
        // Translate comes in slice 4.
        _ => Vec::new(),
    }
}

/// The Action an own Command stands for; Err says why it can't run.
fn own_action(does: &crate::own_commands::Does, apps: &[command::App]) -> Result<Action, String> {
    use crate::own_commands::Does;
    Ok(match does {
        Does::Link(url) => Action::OpenUrl(url.clone()),
        Does::App(name) => {
            let wanted = name.to_lowercase();
            apps.iter()
                .find(|a| a.name.to_lowercase() == wanted)
                .cloned()
                .map(Action::OpenApp)
                .ok_or_else(|| format!("No app called “{name}”"))?
        }
        Does::File(path) => {
            let path = match path.strip_prefix("~/") {
                Some(rest) => dirs_home().join(rest),
                None => std::path::PathBuf::from(path),
            };
            if !path.exists() {
                return Err(format!("{} isn't there any more", path.display()));
            }
            Action::OpenPath(path)
        }
        Does::Shortcut(name) => Action::RunShortcut(name.clone()),
        Does::Type(text) => Action::Type(text.clone()),
    })
}

fn dirs_home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}

fn control(c: Control) -> Vec<Action> {
    vec![Action::Control(c)]
}

/// What to say when nothing matched, and what to try instead.
fn miss(top: &Guess, instruction: &str) -> String {
    let words = command::target_words(instruction);
    match top.operation.as_str() {
        "open_app" => format!("No app called “{words}”"),
        "open_file" => format!("No file or folder called “{words}”"),
        "run_shortcut" => format!("No Shortcut called “{words}”"),
        "finder_show_file" => format!("No file or folder called “{words}”"),
        "open_website" | "web_search" => format!("Didn't understand: “{instruction}”"),
        _ => "Zpeak can't do that yet".into(),
    }
}

fn ask(app: &AppHandle, actions: Vec<Action>) {
    let options: Vec<String> = actions.iter().map(Action::describe).collect();
    *app.state::<Instructions>().pending.lock().unwrap() = Some(actions);
    let asked = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    hotkey::grab_keys(app, &KEYS, true);
    indicator::ask(app, &options);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(ASK_FOR);
        if ASKED.load(Ordering::Relaxed) == asked {
            answer(&app, None);
        }
    });
}

/// A key pressed while a question is up: Return or a number runs, Esc cancels. Returns
/// whether a question was up.
pub fn key(app: &AppHandle, code: Code) -> bool {
    if app.state::<Instructions>().pending.lock().unwrap().is_none() {
        return false;
    }
    match code {
        Code::Enter | Code::Digit1 => answer(app, Some(0)),
        Code::Digit2 => answer(app, Some(1)),
        Code::Digit3 => answer(app, Some(2)),
        Code::Escape => answer(app, None),
        _ => {}
    }
    true
}

/// Takes down a question, if one is up, without running anything.
pub fn dismiss(app: &AppHandle) {
    answer(app, None);
}

fn answer(app: &AppHandle, pick: Option<usize>) {
    let instructions = app.state::<Instructions>();
    let mut pending = instructions.pending.lock().unwrap();
    // A number past the offered choices does nothing; the question stays up.
    if pick.is_some_and(|i| pending.as_ref().is_some_and(|a| i >= a.len())) {
        return;
    }
    let Some(actions) = pending.take() else { return };
    drop(pending);
    ASKED.fetch_add(1, Ordering::Relaxed);
    hotkey::grab_keys(app, &KEYS, false);
    let Some(action) = pick.and_then(|i| actions.into_iter().nth(i)) else {
        indicator::hide(app);
        log::info!("Instruction: cancelled");
        return;
    };
    run(app, action);
}

/// Runs `action` off the Hotkey thread (an app's first Automation prompt waits for the user)
/// and says how it went.
fn run(app: &AppHandle, action: Action) {
    let app = app.clone();
    std::thread::spawn(move || match action.run() {
        Ok(()) => {
            log::info!("Instruction: ran {}", action.kind());
            indicator::private_hint(&app, &action.doing());
        }
        Err(err) => {
            log::warn!("Instruction: {} failed", action.kind());
            indicator::private_hint(&app, &err);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_word_variants() {
        assert_eq!(strip_wake("Zpeak, open Safari.", "Zpeak"), Some("open Safari"));
        assert_eq!(strip_wake("Z peak open Safari", "Zpeak"), Some("open Safari"));
        assert_eq!(strip_wake("Zee peak: run Focus Time", "Zpeak"), Some("run Focus Time"));
        assert_eq!(strip_wake("Z-peak open Notes", "Zpeak"), Some("open Notes"));
        assert_eq!(strip_wake("zpeak.", "Zpeak"), Some(""));
    }

    #[test]
    fn ordinary_dictation_is_left_alone() {
        assert_eq!(strip_wake("Speak to Anna about Friday", "Zpeak"), None);
        assert_eq!(strip_wake("Zebra peak season", "Zpeak"), None);
        assert_eq!(strip_wake("I said Zpeak open Safari", "Zpeak"), None);
        assert_eq!(strip_wake("", "Zpeak"), None);
    }

    #[test]
    fn a_changed_wake_word() {
        assert_eq!(strip_wake("Computer, open Mail", "Computer"), Some("open Mail"));
        assert_eq!(strip_wake("Zpeak open Mail", "Computer"), None);
    }
}
