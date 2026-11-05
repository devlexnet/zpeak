use tauri::{plugin::TauriPlugin, AppHandle, Wry};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

/// Default Read Aloud Hotkey on macOS: ⌃⌥Space.
fn read_aloud() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|_app, shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                log::info!("Hotkey pressed: {}", shortcut.into_string());
            }
        })
        .build()
}

pub fn register(app: &AppHandle) {
    let shortcut = read_aloud();
    match app.global_shortcut().register(shortcut) {
        Ok(()) => log::info!("Hotkey registered: {}", shortcut.into_string()),
        Err(err) => log::error!("could not register Hotkey {}: {err}", shortcut.into_string()),
    }
}
