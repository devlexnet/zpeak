use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;

use crate::{console, indicator};

/// How long after launch to look where macOS put the icon.
const SETTLE: Duration = Duration::from_secs(3);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let console = MenuItem::with_id(app, "console", "Open Console…", true, None::<&str>)?;
    let paste_last = MenuItem::with_id(app, "paste-last", "Paste Last Dictation", true, None::<&str>)?;
    let again = MenuItem::with_id(app, "transcribe-again", "Transcribe Again", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("Cmd+,"))?;
    let help = MenuItem::with_id(app, "help", "Help…", true, None::<&str>)?;
    let setup = MenuItem::with_id(app, "setup", "Set Up Zpeak…", true, None::<&str>)?;
    let power = MenuItem::with_id(app, "power", TURN_OFF, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Zpeak", true, Some("Cmd+Q"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let separator2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &console,
            &paste_last,
            &again,
            &separator,
            &settings,
            &help,
            &setup,
            &separator2,
            &power,
            &quit,
        ],
    )?;
    app.manage(TrayMenu(menu.clone()));
    app.manage(PowerItems { power, setup });

    TrayIconBuilder::with_id("zpeak")
        .icon(Image::from_bytes(IDLE)?)
        .icon_as_template(true)
        .tooltip("Zpeak")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if matches!(current(), State::Speaking | State::Thinking | State::Paused) {
                    crate::read_aloud::stop(tray.app_handle().clone());
                }
            }
        })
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
            "transcribe-again" => {
                let app = app.clone();
                std::thread::spawn(move || crate::dictation::transcribe_again(&app));
            }
            "power" => crate::power::toggle(app),
            "update" => crate::updater::install(app),
            id if id.starts_with("language:") => {
                crate::settings::choose_dictation_language(app, &id["language:".len()..]);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    // Zpeak stays off across restarts.
    sync_power(app);
    Ok(())
}

const TURN_OFF: &str = "Turn Zpeak Off";
const TURN_ON: &str = "Turn Zpeak On";

/// The menu items that follow the off switch. Setup tries the microphone and the Hotkeys, so it
/// needs Zpeak on.
struct PowerItems {
    power: MenuItem<tauri::Wry>,
    setup: MenuItem<tauri::Wry>,
}

/// Shows whether Zpeak is on: its icon is struck through while it is off.
pub fn sync_power(app: &AppHandle) {
    let on = crate::power::on(app);
    let items = app.state::<PowerItems>();
    let _ = items.power.set_text(if on { TURN_OFF } else { TURN_ON });
    let _ = items.setup.set_enabled(on);
    if let Some(tray) = app.tray_by_id("zpeak") {
        let _ = tray.set_tooltip(Some(resting_tooltip(app)));
    }
    // While animating, the plain icon comes back by itself once Zpeak is idle.
    if !ANIMATING.load(Ordering::Relaxed) {
        set_icon(app, resting_icon(app));
    }
}

fn resting_icon(app: &AppHandle) -> &'static [u8] {
    if crate::power::on(app) {
        IDLE
    } else {
        OFF
    }
}

fn resting_tooltip(app: &AppHandle) -> &'static str {
    if crate::power::on(app) {
        "Zpeak"
    } else {
        "Zpeak is off"
    }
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

/// What the Tray icon shows (SPEC → Tray icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Idle = 0,
    /// Read Aloud is speaking: the speed lines pulse, and a click stops it.
    Speaking = 1,
    /// Dictation is finishing: dots fill in.
    Working = 2,
    /// A Skill is thinking before Read Aloud speaks: dots fill in, and a click stops it.
    Thinking = 3,
    /// Read Aloud is paused: the speed lines stand still, and a click stops it.
    Paused = 4,
}

static STATE: AtomicU8 = AtomicU8::new(State::Idle as u8);
static ANIMATING: AtomicBool = AtomicBool::new(false);

const IDLE: &[u8] = include_bytes!("../icons/tray.png");
const OFF: &[u8] = include_bytes!("../icons/tray-off.png");
const SPEAKING: [&[u8]; 4] = [
    include_bytes!("../icons/tray-speaking-0.png"),
    include_bytes!("../icons/tray-speaking-1.png"),
    include_bytes!("../icons/tray-speaking-2.png"),
    include_bytes!("../icons/tray-speaking-3.png"),
];
const WORKING: [&[u8]; 4] = [
    include_bytes!("../icons/tray-working-0.png"),
    include_bytes!("../icons/tray-working-1.png"),
    include_bytes!("../icons/tray-working-2.png"),
    include_bytes!("../icons/tray-working-3.png"),
];

fn current() -> State {
    match STATE.load(Ordering::Relaxed) {
        1 => State::Speaking,
        2 => State::Working,
        3 => State::Thinking,
        4 => State::Paused,
        _ => State::Idle,
    }
}

/// Shows `state` on the Tray icon. While Read Aloud speaks or a Skill thinks, a left click stops
/// it instead of opening the menu (a right click still opens it).
pub fn show(app: &AppHandle, state: State) {
    if STATE.swap(state as u8, Ordering::Relaxed) == state as u8 {
        return;
    }
    if let Some(tray) = app.tray_by_id("zpeak") {
        let stops = matches!(state, State::Speaking | State::Thinking | State::Paused);
        let _ = tray.set_show_menu_on_left_click(!stops);
        let _ = tray.set_tooltip(Some(if stops {
            "Zpeak: click to stop"
        } else {
            resting_tooltip(app)
        }));
    }
    if state != State::Idle && !ANIMATING.swap(true, Ordering::Relaxed) {
        let app = app.clone();
        std::thread::spawn(move || animate(&app));
    }
}

/// Cycles the current state's frames until Zpeak is idle again, then puts the plain icon back.
fn animate(app: &AppHandle) {
    let mut frame = 0;
    let mut shown: Option<&[u8]> = None;
    loop {
        let (frames, every) = match current() {
            State::Speaking => (&SPEAKING[..], Duration::from_millis(160)),
            State::Working | State::Thinking => (&WORKING[..], Duration::from_millis(280)),
            State::Paused => (&SPEAKING[..1], Duration::from_millis(160)),
            State::Idle => {
                set_icon(app, resting_icon(app));
                shown = None;
                ANIMATING.store(false, Ordering::Relaxed);
                // Busy again between the check and the flag: keep going, unless another took over.
                if current() == State::Idle || ANIMATING.swap(true, Ordering::Relaxed) {
                    return;
                }
                continue;
            }
        };
        let png = frames[frame % frames.len()];
        if shown.is_none_or(|s| !std::ptr::eq(s, png)) {
            set_icon(app, png);
            shown = Some(png);
        }
        frame += 1;
        std::thread::sleep(every);
    }
}

fn set_icon(app: &AppHandle, png: &[u8]) {
    if let (Some(tray), Ok(image)) = (app.tray_by_id("zpeak"), Image::from_bytes(png)) {
        let _ = tray.set_icon_with_as_template(Some(image), true);
    }
}

/// The Tray's menu, to add the Update item to when an update is found.
struct TrayMenu(Menu<tauri::Wry>);

/// The Dictation Language submenu, under Transcribe Again, while the user has more than one
/// language: each language and auto-detect, the current one ticked.
pub fn sync_languages(app: &AppHandle) {
    let menu = &app.state::<TrayMenu>().0;
    if let Some(old) = menu.get("language") {
        if let Some(old) = old.as_submenu() {
            let _ = menu.remove(old);
        }
    }
    let settings = app.state::<crate::settings::Store>().get();
    if settings.languages.len() < 2 {
        return;
    }
    let result = (|| {
        let submenu = Submenu::with_id(app, "language", "Dictation Language", true)?;
        let choices = settings
            .languages
            .iter()
            .map(|code| (code.as_str(), crate::languages::name(code).unwrap_or(code)))
            .chain([(crate::languages::AUTO, "Auto-detect")]);
        for (code, name) in choices {
            let ticked = settings.dictation_language == code;
            let item = CheckMenuItem::with_id(app, format!("language:{code}"), name, true, ticked, None::<&str>)?;
            submenu.append(&item)?;
        }
        let at = menu
            .items()?
            .iter()
            .position(|i| i.id() == "transcribe-again")
            .map_or(0, |i| i + 1);
        menu.insert(&submenu, at)
    })();
    if let Err(err) = result {
        log::error!("Tray: could not add the Dictation Language menu: {err}");
    }
}

/// Puts "Update to Zpeak <version>" at the top of the Tray menu, or renames it for a newer one.
pub fn offer_update(app: &AppHandle, version: &str) {
    let text = format!("Update to Zpeak {version}…");
    let menu = &app.state::<TrayMenu>().0;
    if let Some(item) = menu.get("update").and_then(|i| i.as_menuitem().cloned()) {
        let _ = item.set_text(text);
        return;
    }
    let added = MenuItem::with_id(app, "update", text, true, None::<&str>)
        .and_then(|item| menu.insert(&item, 0))
        .and_then(|_| PredefinedMenuItem::separator(app))
        .and_then(|sep| menu.insert(&sep, 1));
    if let Err(err) = added {
        log::error!("Tray: could not add the Update item: {err}");
    }
}
