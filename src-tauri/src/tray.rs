use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
};

const SETTINGS_LABEL: &str = "settings";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let setup = MenuItem::with_id(app, "setup", "Set Up Zpeak…", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("Cmd+,"))?;
    let quit = MenuItem::with_id(app, "quit", "Quit Zpeak", true, Some("Cmd+Q"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&setup, &settings, &separator, &quit])?;

    TrayIconBuilder::with_id("zpeak")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .icon_as_template(true)
        .tooltip("Zpeak")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => {
                if let Err(err) = open_settings(app) {
                    log::error!("could not open Settings: {err}");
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

/// Settings is created on demand so an idle Zpeak holds no webview.
fn open_settings(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App("index.html".into()))
        .title("Zpeak Settings")
        .inner_size(480.0, 520.0)
        .resizable(false)
        .center()
        .focused(true)
        .build()?;
    Ok(())
}
