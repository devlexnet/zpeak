pub mod british;
mod cache;
pub mod cleanup;
pub mod command;
mod console;
mod contacts;
pub mod context;
pub mod control;
pub mod decision;
mod dictation;
pub mod download;
pub mod french;
mod history;
mod hotkey;
mod indicator;
pub mod instruction;
pub mod italian;
pub mod language_model;
pub mod languages;
pub mod listen;
mod local_tidy;
pub mod mic;
mod models;
mod mouse;
pub mod own_commands;
mod paste;
pub mod player;
pub mod polish;
pub mod portuguese;
mod power;
pub mod pronounce;
pub mod provider;
mod read_aloud;
pub mod recognizer;
mod result_panel;
mod selection;
pub mod settings;
mod setup;
mod skills;
pub mod spanish;
pub mod spoken;
pub mod summarize;
pub mod translate;
mod tray;
mod updater;
pub mod voice;
mod voices;
mod words;

use std::time::Duration;

use tauri::{Manager, RunEvent};

/// Models are dropped after this long unused, to keep idle memory low.
const UNLOAD_AFTER: Duration = Duration::from_secs(10 * 60);
/// How often expired History entries are pruned while Zpeak runs.
const PRUNE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

pub fn run() {
    log_panics();
    let context = tauri::generate_context!();
    let builder = tauri::Builder::default()
        // One Zpeak at a time: opening it again (another copy, or from Spotlight while it runs)
        // brings the running one forward instead of a second Setup and a second set of Hotkeys.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            log::info!("Zpeak opened again; showing the running one");
            let shown = if app.get_webview_window("setup").is_some() {
                setup::open(app)
            } else {
                console::open(app, None)
            };
            if let Err(err) = shown {
                log::error!("could not show Zpeak: {err}");
            }
        }))
        .plugin(
            // The default keeps one 40 KB file, a single long day of Dictation: a problem the user
            // reports was often gone from the log before anyone looked. 2 MB files, the last three.
            tauri_plugin_log::Builder::new()
                .max_file_size(2_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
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
        .plugin(hotkey::plugin());
    let builder = match updater::plugin(context.config()) {
        Some(plugin) => builder.plugin(plugin),
        None => builder,
    };
    builder
        .manage(hotkey::Bindings::default())
        .manage(dictation::Dictation::default())
        .manage(listen::Listener::default())
        .manage(instruction::Instructions::default())
        .manage(setup::Setup::default())
        .manage(history::Db::default())
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::set_vocabulary,
            settings::set_languages,
            languages::language_list,
            settings::set_dictation_language,
            settings::set_speed,
            settings::set_volume,
            settings::set_voice,
            settings::set_pronunciations,
            settings::microphones,
            settings::set_microphone,
            settings::set_type_live,
            settings::set_styles,
            settings::set_screen_context,
            settings::set_learn_words,
            skills::set_local_tidy,
            settings::set_read_copied,
            settings::set_check_updates,
            settings::set_own_commands,
            settings::set_provider,
            settings::set_provider_key,
            settings::provider_has_key,
            settings::test_provider,
            settings::ollama_models,
            result_panel::result_hide,
            result_panel::result_copy,
            voices::voice_catalog,
            settings::set_indicator_place,
            settings::set_phrases,
            hotkey::set_hotkey,
            power::set_enabled,
            mouse::record_mouse,
            setup::setup_status,
            setup::request_accessibility,
            setup::prompt_accessibility,
            setup::focus_setup,
            setup::open_microphone_settings,
            setup::request_microphone,
            setup::mic_test,
            setup::download_model,
            setup::hotkey_test,
            setup::speak_sample,
            read_aloud::read_text,
            skills::skills_status,
            skills::set_skills,
            skills::set_summary_length,
            skills::set_translation,
            console::last_result,
            skills::skill_download,
            skills::skill_cancel,
            skills::skill_delete,
            read_aloud::play,
            read_aloud::pause,
            read_aloud::stop,
            read_aloud::preview,
            read_aloud::preview_phonemes,
            dictation::toggle,
            dictation::transcribe_kept,
            paste::copy_text,
            voices::voices,
            history::history_page,
            history::history_count,
            history::history_delete,
            history::history_clear,
            history::history_export,
            history::set_history,
            history::set_retention,
            history::pronunciation_uses,
            console::about,
            console::reveal_path,
            setup::finish_setup,
        ])
        .setup(|app| {
            // Menu-bar only: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            app.manage(settings::Store::load(app.handle()));
            app.manage(read_aloud::ReadAloud::new(app.handle()));
            app.manage(skills::Downloads::default());
            app.manage(translate::Translators::default());
            app.set_menu(console::app_menu(app.handle())?)?;
            app.on_menu_event(|app, event| {
                if event.id == "app-quit" {
                    app.exit(0);
                }
            });
            tray::create(app.handle())?;
            tray::sync_languages(app.handle());
            tray::check_hidden(app.handle());
            indicator::create(app.handle())?;
            result_panel::create(app.handle())?;
            hotkey::register_all(app.handle());
            mouse::start(app.handle().clone());
            let settings = app.state::<settings::Store>().get();
            selection::watch_clipboard(settings.enabled && settings.read_copied);
            words::init(app.handle());
            updater::start(app.handle());
            listen::sync(app.handle());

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
            std::thread::spawn(move || handle.state::<instruction::Instructions>().catalog.refresh_shortcuts());

            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                history::prune(&handle);
                std::thread::sleep(PRUNE_EVERY);
            });

            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(60));
                handle
                    .state::<read_aloud::ReadAloud>()
                    .voice
                    .unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<read_aloud::ReadAloud>()
                    .language
                    .unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<dictation::Dictation>()
                    .recognizer
                    .unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<dictation::Dictation>()
                    .whisper
                    .unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<dictation::Dictation>()
                    .detector
                    .unload_if_idle(UNLOAD_AFTER);
                words::unload_if_idle(UNLOAD_AFTER);
                handle
                    .state::<instruction::Instructions>()
                    .model
                    .unload_if_idle(UNLOAD_AFTER);
            });
            Ok(())
        })
        .build(context)
        .expect("failed to build Zpeak")
        .run(|app, event| match event {
            // Closing the Console must not quit: Zpeak lives in the Tray. Only Quit
            // (which calls `exit`, so `code` is set) ends the app.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            // Opening Zpeak again while it runs shows the Console: the way in when the
            // menu-bar icon is hidden (behind the notch on a crowded menu bar).
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => {
                if let Err(err) = console::open(app, None) {
                    log::error!("could not open the Console: {err}");
                }
            }
            _ => {}
        });
}

/// Logs where a panic happened, so a failure on a worker thread isn't silent. Only the place:
/// a panic message can quote what the user said or selected, which is never logged.
fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        log::error!(
            "Panic on thread {} at {}",
            thread.name().unwrap_or("unnamed"),
            info.location()
                .map_or_else(|| "an unknown place".into(), ToString::to_string)
        );
        default(info);
    }));
}
