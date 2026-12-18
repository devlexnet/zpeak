//! Types Dictation's text at the Insertion Point by pasting it, then puts the
//! user's clipboard back the way it was.

use std::time::Duration;

use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};

const KEY_V: u16 = 9;
/// Long enough for the target app to read the pasteboard before we restore it.
const RESTORE_AFTER: Duration = Duration::from_millis(400);
/// Between two pastes of one Batch, so the app reads the first before the clipboard changes.
const PASTE_GAP: Duration = Duration::from_millis(250);
/// How long a paste waits for ⌃, ⌥, ⇧ and ⌘ to be let go before the text goes on the clipboard.
const KEYS_UP_WITHIN: Duration = Duration::from_secs(3);
/// A modifier that reads as down but hasn't changed for this long is stuck, not held: macOS can
/// miss a key-up (seen 2026-12-09 after a Dictation ended by voice, with no key touched), and
/// the next key press clears it. Nobody holds ⌥ still for this long while a paste waits.
const STUCK_AFTER: Duration = Duration::from_millis(2500);

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

/// History's Copy button: puts `text` on the clipboard, to stay.
#[tauri::command]
pub fn copy_text(text: String) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.setString_forType(&NSString::from_str(&text), unsafe { NSPasteboardTypeString });
}

pub fn type_text(text: &str) -> Result<(), String> {
    let mut batch = Batch::begin();
    let typed = batch.type_text(text);
    batch.end();
    typed
}

/// Several pastes with one save and restore of the user's clipboard, for Dictation typing while
/// the user talks: saving per paste could save the previous paste instead of the user's text.
pub struct Batch {
    saved: Option<Saved>,
    /// The clipboard's change count after our last paste.
    ours: Option<isize>,
    pasted_at: Option<std::time::Instant>,
}

impl Batch {
    pub fn begin() -> Self {
        Self {
            saved: None,
            ours: None,
            pasted_at: None,
        }
    }

    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        // Without Accessibility macOS drops the ⌘V without a word: the text would vanish.
        if !crate::selection::trusted(false) {
            return Err("no Accessibility permission".into());
        }
        if unsafe { IsSecureEventInputEnabled() } {
            return Err("a password field has secure input on".into());
        }
        keys_up()?;
        if let Some(gap) = self.pasted_at.and_then(|at| PASTE_GAP.checked_sub(at.elapsed())) {
            std::thread::sleep(gap);
        }
        let board = NSPasteboard::generalPasteboard();
        // Saved before the first paste, and again if the user copied something since the last.
        if self.saved.is_none() || self.ours.is_some_and(|ours| board.changeCount() != ours) {
            self.saved = Some(Saved(save(&board)));
        }
        board.clearContents();
        let item = NSPasteboardItem::new();
        item.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
        // Ask clipboard managers to ignore this short-lived entry.
        item.setData_forType(&NSData::new(), &NSString::from_str("org.nspasteboard.TransientType"));
        board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(item)]));
        self.ours = Some(board.changeCount());
        crate::selection::ours(board.changeCount());
        self.pasted_at = Some(std::time::Instant::now());
        press_paste()
    }

    /// Puts the user's clipboard back once the last paste has been read.
    pub fn end(self) {
        let (Some(saved), Some(ours)) = (self.saved, self.ours) else {
            return;
        };
        std::thread::spawn(move || {
            let saved = saved; // capture the Send wrapper, not its field
            std::thread::sleep(RESTORE_AFTER);
            let board = NSPasteboard::generalPasteboard();
            // Something else wrote to the clipboard meanwhile: leave it alone.
            if board.changeCount() == ours {
                restore(&board, saved.0);
                crate::selection::ours(board.changeCount());
            }
        });
    }
}

/// Waits for the modifier keys to be let go before Zpeak sends a key press of its own.
fn keys_up() -> Result<(), String> {
    // A modifier still down from the Hotkey (⌃⌥ after letting go of S) would turn ⌘V into
    // ⌃⌥⌘V, which a window manager or the app takes, and the text would vanish unnoticed.
    match wait_for_release(modifiers_held, KEYS_UP_WITHIN, Duration::from_millis(20)) {
        Some(waited) if waited >= Duration::from_millis(20) => {
            log::info!("Paste: waited {} ms for modifier keys to be let go", waited.as_millis());
        }
        Some(_) => {}
        None if stuck(seconds_since_modifier_change()) => {
            log::info!(
                "Paste: {} read as held but unchanged for {:.0} s; stuck, so pasting",
                held_modifiers().join(""),
                seconds_since_modifier_change()
            );
        }
        None => return Err(format!("a modifier key was held down ({})", held_modifiers().join(""))),
    }
    Ok(())
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
}

/// Whether ⌃, ⌥, ⇧ or ⌘ is physically held: a paste then would arrive as ⌃⌥⌘V, which window
/// managers and apps may take for something else. Asks for each modifier key, not the modifier
/// flags: our own ⌘V leaves ⌘ set in the flags, which made it look held for good.
pub fn modifiers_held() -> bool {
    !held_modifiers().is_empty()
}

const HID_SYSTEM_STATE: i32 = 1;

/// The modifiers that read as held, as symbols ("⌃⌥"), for the log and the hint.
pub fn held_modifiers() -> Vec<&'static str> {
    // Left and right ⌘, ⇧, ⌥ and ⌃.
    const KEYS: [(u16, &str); 8] = [
        (0x37, "⌘"),
        (0x36, "⌘"),
        (0x38, "⇧"),
        (0x3C, "⇧"),
        (0x3A, "⌥"),
        (0x3D, "⌥"),
        (0x3B, "⌃"),
        (0x3E, "⌃"),
    ];
    let mut held: Vec<&str> = KEYS
        .iter()
        .filter(|(key, _)| unsafe { CGEventSourceKeyState(HID_SYSTEM_STATE, *key) })
        .map(|(_, name)| *name)
        .collect();
    held.dedup();
    held
}

/// Seconds since a modifier key last went down or up.
fn seconds_since_modifier_change() -> f64 {
    const FLAGS_CHANGED: u32 = 12;
    unsafe { CGEventSourceSecondsSinceLastEventType(HID_SYSTEM_STATE, FLAGS_CHANGED) }
}

/// Whether modifiers that still read as held after waiting are stuck: unchanged for so long.
fn stuck(seconds_unchanged: f64) -> bool {
    seconds_unchanged >= STUCK_AFTER.as_secs_f64()
}

/// Waits while `held` says a key is down; how long it waited, or None if it gave up.
fn wait_for_release(held: impl Fn() -> bool, within: Duration, poll: Duration) -> Option<Duration> {
    let started = std::time::Instant::now();
    while held() {
        if started.elapsed() >= within {
            return None;
        }
        std::thread::sleep(poll);
    }
    Some(started.elapsed())
}

type Items = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;

/// The clipboard's previous contents, restored from a background thread.
struct Saved(Items);
// SAFETY: the saved NSData and type strings are immutable copies that nothing
// else references, so moving them to another thread is sound.
unsafe impl Send for Saved {}

fn save(board: &NSPasteboard) -> Items {
    let Some(items) = board.pasteboardItems() else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            item.types()
                .iter()
                .filter_map(|t| item.dataForType(&t).map(|d| (t.clone(), d)))
                .collect()
        })
        .collect()
}

fn restore(board: &NSPasteboard, saved: Items) {
    board.clearContents();
    if saved.is_empty() {
        return;
    }
    let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = saved
        .into_iter()
        .map(|entries| {
            let item = NSPasteboardItem::new();
            for (t, d) in entries {
                item.setData_forType(&d, &t);
            }
            ProtocolObject::from_retained(item)
        })
        .collect();
    board.writeObjects(&NSArray::from_retained_slice(&items));
}

fn press_paste() -> Result<(), String> {
    press(KEY_V, CGEventFlags::CGEventFlagCommand)
}

const KEY_DELETE: u16 = 51;

/// Deletes `count` characters before the Insertion Point, as Backspace would: "scratch that"
/// taking back what Dictation just typed. Waits for the modifier keys as a paste does: with ⌥
/// held, each Backspace would delete a whole word.
pub fn erase(count: usize) -> Result<(), String> {
    keys_up()?;
    for _ in 0..count {
        press(KEY_DELETE, CGEventFlags::CGEventFlagNull)?;
        std::thread::sleep(Duration::from_millis(3));
    }
    Ok(())
}

/// Presses and releases one key with modifiers, as if typed.
pub fn press(key: u16, flags: CGEventFlags) -> Result<(), String> {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| "no event source")?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), key, down).map_err(|_| "could not create key event")?;
        event.set_flags(flags);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn waits_until_the_keys_are_let_go() {
        let polls = Cell::new(0);
        let held = || {
            polls.set(polls.get() + 1);
            polls.get() < 3
        };
        assert!(wait_for_release(held, Duration::from_secs(1), Duration::from_millis(1)).is_some());
        assert_eq!(polls.get(), 3);
    }

    #[test]
    fn a_modifier_unchanged_while_the_paste_waited_is_stuck() {
        // Waited 3 s and nothing changed: stuck (a missed key-up).
        assert!(stuck(3.2));
        // Pressed a moment ago: really held.
        assert!(!stuck(0.4));
    }

    #[test]
    fn gives_up_when_a_key_stays_down() {
        assert!(wait_for_release(|| true, Duration::from_millis(20), Duration::from_millis(1)).is_none());
    }
}
