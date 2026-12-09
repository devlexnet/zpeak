//! Setup: the guided first-run steps (SPEC: Setup).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

use crate::download::{self, PARAKEET};
use crate::mic::Mic;
use crate::settings::{Store, Target};
use crate::{models, read_aloud, selection, skills};

const LABEL: &str = "setup";
const SAMPLE: &str = "Hi, I'm Zpeak. Mark text in any app and I'll read it to you.";

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Model {
    Missing,
    Downloading { read: u64, total: u64 },
    Installed,
    Failed { message: String },
}

#[derive(Default)]
pub struct Setup {
    download: Mutex<Option<Model>>,
    cancel: AtomicBool,
    mic_test: Mutex<Option<Mic>>,
}

#[derive(Serialize)]
pub struct Status {
    in_applications: bool,
    accessibility: bool,
    microphone: &'static str,
    model: Model,
    model_name: &'static str,
    model_size: u64,
    hotkeys: Vec<(Target, String)>,
}

pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.show()?;
        return window.set_focus();
    }
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("setup.html".into()))
        .title("Set up Zpeak")
        .inner_size(560.0, 560.0)
        .resizable(false)
        // Setup sends the user to System Settings and the microphone alert; coming back, the
        // first click must press the button, not only bring the window forward.
        .accept_first_mouse(true)
        .center();
    // Its own dark title bar, like the Console's.
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let window = builder.build()?;
    // Closing Setup midway must give the Hotkeys back and close the microphone.
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            mic_test(handle.clone(), false);
            hotkey_test(false);
        }
    });
    // An Accessory app is not activated by showing a window; Dictation's test
    // pastes into this window, so it must become the key window.
    app.show()?;
    window.set_focus()
}

pub fn model_status(app: &AppHandle) -> Model {
    if let Some(m) = app.state::<Setup>().download.lock().unwrap().clone() {
        return m;
    }
    if models::locate(app, PARAKEET.dir).is_some() {
        Model::Installed
    } else {
        Model::Missing
    }
}

#[tauri::command]
pub fn setup_status(app: AppHandle) -> Status {
    Status {
        in_applications: in_applications(),
        accessibility: selection::trusted(false),
        microphone: microphone(),
        model: model_status(&app),
        model_name: PARAKEET.name,
        model_size: PARAKEET.size,
        // Only the Hotkeys that are registered: a Skill that is off (Explain before the
        // Language Model is installed) has none, so Setup would wait for it forever.
        hotkeys: app
            .state::<Store>()
            .get()
            .hotkeys
            .into_iter()
            .filter(|(target, _)| skills::target_on(&app, *target))
            .collect(),
    }
}

/// Opens the Accessibility settings pane, for the user who closed the prompt Setup showed when
/// the step opened; showing the prompt again as well would put two windows in front of them.
#[tauri::command]
pub fn request_accessibility() {
    open_pane("Privacy_Accessibility");
}

/// Shows only macOS's Accessibility prompt (it has its own button to System Settings), as
/// Setup does when the step opens.
#[tauri::command]
pub fn prompt_accessibility() {
    selection::trusted(true);
}

/// Brings Setup forward once a permission is granted in System Settings.
#[tauri::command]
pub fn focus_setup(app: AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = app.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn open_microphone_settings() {
    open_pane("Privacy_Microphone");
}

#[tauri::command]
pub async fn request_microphone() -> &'static str {
    if microphone() != "undetermined" {
        return microphone();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = Mutex::new(Some(tx));
    let handler = block2::RcBlock::new(move |granted: Bool| {
        if let Some(tx) = tx.lock().unwrap().take() {
            let _ = tx.send(granted.as_bool());
        }
    });
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(AVMediaTypeAudio.unwrap(), &handler) };
    let _ = rx.recv_timeout(Duration::from_secs(120));
    microphone()
}

/// Streams the microphone level to Setup's meter while `on`.
#[tauri::command]
pub fn mic_test(app: AppHandle, on: bool) {
    let setup = app.state::<Setup>();
    let mut test = setup.mic_test.lock().unwrap();
    if let Some(mic) = test.take() {
        mic.stop();
    }
    if on {
        let level_app = app.clone();
        *test = Some(Mic::start(
            app.state::<Store>().get().microphone,
            move |rms| {
                let _ = level_app.emit_to(LABEL, "setup-level", rms);
            },
            |err| log::error!("Setup mic test: {err}"),
        ));
    }
}

/// Starts the speech model download unless it is running or done.
#[tauri::command]
pub fn download_model(app: AppHandle) {
    let setup = app.state::<Setup>();
    {
        let mut download = setup.download.lock().unwrap();
        if matches!(*download, Some(Model::Downloading { .. })) || models::locate(&app, PARAKEET.dir).is_some() {
            return;
        }
        *download = Some(Model::Downloading {
            read: 0,
            total: PARAKEET.size,
        });
    }
    setup.cancel.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let setup = app.state::<Setup>();
        let result = app.path().app_data_dir().map_err(|e| e.to_string()).and_then(|data| {
            let mut last = Instant::now();
            download::install(&PARAKEET, &data.join("models"), &setup.cancel, |read| {
                // A few updates a second is plenty for a progress bar.
                if last.elapsed() > Duration::from_millis(150) {
                    last = Instant::now();
                    publish(
                        &app,
                        Model::Downloading {
                            read,
                            total: PARAKEET.size,
                        },
                    );
                }
            })
        });
        let done = match result {
            Ok(()) => {
                log::info!("Setup: {} installed", PARAKEET.name);
                Model::Installed
            }
            Err(message) => {
                log::error!("Setup: model download: {message}");
                Model::Failed { message }
            }
        };
        publish(&app, done);
    });
}

fn publish(app: &AppHandle, model: Model) {
    *app.state::<Setup>().download.lock().unwrap() = Some(model.clone());
    let _ = app.emit("model-download", model);
}

/// While on, Hotkeys report to Setup instead of running their Action.
#[tauri::command]
pub fn hotkey_test(on: bool) {
    crate::hotkey::TESTING.store(on, Ordering::Relaxed);
}

#[tauri::command]
pub fn speak_sample(app: AppHandle) {
    read_aloud::say(&app, SAMPLE.into());
}

#[tauri::command]
pub fn finish_setup(app: AppHandle) {
    mic_test(app.clone(), false);
    hotkey_test(false);
    if let Err(err) = app.autolaunch().enable() {
        log::error!("could not turn on launch at login: {err}");
    }
    app.state::<Store>().update(|s| s.set_up = true);
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.close();
    }
    // Land in the Console, so a fresh install ends somewhere visible even when the menu-bar
    // icon has no room.
    if let Err(err) = crate::console::open(&app, None) {
        log::error!("could not open the Console: {err}");
    }
}

fn microphone() -> &'static str {
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(AVMediaTypeAudio.unwrap()) };
    match status {
        AVAuthorizationStatus::Authorized => "granted",
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => "denied",
        _ => "undetermined",
    }
}

/// Permissions and launch at login attach to the app's path. A quarantined
/// app run from the DMG or Downloads runs from a random translocated path.
fn in_applications() -> bool {
    if cfg!(debug_assertions) {
        return true;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let path = exe.to_string_lossy();
    !path.contains("/AppTranslocation/") && path.contains("/Applications/")
}

fn open_pane(anchor: &str) {
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
    if let Err(err) = std::process::Command::new("open").arg(url).spawn() {
        log::error!("could not open System Settings: {err}");
    }
}

/// Used by Dictation when the model is not there yet.
pub fn model_hint(app: &AppHandle) -> String {
    match model_status(app) {
        Model::Downloading { read, total } => format!("Speech model downloading… {}%", read * 100 / total.max(1)),
        _ => "Open Setup to download the speech model".into(),
    }
}
