//! The Console: Zpeak's one window, opened from the Tray (SPEC: Console).
//!
//! Created on demand and freed on close, so an idle Zpeak holds no web view.
//! While it is open Zpeak shows a Dock icon and appears in ⌘Tab.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{ActivationPolicy, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "console";
const WIDTH: f64 = 840.0;
const HEIGHT: f64 = 470.0;

/// What Zpeak is doing, for the Console's status line.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ready,
    Speaking,
    Paused,
    Listening,
    Working,
}

/// Opens the Console, on `view` ("history", "pronunciations", "settings",
/// "help") or the main panel.
pub fn open(app: &AppHandle, view: Option<&str>) -> tauri::Result<()> {
    let view = view.unwrap_or("panel");
    if let Some(window) = app.get_webview_window(LABEL) {
        window.emit_to(LABEL, "console-view", view)?;
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    #[cfg(target_os = "macos")]
    app.set_activation_policy(ActivationPolicy::Regular)?;
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(format!("console.html#{view}").into()))
        .title("Zpeak")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .center()
        .focused(true);
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let window = builder.build()?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            #[cfg(target_os = "macos")]
            let _ = handle.set_activation_policy(ActivationPolicy::Accessory);
        }
    });
    app.show()?;
    window.set_focus()
}

pub fn status(app: &AppHandle, status: Status) {
    let _ = app.emit_to(LABEL, "console-status", status);
    crate::tray::show(
        app,
        match status {
            Status::Ready | Status::Listening => crate::tray::State::Idle,
            Status::Speaking => crate::tray::State::Speaking,
            Status::Paused => crate::tray::State::Paused,
            Status::Working => crate::tray::State::Working,
        },
    );
}

/// A Skill's result for the Console screen ("Summary", its text so far), or None to clear it.
/// Sent only to the Console, never logged.
pub fn result(app: &AppHandle, result: Option<(&str, &str)>) {
    *LAST_RESULT.lock().unwrap() = result.map(|(label, text)| (label.to_string(), text.to_string()));
    let _ = app.emit_to(LABEL, "console-result", result);
}

/// The last Skill result, kept in memory only, for a Console opened to show it.
static LAST_RESULT: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

#[tauri::command]
pub fn last_result() -> Option<(String, String)> {
    LAST_RESULT.lock().unwrap().clone()
}

/// The live level of the microphone or of Read Aloud's output.
pub fn level(app: &AppHandle, rms: f32) {
    let _ = app.emit_to(LABEL, "console-level", rms);
}

/// The app menu, seen only while the Console makes Zpeak a Dock app. Quit is
/// Zpeak's own item, because the system one is caught by the Tray-only rule
/// that keeps closing a window from quitting.
pub fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let zpeak = Submenu::with_items(
        app,
        "Zpeak",
        true,
        &[
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "app-quit", "Quit Zpeak", true, Some("Cmd+Q"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&zpeak, &edit, &window])
}

/// Shows `path` selected in Finder.
pub fn reveal(path: &Path) {
    let mut cmd = std::process::Command::new("open");
    if path.is_file() {
        cmd.arg("-R");
    }
    if let Err(err) = cmd.arg(path).spawn() {
        log::error!("could not reveal {}: {err}", path.display());
    }
}

/// Every place Zpeak keeps data, by the key Help's page uses.
fn data_paths(app: &AppHandle) -> Vec<(&'static str, PathBuf)> {
    let p = app.path();
    let mut paths = Vec::new();
    if let Ok(dir) = p.app_config_dir() {
        paths.push(("settings", dir.join("settings.json")));
    }
    if let Some(file) = crate::history::path(app) {
        paths.push(("history", file));
    }
    if let Ok(dir) = p.app_data_dir() {
        paths.push(("models", dir.join("models")));
    }
    if let Ok(dir) = p.resource_dir() {
        paths.push(("voices", dir.join("models")));
    }
    if let Ok(dir) = p.app_log_dir() {
        paths.push(("log", dir.join(format!("{}.log", app.package_info().name))));
    }
    paths
}

/// The keys `data_paths` returns; Help's page names each one.
#[cfg(test)]
const PATH_KEYS: &[&str] = &["settings", "history", "models", "voices", "log"];

#[derive(Serialize)]
pub struct About {
    version: String,
    paths: Vec<(&'static str, String)>,
}

#[tauri::command]
pub fn about(app: AppHandle) -> About {
    About {
        version: app.package_info().version.to_string(),
        paths: data_paths(&app)
            .into_iter()
            .map(|(k, p)| (k, p.to_string_lossy().into_owned()))
            .collect(),
    }
}

#[tauri::command]
pub fn reveal_path(app: AppHandle, key: String) {
    if let Some((_, path)) = data_paths(&app).into_iter().find(|(k, _)| *k == key) {
        // A file not written yet (History while off): show its folder.
        let target = if path.exists() {
            path
        } else {
            path.parent().map(Path::to_path_buf).unwrap_or(path)
        };
        reveal(&target);
    }
}

#[cfg(test)]
mod tests {
    use super::PATH_KEYS;

    /// Help must name exactly the places Zpeak really writes.
    #[test]
    fn help_names_every_data_path() {
        let page = include_str!("../../console.html");
        let named: Vec<&str> = page
            .split("data-path=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        let mut named_sorted = named.clone();
        named_sorted.sort();
        named_sorted.dedup();
        let mut keys = PATH_KEYS.to_vec();
        keys.sort();
        assert_eq!(named_sorted, keys);
    }

    #[test]
    fn path_keys_match_the_code() {
        let source = include_str!("console.rs");
        for key in PATH_KEYS {
            assert!(
                source.contains(&format!("paths.push((\"{key}\"")),
                "{key} is not in data_paths"
            );
        }
    }
}
