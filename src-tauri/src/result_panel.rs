//! The Result Panel: a floating panel near the cursor for answers shown as text (GLOSSARY).
//! Shows a Model Provider's Summarize or Explain answer while it is spoken; Copy, or Esc /
//! × to close. It never takes focus from the app the user is in until clicked.

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl};
use tauri_nspanel::{tauri_panel, CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask};

const LABEL: &str = "result";
const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 280.0;
/// Between the cursor and the panel's corner.
const OFFSET: f64 = 18.0;

tauri_panel! {
    panel!(ResultPanel {
        config: {
            can_become_key_window: true,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    PanelBuilder::<_, ResultPanel>::new(app, LABEL)
        .url(WebviewUrl::App("result.html".into()))
        .size(LogicalSize::new(WIDTH, HEIGHT).into())
        .level(PanelLevel::Floating)
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        .with_window(|w| {
            w.decorations(false)
                .transparent(true)
                .visible(false)
                .skip_taskbar(true)
                .focused(false)
        })
        .collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary())
        .transparent(true)
        .has_shadow(false)
        .hides_on_deactivate(false)
        .no_activate(true)
        .build()?;
    Ok(())
}

/// Shows `text` under `label` ("Explain", "Summary") next to the cursor.
pub fn show(app: &AppHandle, label: &str, text: &str) {
    let _ = app.emit_to(LABEL, "result-show", (label, text));
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Ok(panel) = app2.get_webview_panel(LABEL) else {
            return;
        };
        if let Some(window) = app2.get_webview_window(LABEL) {
            place(&app2, &window);
        }
        panel.order_front_regardless();
    });
}

/// Beside the cursor, kept inside the screen's usable area.
fn place(app: &AppHandle, window: &tauri::WebviewWindow) {
    let Ok(cursor) = app.cursor_position() else { return };
    let Some(monitor) = app.monitor_from_point(cursor.x, cursor.y).ok().flatten() else {
        return;
    };
    let scale = monitor.scale_factor();
    let at = cursor.to_logical::<f64>(scale);
    let area = monitor.work_area();
    let (pos, size) = (
        area.position.to_logical::<f64>(scale),
        area.size.to_logical::<f64>(scale),
    );
    let mut x = at.x + OFFSET;
    let mut y = at.y + OFFSET;
    if x + WIDTH > pos.x + size.width {
        x = at.x - OFFSET - WIDTH;
    }
    if y + HEIGHT > pos.y + size.height {
        y = at.y - OFFSET - HEIGHT;
    }
    let _ = window.set_position(LogicalPosition::new(x.max(pos.x), y.max(pos.y)));
}

#[tauri::command]
pub fn result_hide(app: AppHandle) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Ok(panel) = app2.get_webview_panel(LABEL) {
            panel.hide();
        }
    });
}

#[tauri::command]
pub fn result_copy(text: String) {
    crate::paste::copy_text(text);
}
