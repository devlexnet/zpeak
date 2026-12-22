//! Global Hotkeys: registration, dispatch and rebinding.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{plugin::TauriPlugin, AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

use crate::read_aloud::Skill;
use crate::settings::{Store, Target};
use crate::{dictation, instruction, mouse, power, read_aloud, skills};

/// Keys without modifiers that Zpeak takes only while it needs them: Esc while dictating,
/// and Return, Esc and 1–3 while an Instruction asks first.
const GRABBED: [Code; 5] = [Code::Escape, Code::Enter, Code::Digit1, Code::Digit2, Code::Digit3];

/// Set while Setup checks that each Hotkey reaches Zpeak.
pub static TESTING: AtomicBool = AtomicBool::new(false);

/// Which Target each registered shortcut id belongs to.
#[derive(Default)]
pub struct Bindings(Mutex<HashMap<u32, Target>>);

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            log::debug!("Hotkey {:?}: {}", event.state(), shortcut.into_string());
            if shortcut.mods.is_empty() && GRABBED.contains(&shortcut.key) {
                if event.state() == ShortcutState::Pressed && !instruction::key(app, shortcut.key) {
                    dictation::cancel(app);
                }
                return;
            }
            let target = app.state::<Bindings>().0.lock().unwrap().get(&shortcut.id()).copied();
            if let Some(target) = target {
                dispatch(app, target, event.state() == ShortcutState::Pressed);
            }
        })
        .build()
}

/// Runs what a Hotkey is bound to, from the keyboard or a mouse button.
pub fn dispatch(app: &AppHandle, target: Target, pressed: bool) {
    if TESTING.load(Ordering::Relaxed) {
        if pressed {
            log::info!("Setup: Hotkey {target:?} pressed");
            let _ = app.emit("setup-hotkey", target);
        }
        return;
    }
    if !skills::target_on(app, target) {
        return;
    }
    match (target, pressed) {
        (Target::ReadAloud, true) => read_aloud::trigger(app, Skill::AsWritten),
        (Target::Summarize, true) => read_aloud::trigger(app, Skill::Summary),
        (Target::Explain, true) => read_aloud::trigger(app, Skill::Explain),
        (Target::Translate, true) => read_aloud::trigger(app, Skill::Translate),
        (Target::Dictation, true) => dictation::press(app),
        (Target::Dictation, false) => dictation::release(app),
        (Target::DictationOther, true) => dictation::press_other(app),
        (Target::DictationOther, false) => dictation::release(app),
        (Target::Power, true) => power::toggle(app),
        _ => {}
    }
}

/// Registers every Hotkey whose target is on; a Skill that is off has none.
pub fn register_all(app: &AppHandle) {
    for (target, accelerator) in app.state::<Store>().get().hotkeys {
        if !skills::target_on(app, target) {
            continue;
        }
        if let Err(err) = bind(app, target, &accelerator) {
            log::error!("could not register Hotkey {accelerator} for {target:?}: {err}");
        }
    }
}

fn bind(app: &AppHandle, target: Target, accelerator: &str) -> Result<(), String> {
    if let Some(button) = mouse::parse(accelerator) {
        mouse::bind(target, Some(button));
        return Ok(());
    }
    let shortcut = Shortcut::from_str(accelerator).map_err(|e| e.to_string())?;
    app.state::<Bindings>().0.lock().unwrap().insert(shortcut.id(), target);
    app.global_shortcut().register(shortcut).map_err(|e| e.to_string())?;
    log::info!("Hotkey registered: {} → {target:?}", shortcut.into_string());
    Ok(())
}

/// Rebinds `target`. Refuses a clash with another Zpeak Hotkey; returns a
/// warning (but keeps the binding) when macOS or another app holds the keys.
#[tauri::command]
pub fn set_hotkey(app: AppHandle, target: Target, accelerator: String) -> Result<Option<String>, String> {
    let normalised = match mouse::parse(&accelerator) {
        Some(button) => button,
        None => {
            let new = Shortcut::from_str(&accelerator).map_err(|e| format!("Not a valid Hotkey: {e}"))?;
            if new.mods.is_empty() {
                return Err("A Hotkey needs at least one modifier key.".into());
            }
            new.into_string()
        }
    };
    let store = app.state::<Store>();
    let settings = store.get();
    for (other, keys) in &settings.hotkeys {
        if *other != target && same(keys, &normalised) {
            return Err(format!("Already used by {}.", label(*other)));
        }
    }
    if let Some(old) = settings.hotkey(target) {
        unbind(&app, target, old);
    }
    store.update(|s| {
        s.hotkeys.retain(|(t, _)| *t != target);
        s.hotkeys.push((target, normalised.clone()));
    });
    if !skills::target_on(&app, target) {
        return Ok(None);
    }
    Ok(bind(&app, target, &normalised)
        .err()
        .map(|_| "macOS or another app already uses these keys, so this Hotkey may not fire.".into()))
}

/// Registers or drops each Skill's Hotkey after a Skill switch or model changes.
pub fn sync_skills(app: &AppHandle) {
    for (target, accelerator) in app.state::<Store>().get().hotkeys {
        if !matches!(target, Target::ReadAloud | Target::Dictation | Target::Power) {
            sync(app, target, &accelerator);
        }
    }
}

/// Gives every Hotkey but the one for power back to other apps when Zpeak is turned off, and
/// takes them again when it is turned on.
pub fn sync_power(app: &AppHandle) {
    for (target, accelerator) in app.state::<Store>().get().hotkeys {
        if target != Target::Power {
            sync(app, target, &accelerator);
        }
    }
}

fn sync(app: &AppHandle, target: Target, accelerator: &str) {
    unbind(app, target, accelerator);
    if skills::target_on(app, target) {
        if let Err(err) = bind(app, target, accelerator) {
            log::error!("could not register Hotkey {accelerator} for {target:?}: {err}");
        }
    }
}

fn unbind(app: &AppHandle, target: Target, accelerator: &str) {
    if mouse::parse(accelerator).is_some() {
        mouse::bind(target, None);
    } else if let Ok(old) = Shortcut::from_str(accelerator) {
        let _ = app.global_shortcut().unregister(old);
        app.state::<Bindings>().0.lock().unwrap().remove(&old.id());
    }
}

/// Whether two accelerators name the same keys or button.
fn same(a: &str, b: &str) -> bool {
    match (mouse::parse(a), mouse::parse(b)) {
        (Some(a), Some(b)) => a == b,
        (None, None) => match (Shortcut::from_str(a), Shortcut::from_str(b)) {
            (Ok(a), Ok(b)) => a.id() == b.id(),
            _ => false,
        },
        _ => false,
    }
}

/// Escape cancels Dictation, but only while dictating so other apps keep it.
pub fn grab_escape(app: &AppHandle, on: bool) {
    grab_keys(app, &[Code::Escape], on);
}

/// Takes `keys` (without modifiers) from other apps, or gives them back.
pub fn grab_keys(app: &AppHandle, keys: &[Code], on: bool) {
    // Off the Hotkey handler's thread: registering from inside it can deadlock.
    let app = app.clone();
    let keys: Vec<Shortcut> = keys.iter().map(|k| Shortcut::new(None, *k)).collect();
    std::thread::spawn(move || {
        // One at a time, so a key still held elsewhere doesn't stop the others.
        for key in keys {
            let result = if on {
                app.global_shortcut().register(key)
            } else {
                app.global_shortcut().unregister(key)
            };
            if let Err(err) = result {
                log::warn!("Key grab {on} {}: {err}", key.into_string());
            }
        }
    });
}

fn label(target: Target) -> &'static str {
    match target {
        Target::ReadAloud => "Read Aloud",
        Target::Dictation => "Dictation",
        Target::Summarize => "Summarize",
        Target::Explain => "Explain",
        Target::Translate => "Translate",
        Target::DictationOther => "Dictation in your second language",
        Target::Power => "Zpeak on or off",
    }
}
