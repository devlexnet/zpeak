use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};

use crate::console;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let console = MenuItem::with_id(app, "console", "Open Console…", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("Cmd+,"))?;
    let help = MenuItem::with_id(app, "help", "Help…", true, None::<&str>)?;
    let setup = MenuItem::with_id(app, "setup", "Set Up Zpeak…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Zpeak", true, Some("Cmd+Q"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let separator2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&console, &separator, &settings, &help, &setup, &separator2, &quit],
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
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
