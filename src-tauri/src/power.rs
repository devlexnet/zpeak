//! Zpeak's off switch (SPEC → Off switch): from its Hotkey, the Tray menu and the Console.
//!
//! Off, Zpeak never opens the microphone, reads nothing and watches nothing, and every Hotkey
//! but this one goes back to other apps. It stays off across restarts, until turned on again.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

use crate::settings::Store;
use crate::{dictation, hotkey, indicator, instruction, listen, read_aloud, selection, setup, tray};

/// What a Mode says when it is asked to run while Zpeak is off.
pub const OFF: &str = "Zpeak is off";

/// One change at a time: the Hotkey, the Tray and the Console can all ask at once.
static CHANGING: Mutex<()> = Mutex::new(());

pub fn on(app: &AppHandle) -> bool {
    app.state::<Store>().get().enabled
}

/// Turns Zpeak off or on, on a thread of its own: registering Hotkeys from inside the Hotkey
/// handler can deadlock.
pub fn toggle(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _one = CHANGING.lock().unwrap();
        let now = !on(&app);
        set(&app, now);
    });
}

/// The Console's power key.
#[tauri::command]
pub fn set_enabled(app: AppHandle, on: bool) {
    std::thread::spawn(move || {
        let _one = CHANGING.lock().unwrap();
        if self::on(&app) != on {
            set(&app, on);
        }
    });
}

fn set(app: &AppHandle, on: bool) {
    // First, so nothing that starts from here on gets the microphone.
    app.state::<Store>().update(|s| s.enabled = on);
    log::info!("Zpeak turned {}", if on { "on" } else { "off" });
    hotkey::sync_power(app);
    listen::sync(app);
    selection::watch_clipboard(on && app.state::<Store>().get().read_copied);
    let mut busy = false;
    if !on {
        // What was said so far is typed, not lost.
        busy = dictation::finish_now(app);
        if read_aloud::playing(app) {
            read_aloud::stop(app.clone());
        }
        instruction::dismiss(app);
        setup::mic_test(app.clone(), false);
    }
    tray::sync_power(app);
    let _ = app.emit("power", on);
    // A Dictation still being typed keeps the Indicator.
    if !busy {
        indicator::hint(app, if on { "Zpeak is on" } else { OFF });
    }
}
