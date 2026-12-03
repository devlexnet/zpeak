use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};

use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;

use crate::{console, indicator};

/// How long after launch to look where macOS put the icon.
const SETTLE: Duration = Duration::from_secs(3);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let console = MenuItem::with_id(app, "console", "Open Console…", true, None::<&str>)?;
    let paste_last = MenuItem::with_id(app, "paste-last", "Paste Last Dictation", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("Cmd+,"))?;
    let help = MenuItem::with_id(app, "help", "Help…", true, None::<&str>)?;
    let setup = MenuItem::with_id(app, "setup", "Set Up Zpeak…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Zpeak", true, Some("Cmd+Q"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let separator2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&console, &paste_last, &separator, &settings, &help, &setup, &separator2, &quit],
    )?;

    TrayIconBuilder::with_id("zpeak")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .icon_as_template(true)
        .tooltip("Zpeak")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            id @ ("console" | "settings" | "help") => {
                let view = (id != "console").then_some(id);
                if let Err(err) = console::open(app, view) {
                    log::error!("could not open the Console: {err}");
                }
            }
            "setup" => {
                if let Err(err) = crate::setup::open(app) {
                    log::error!("could not open Setup: {err}");
                }
            }
            "paste-last" => {
                let app = app.clone();
                std::thread::spawn(move || crate::dictation::paste_last(&app));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// macOS hides menu-bar icons that don't fit beside a MacBook's notch, newest first, so a
/// freshly installed Zpeak can lose its icon on a crowded menu bar. Says so, and how else to
/// reach the Console: opening Zpeak again while it runs shows it.
pub fn check_hidden(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SETTLE);
        let Some(rect) = app.tray_by_id("zpeak").and_then(|t| t.rect().ok().flatten()) else {
            return;
        };
        let scale = app.primary_monitor().ok().flatten().map_or(2.0, |m| m.scale_factor());
        let left = rect.position.to_logical::<f64>(scale).x;
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else { return };
            let Some(screen) = NSScreen::mainScreen(mtm) else {
                return;
            };
            // The visible menu bar right of the notch; zero wide on screens without one. An icon
            // that starts left of it is under the notch, even partly.
            let area = screen.auxiliaryTopRightArea();
            if area.size.width > 0.0 && left < area.origin.x {
                log::warn!("Tray: the menu-bar icon is hidden behind the notch");
                indicator::hint_for(
                    &handle,
                    "Zpeak's menu-bar icon is hidden by the notch. Open Zpeak again for the Console.",
                    Duration::from_secs(8),
                );
            }
        });
    });
}
