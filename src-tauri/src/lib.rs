mod cache;
pub mod cleanup;
mod dictation;
pub mod download;
mod hotkey;
mod indicator;
pub mod mic;
mod models;
mod mouse;
mod paste;
pub mod player;
pub mod pronounce;
mod read_aloud;
pub mod recognizer;
mod selection;
mod settings;
mod setup;
mod tray;
pub mod voice;

use std::time::Duration;

use tauri::{Manager, RunEvent};

/// Models are dropped after this long unused, to keep idle memory low.
const UNLOAD_AFTER: Duration = Duration::from_secs(10 * 60);

pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for(
                    "zpeak_lib",
                    if cfg!(debug_assertions) {
                        log::LevelFilter::Debug
                    } else {
                        log::LevelFilter::Info
                    },
                )
                .build(),
        )
        .plugin(tauri_nspanel::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(hotkey::plugin())
        .manage(hotkey::Bindings::default())
        .manage(read_aloud::ReadAloud::default())
        .manage(dictation::Dictation::default())
        .manage(setup::Setup::default())
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::set_vocabulary,
            settings::set_speed,
            settings::microphones,
            settings::set_microphone,
            hotkey::set_hotkey,
            mouse::record_mouse,
            setup::setup_status,
            setup::request_accessibility,
            setup::open_microphone_settings,
            setup::request_microphone,
            setup::mic_test,
            setup::download_model,
            setup::hotkey_test,
            setup::speak_sample,
            read_aloud::read_text,
            setup::finish_setup,
        ])
        .setup(|app| {
            // Menu-bar only: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            app.manage(settings::Store::load(app.handle()));
            tray::create(app.handle())?;
            indicator::create(app.handle())?;
            hotkey::register_all(app.handle());
            mouse::start(app.handle().clone());

            // Setup asks for Accessibility; prompting here would cover its window.
            log::info!(
                "Accessibility permission: {}",
                if selection::trusted(false) {
                    "granted"
                } else {
                    "not granted"
                }
            );
            if !app.state::<settings::Store>().get().set_up {
                setup::open(app.handle())?;
            }

            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(60));
                handle
                    .state::<read_aloud::ReadAloud>()
                    .voice
                    .unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<dictation::Dictation>()
                    .recognizer
                    .unload_if_idle(UNLOAD_AFTER);
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build Zpeak")
        .run(|_app, event| {
            // Closing Settings must not quit: Zpeak lives in the Tray. Only Quit
            // (which calls `exit`, so `code` is set) ends the app.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
