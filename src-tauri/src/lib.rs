mod cache;
pub mod cleanup;
mod dictation;
mod hotkey;
mod indicator;
mod mic;
mod models;
mod paste;
pub mod player;
pub mod pronounce;
mod read_aloud;
pub mod recognizer;
mod selection;
mod settings;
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
        .plugin(hotkey::plugin())
        .manage(hotkey::Bindings::default())
        .manage(read_aloud::ReadAloud::default())
        .manage(dictation::Dictation::default())
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::set_vocabulary,
            settings::set_speed,
            hotkey::set_hotkey,
        ])
        .setup(|app| {
            // Menu-bar only: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            app.manage(settings::Store::load(app.handle()));
            tray::create(app.handle())?;
            indicator::create(app.handle())?;
            hotkey::register_all(app.handle());

            // Reading other apps' Selection and pasting both need Accessibility.
            let trusted = selection::trusted(true);
            log::info!(
                "Accessibility permission: {}",
                if trusted { "granted" } else { "not granted (asked)" }
            );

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
