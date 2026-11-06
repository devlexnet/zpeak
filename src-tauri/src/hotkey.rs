//! Global Hotkeys: registration, dispatch and rebinding.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{plugin::TauriPlugin, AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

use crate::settings::{Store, Target};
use crate::{dictation, read_aloud};

/// Set while Setup checks that each Hotkey reaches Zpeak.
pub static TESTING: AtomicBool = AtomicBool::new(false);

/// Which Target each registered shortcut id belongs to.
#[derive(Default)]
pub struct Bindings(Mutex<HashMap<u32, Target>>);

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            log::debug!("Hotkey {:?}: {}", event.state(), shortcut.into_string());
            if shortcut.key == Code::Escape && shortcut.mods.is_empty() {
                if event.state() == ShortcutState::Pressed {
                    dictation::cancel(app);
                }
                return;
            }
            let target = app.state::<Bindings>().0.lock().unwrap().get(&shortcut.id()).copied();
            if TESTING.load(Ordering::Relaxed) {
                if let (Some(target), ShortcutState::Pressed) = (target, event.state()) {
                    let _ = app.emit("setup-hotkey", target);
                }
                return;
            }
            match (target, event.state()) {
                (Some(Target::ReadAloud), ShortcutState::Pressed) => read_aloud::trigger(app),
                (Some(Target::Dictation), ShortcutState::Pressed) => dictation::press(app),
                (Some(Target::Dictation), ShortcutState::Released) => dictation::release(app),
                _ => {}
            }
        })
        .build()
}

pub fn register_all(app: &AppHandle) {
    for (target, accelerator) in app.state::<Store>().get().hotkeys {
        if let Err(err) = bind(app, target, &accelerator) {
            log::error!("could not register Hotkey {accelerator} for {target:?}: {err}");
        }
    }
}

fn bind(app: &AppHandle, target: Target, accelerator: &str) -> Result<(), String> {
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
    let new = Shortcut::from_str(&accelerator).map_err(|e| format!("Not a valid Hotkey: {e}"))?;
    if new.mods.is_empty() {
        return Err("A Hotkey needs at least one modifier key.".into());
    }
    let store = app.state::<Store>();
    let settings = store.get();
    for (other, keys) in &settings.hotkeys {
        if *other != target && Shortcut::from_str(keys).is_ok_and(|s| s.id() == new.id()) {
            return Err(format!("Already used by {}.", label(*other)));
        }
    }
    if let Some(old) = settings.hotkey(target).and_then(|k| Shortcut::from_str(k).ok()) {
        let _ = app.global_shortcut().unregister(old);
        app.state::<Bindings>().0.lock().unwrap().remove(&old.id());
    }
    let normalised = new.into_string();
    store.update(|s| {
        s.hotkeys.retain(|(t, _)| *t != target);
        s.hotkeys.push((target, normalised.clone()));
    });
    Ok(bind(&app, target, &normalised)
        .err()
        .map(|_| "macOS or another app already uses these keys, so this Hotkey may not fire.".into()))
}

/// Escape cancels Dictation, but only while dictating so other apps keep it.
pub fn grab_escape(app: &AppHandle, on: bool) {
    // Off the Hotkey handler's thread: registering from inside it can deadlock.
    let app = app.clone();
    std::thread::spawn(move || {
        let esc = Shortcut::new(None, Code::Escape);
        let result = if on {
            app.global_shortcut().register(esc)
        } else {
            app.global_shortcut().unregister(esc)
        };
        if let Err(err) = result {
            log::warn!("Escape grab {on}: {err}");
        }
    });
}

fn label(target: Target) -> &'static str {
    match target {
        Target::ReadAloud => "Read Aloud",
        Target::Dictation => "Dictation",
    }
}
