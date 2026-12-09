//! The Listening Indicator, also used for short hints such as "No text selected".
//!
//! A non-activating NSPanel created hidden at launch: showing it costs no
//! window creation (50 ms budget) and never moves focus off the user's app,
//! so the Insertion Point stays where it was.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl};

use crate::settings::{Place, Store};
use tauri_nspanel::{tauri_panel, CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask};

const LABEL: &str = "indicator";
// Tall enough for an Instruction's question; the pill sits at the bottom, and the rest of
// the panel is transparent and lets clicks through.
const WIDTH: f64 = 460.0;
const HEIGHT: f64 = 200.0;
/// Gap between the pill and the edge of the screen's usable area.
const MARGIN: f64 = 24.0;
/// The transparent room round the pill inside the panel (indicator.css: body padding).
const INSET: f64 = 8.0;
const HINT_FOR: Duration = Duration::from_millis(1400);

tauri_panel! {
    panel!(IndicatorPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

/// Bumped on every show, so a hint's delayed hide never hides a newer state.
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Show<'a> {
    Listening,
    Working,
    Hint {
        text: &'a str,
    },
    /// An Instruction waiting for Return (or 1–3) or Esc.
    Ask {
        options: &'a [String],
    },
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    PanelBuilder::<_, IndicatorPanel>::new(app, LABEL)
        .url(WebviewUrl::App("indicator.html".into()))
        .size(LogicalSize::new(WIDTH, HEIGHT).into())
        .level(PanelLevel::Status)
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        // The web view must be transparent too, or it paints a white box round the pill.
        .with_window(|w| {
            w.decorations(false)
                .transparent(true)
                .visible(false)
                .skip_taskbar(true)
                .focused(false)
        })
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .stationary(),
        )
        .transparent(true)
        .has_shadow(false)
        .ignores_mouse_events(true)
        .hides_on_deactivate(false)
        .no_activate(true)
        .build()?;
    Ok(())
}

pub fn listen(app: &AppHandle) {
    show(app, Show::Listening);
}

pub fn working(app: &AppHandle) {
    let _ = app.emit_to(LABEL, "indicator", Show::Working);
}

pub fn hint(app: &AppHandle, text: &str) {
    log::info!("Hint: {text}");
    private_hint(app, text);
}

/// A hint that may hold what the user said (an Instruction, a file name), so it is never logged.
pub fn private_hint(app: &AppHandle, text: &str) {
    hint_for(app, text, HINT_FOR);
}

/// A hint that stays up for `long`, for messages too long to read in a glance.
pub fn hint_for(app: &AppHandle, text: &str, long: Duration) {
    let generation = show(app, Show::Hint { text });
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(long);
        if GENERATION.load(Ordering::Relaxed) == generation {
            hide(&app);
        }
    });
}

/// Shows what an Instruction will do and stays up until `hide` or a hint replaces it.
pub fn ask(app: &AppHandle, options: &[String]) {
    show(app, Show::Ask { options });
}

/// What Dictation has heard so far, shown above the Listening Indicator while listening. Never logged.
pub fn preview(app: &AppHandle, text: &str) {
    let _ = app.emit_to(LABEL, "indicator-text", text);
}

pub fn level(app: &AppHandle, rms: f32) {
    let _ = app.emit_to(LABEL, "indicator-level", rms);
}

pub fn hide(app: &AppHandle) {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Ok(panel) = app2.get_webview_panel(LABEL) {
            panel.hide();
        }
    });
}

fn show(app: &AppHandle, what: Show) -> u64 {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = app.emit_to(LABEL, "indicator", what);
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
    generation
}

/// Where the user chose (Settings → Dictation), on the screen the mouse is on.
fn place(app: &AppHandle, window: &tauri::WebviewWindow) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let pos = area.position.to_logical::<f64>(scale);
    let size = area.size.to_logical::<f64>(scale);
    let place = app.state::<Store>().get().indicator;
    let x = match place {
        Place::TopLeft | Place::BottomLeft => pos.x + MARGIN - INSET,
        Place::TopCenter | Place::BottomCenter => pos.x + (size.width - WIDTH) / 2.0,
        Place::TopRight | Place::BottomRight => pos.x + size.width - WIDTH - MARGIN + INSET,
    };
    let y = match place {
        Place::TopLeft | Place::TopCenter | Place::TopRight => pos.y + MARGIN - INSET,
        _ => pos.y + size.height - HEIGHT - MARGIN + INSET,
    };
    // The page lines the pill up with that edge or corner, and grows it away from it.
    let _ = app.emit_to(LABEL, "indicator-place", place);
    let _ = window.set_position(LogicalPosition::new(x, y));
}
