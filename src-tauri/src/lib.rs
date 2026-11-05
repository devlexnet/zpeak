mod hotkey;
mod tray;

use tauri::RunEvent;

pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(hotkey::plugin())
        .setup(|app| {
            // Menu-bar only: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            tray::create(app.handle())?;
            hotkey::register(app.handle());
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
