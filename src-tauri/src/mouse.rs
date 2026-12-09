//! Mouse-button Hotkeys, such as the side buttons of a mouse.
//!
//! A Hotkey accelerator like "Mouse4" or "Control+Mouse5" names a mouse
//! button, numbered as people count them: 3 is the middle button, 4 and 5 the
//! side buttons. An event tap watches those buttons and swallows the ones
//! bound to Zpeak, so a bound side button no longer also goes Back in a browser.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use core_foundation::base::TCFType;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
use core_graphics::event::{
    CGEvent, CGEventField, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use tauri::{AppHandle, Emitter};

use crate::hotkey;
use crate::settings::Target;

/// The lowest button a Hotkey may use; 1 and 2 are the main buttons.
const FIRST_BUTTON: u32 = 3;

/// Bound accelerators, in canonical form.
static BINDINGS: Mutex<Option<HashMap<String, Target>>> = Mutex::new(None);
/// Buttons swallowed on press, so their release is swallowed too.
static HELD: Mutex<Option<HashMap<u32, Option<Target>>>> = Mutex::new(None);
/// While set, the next button press is reported to the Hotkey recorder.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// The tap's mach port, to switch it back on after macOS times it out.
static TAP: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapEnable(tap: *mut std::ffi::c_void, enable: bool);
}

/// The canonical form of a mouse accelerator, or None if it names a key.
pub fn parse(accelerator: &str) -> Option<String> {
    let mut parts: Vec<&str> = accelerator.split('+').collect();
    let button: u32 = parts.pop()?.strip_prefix("Mouse")?.parse().ok()?;
    if button < FIRST_BUTTON {
        return None;
    }
    let mut mods = 0;
    for part in parts {
        mods |= match part.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => 1,
            "alt" | "option" => 2,
            "shift" => 4,
            "super" | "command" | "cmd" | "meta" => 8,
            _ => return None,
        };
    }
    Some(canonical(mods, button))
}

fn canonical(mods: u8, button: u32) -> String {
    let names = [(1, "Control"), (2, "Alt"), (4, "Shift"), (8, "Super")];
    let mut parts: Vec<String> = names
        .iter()
        .filter(|(bit, _)| mods & bit != 0)
        .map(|(_, n)| n.to_string())
        .collect();
    parts.push(format!("Mouse{button}"));
    parts.join("+")
}

fn mods_of(event: &CGEvent) -> u8 {
    let flags = event.get_flags();
    [
        (CGEventFlags::CGEventFlagControl, 1),
        (CGEventFlags::CGEventFlagAlternate, 2),
        (CGEventFlags::CGEventFlagShift, 4),
        (CGEventFlags::CGEventFlagCommand, 8),
    ]
    .iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .fold(0, |m, (_, bit)| m | bit)
}

/// Binds `accelerator` (canonical) to `target`, replacing the target's old button.
pub fn bind(target: Target, accelerator: Option<String>) {
    let mut bindings = BINDINGS.lock().unwrap();
    let bindings = bindings.get_or_insert_with(HashMap::new);
    bindings.retain(|_, t| *t != target);
    if let Some(acc) = accelerator {
        log::info!("Hotkey registered: {acc} → {target:?}");
        bindings.insert(acc, target);
    }
}

/// While on, the next mouse-button press goes to the Hotkey recorder.
#[tauri::command]
pub fn record_mouse(on: bool) {
    RECORDING.store(on, Ordering::Relaxed);
}

/// Starts watching mouse buttons. The tap needs Accessibility, so until it is
/// granted this retries quietly in the background.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let tap = loop {
            // Creating a tap without Accessibility makes macOS show its prompt at once, before
            // Setup reaches the step that explains it; wait for the grant with a check that
            // never prompts.
            if !crate::selection::trusted(false) {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let app = app.clone();
            let tap = CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::Default,
                vec![CGEventType::OtherMouseDown, CGEventType::OtherMouseUp],
                move |_, kind, event| handle(&app, kind, event),
            );
            match tap {
                Ok(tap) => break tap,
                Err(()) => std::thread::sleep(Duration::from_secs(2)),
            }
        };
        TAP.store(tap.mach_port().as_concrete_TypeRef() as *mut _, Ordering::Relaxed);
        let source = tap.mach_port().create_runloop_source(0).expect("run loop source");
        CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
        tap.enable();
        log::info!("Mouse-button Hotkeys: watching");
        CFRunLoop::run_current();
    });
}

fn handle(app: &AppHandle, kind: CGEventType, event: &CGEvent) -> CallbackResult {
    let down = match kind {
        CGEventType::OtherMouseDown => true,
        CGEventType::OtherMouseUp => false,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            unsafe { CGEventTapEnable(TAP.load(Ordering::Relaxed), true) };
            return CallbackResult::Keep;
        }
        _ => return CallbackResult::Keep,
    };
    let field: CGEventField = EventField::MOUSE_EVENT_BUTTON_NUMBER;
    let button = event.get_integer_value_field(field) as u32 + 1;
    let mut held = HELD.lock().unwrap();
    let held = held.get_or_insert_with(HashMap::new);
    if !down {
        // Modifiers may already be up, so the release goes where the press went.
        return match held.remove(&button) {
            Some(Some(target)) => {
                on_main(app, target, false);
                CallbackResult::Drop
            }
            Some(None) => CallbackResult::Drop,
            None => CallbackResult::Keep,
        };
    }
    if button < FIRST_BUTTON {
        return CallbackResult::Keep;
    }
    let acc = canonical(mods_of(event), button);
    if RECORDING.swap(false, Ordering::Relaxed) {
        let _ = app.emit("mouse-hotkey", acc);
        held.insert(button, None);
        return CallbackResult::Drop;
    }
    let target = BINDINGS.lock().unwrap().as_ref().and_then(|b| b.get(&acc).copied());
    match target {
        Some(target) => {
            held.insert(button, Some(target));
            on_main(app, target, true);
            CallbackResult::Drop
        }
        None => CallbackResult::Keep,
    }
}

/// Runs the Hotkey on the main thread, where keyboard Hotkeys run too, and
/// returns at once: macOS disables a tap whose callback is slow.
fn on_main(app: &AppHandle, target: Target, pressed: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || hotkey::dispatch(&handle, target, pressed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mouse_accelerators() {
        assert_eq!(parse("Mouse4").as_deref(), Some("Mouse4"));
        assert_eq!(parse("alt+control+Mouse5").as_deref(), Some("Control+Alt+Mouse5"));
        assert_eq!(parse("Mouse1"), None);
        assert_eq!(parse("Control+Alt+KeyR"), None);
        assert_eq!(parse("Hyper+Mouse4"), None);
    }
}
