//! Reads the Selection from the frontmost app through the macOS Accessibility API.
//! Falls back to the clipboard only when the user turned on "Read what I just copied" (for
//! terminals that draw their own selection) and the clipboard changed in the last few seconds.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use objc2::rc::Retained;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

type AXUIElementRef = *const c_void;
type AXError = i32;
const AX_SUCCESS: AXError = 0;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(element: AXUIElementRef, attribute: CFStringRef, value: *mut CFTypeRef)
        -> AXError;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        parameter: CFTypeRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetAttributeValue(element: AXUIElementRef, attribute: CFStringRef, value: CFTypeRef) -> AXError;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> AXError;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
}

/// `kAXValueCFRangeType`.
const AX_VALUE_CF_RANGE: u32 = 4;

#[repr(C)]
#[derive(Default)]
struct CfRange {
    location: isize,
    length: isize,
}

/// Whether Zpeak may read other apps and send key presses. With `prompt`,
/// macOS shows its "allow Accessibility" dialog when not yet trusted.
pub fn trusted(prompt: bool) -> bool {
    if !prompt {
        return unsafe { AXIsProcessTrusted() };
    }
    let key = CFString::new("AXTrustedCheckOptionPrompt");
    let options = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef() as *const c_void) }
}

/// Ghostty keeps its mouse selection on this pasteboard of its own (its
/// copy-on-select), apart from the user's clipboard. Ghostty offers no
/// Selection through Accessibility, so this is the only way to read it.
const GHOSTTY: &str = "com.mitchellh.ghostty";
const GHOSTTY_SELECTION: &str = "com.mitchellh.ghostty.selection";

/// The frontmost app's process id, name and bundle id.
pub fn frontmost() -> Option<(i32, String, String)> {
    let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let name = app.localizedName().map(|n| n.to_string()).unwrap_or_default();
    let bundle = app.bundleIdentifier().map(|n| n.to_string()).unwrap_or_default();
    Some((app.processIdentifier(), name, bundle))
}

/// The marked text in the frontmost app, or None when nothing is marked. With "Read what I just
/// copied" on, a copy from the last few seconds stands in for an empty Selection.
pub fn capture() -> Option<String> {
    let (pid, name, bundle) = frontmost()?;
    if bundle == GHOSTTY {
        return recent_copy(true).or_else(ghostty_selection);
    }
    marked(pid, &name).or_else(|| recent_copy(false))
}

fn marked(pid: i32, name: &str) -> Option<String> {
    let app = owned(unsafe { AXUIElementCreateApplication(pid) })?;
    unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 0.25) };
    // Electron and Chromium apps build their accessibility tree only on request.
    enable_manual_accessibility(&app);
    let text = selected_text(&app, name).or_else(|| {
        std::thread::sleep(Duration::from_millis(60));
        selected_text(&app, name)
    })?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn ghostty_selection() -> Option<String> {
    let text = ghostty_board()
        .stringForType(unsafe { NSPasteboardTypeString })?
        .to_string();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Text fields answer AXSelectedText; web pages in Safari and Chrome often
/// answer only with a text-marker range, which is turned into a string.
fn selected_text(app: &CFType, app_name: &str) -> Option<String> {
    let focused = match attribute(app, "AXFocusedUIElement") {
        Ok(f) => f,
        Err(err) => {
            log::info!("Selection: {app_name} has no focused element (AXError {err})");
            return None;
        }
    };
    if let Ok(text) = attribute(&focused, "AXSelectedText") {
        if let Some(text) = text
            .downcast::<CFString>()
            .map(|s| s.to_string())
            .filter(|t| !t.trim().is_empty())
        {
            return Some(text);
        }
    }
    let range = match attribute(&focused, "AXSelectedTextMarkerRange") {
        Ok(r) => r,
        Err(err) => {
            log::info!("Selection: {app_name} offers no selected text (AXError {err})");
            return None;
        }
    };
    let name = CFString::new("AXStringForTextMarkerRange");
    let mut value: CFTypeRef = std::ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            focused.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            range.as_CFTypeRef(),
            &mut value,
        )
    };
    if err != AX_SUCCESS {
        log::info!("Selection: {app_name} could not turn its text-marker range into text (AXError {err})");
        return None;
    }
    owned(value)?.downcast::<CFString>().map(|s| s.to_string())
}

/// The text field the user is typing in, held to read its text again later (Learning from
/// corrections). Its text is read only into memory, never logged or stored.
pub struct Field(CFType);

// SAFETY: an AXUIElement is a CoreFoundation object the Accessibility API may be called on from
// any thread; Field only reads attributes.
unsafe impl Send for Field {}

impl Field {
    /// The focused element of the frontmost app, when it has text.
    pub fn focused() -> Option<Field> {
        let (pid, _, _) = frontmost()?;
        let app = owned(unsafe { AXUIElementCreateApplication(pid) })?;
        unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 0.2) };
        enable_manual_accessibility(&app);
        let focused = attribute(&app, "AXFocusedUIElement").ok()?;
        // Never a password field.
        let secure = attribute(&focused, "AXSubrole")
            .ok()
            .and_then(|s| s.downcast::<CFString>())
            .is_some_and(|s| s == "AXSecureTextField");
        let field = Field(focused);
        (!secure && field.text().is_some()).then_some(field)
    }

    /// All of its text.
    pub fn text(&self) -> Option<String> {
        attribute(&self.0, "AXValue")
            .ok()?
            .downcast::<CFString>()
            .map(|s| s.to_string())
    }

    /// Up to `before` characters before the Insertion Point and `after` after it.
    pub fn around_cursor(&self, before: usize, after: usize) -> Option<String> {
        let text = self.text()?;
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let at = attribute(&self.0, "AXSelectedTextRange")
            .ok()
            .and_then(|range| {
                let mut r = CfRange::default();
                let ok = unsafe {
                    AXValueGetValue(
                        range.as_CFTypeRef(),
                        AX_VALUE_CF_RANGE,
                        &mut r as *mut CfRange as *mut c_void,
                    )
                };
                ok.then_some(r.location.max(0) as usize)
            })
            .unwrap_or(utf16.len())
            .min(utf16.len());
        let head = String::from_utf16_lossy(&utf16[..at]);
        let tail = String::from_utf16_lossy(&utf16[at..]);
        let head: String = head
            .chars()
            .rev()
            .take(before)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let tail: String = tail.chars().take(after).collect();
        Some(format!("{head}{tail}"))
    }
}

/// The frontmost window's title (a mail's subject, a document's name), for names to spell.
pub fn window_title() -> Option<String> {
    let (pid, _, _) = frontmost()?;
    let app = owned(unsafe { AXUIElementCreateApplication(pid) })?;
    unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 0.2) };
    attribute(&attribute(&app, "AXFocusedWindow").ok()?, "AXTitle")
        .ok()?
        .downcast::<CFString>()
        .map(|s| s.to_string())
}

fn enable_manual_accessibility(app: &CFType) {
    let name = CFString::new("AXManualAccessibility");
    unsafe {
        AXUIElementSetAttributeValue(
            app.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            CFBoolean::true_value().as_CFTypeRef(),
        );
    }
}

fn attribute(element: &CFType, name: &str) -> Result<CFType, AXError> {
    let name = CFString::new(name);
    let mut value: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element.as_CFTypeRef(), name.as_concrete_TypeRef(), &mut value) };
    if err != AX_SUCCESS {
        return Err(err);
    }
    owned(value).ok_or(AX_SUCCESS)
}

fn owned(ptr: CFTypeRef) -> Option<CFType> {
    (!ptr.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(ptr) })
}

/// How recent a copy must be for "Read what I just copied".
pub const RECENT_COPY: Duration = Duration::from_secs(10);
const WATCH_EVERY: Duration = Duration::from_millis(250);

/// What the watcher knows of one pasteboard.
#[derive(Clone, Copy, Default)]
struct Seen {
    /// The change count last seen, and when it was first seen changing (None for the count the
    /// watcher started with). None before the first look.
    last: Option<(isize, Option<Instant>)>,
}

impl Seen {
    fn look(&mut self, count: isize) {
        self.last = match self.last {
            Some((seen, at)) if seen == count => Some((seen, at)),
            None => Some((count, None)),
            Some(_) => Some((count, Some(Instant::now()))),
        };
    }

    /// When the pasteboard, now at `count`, last changed: a change since the watcher last looked
    /// is "now"; one from before the watcher started is unknown (None).
    fn changed_at(&self, count: isize) -> Option<Instant> {
        match self.last {
            Some((seen, at)) if seen == count => at,
            Some(_) => Some(Instant::now()),
            None => None,
        }
    }
}

/// Watches the clipboard and Ghostty's selection pasteboard while "Read what I just copied" is
/// on. Only change counts are read here, never contents, until Read Aloud asks.
#[derive(Clone, Copy, Default)]
struct Watch {
    clipboard: Seen,
    ghostty: Seen,
    /// The clipboard's change count after Zpeak's own last write (a paste, or putting it back).
    ours: Option<isize>,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch {
    clipboard: Seen { last: None },
    ghostty: Seen { last: None },
    ours: None,
});
static WATCHING: AtomicBool = AtomicBool::new(false);

fn ghostty_board() -> Retained<NSPasteboard> {
    NSPasteboard::pasteboardWithName(&NSString::from_str(GHOSTTY_SELECTION))
}

/// Starts or stops watching, to follow the "Read what I just copied" setting. Off costs nothing.
pub fn watch_clipboard(on: bool) {
    if !on {
        WATCHING.store(false, Ordering::Relaxed);
        return;
    }
    if WATCHING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        // Forget what an earlier watch saw: a copy from before it was turned on isn't recent.
        {
            let mut watch = WATCH.lock().unwrap();
            watch.clipboard = Seen::default();
            watch.ghostty = Seen::default();
        }
        while WATCHING.load(Ordering::Relaxed) {
            let clipboard = NSPasteboard::generalPasteboard().changeCount();
            let ghostty = ghostty_board().changeCount();
            let mut watch = WATCH.lock().unwrap();
            watch.clipboard.look(clipboard);
            watch.ghostty.look(ghostty);
            drop(watch);
            std::thread::sleep(WATCH_EVERY);
        }
    });
}

/// Zpeak wrote the clipboard itself; that is not something the user copied.
pub fn ours(count: isize) {
    WATCH.lock().unwrap().ours = Some(count);
}

/// Whether to read the clipboard: the user copied to it within `window`, and (in Ghostty) more
/// recently than Ghostty's own selection changed, which otherwise keeps an old selection.
fn read_clipboard(watch: &Watch, clipboard: isize, ghostty: Option<isize>, window: Duration) -> bool {
    if watch.ours == Some(clipboard) {
        return false;
    }
    let Some(copied) = watch.clipboard.changed_at(clipboard) else {
        return false;
    };
    if copied.elapsed() >= window {
        return false;
    }
    match ghostty.and_then(|count| watch.ghostty.changed_at(count)) {
        Some(selected) => copied > selected,
        None => true,
    }
}

/// The clipboard's text, when "Read what I just copied" is on and the user just copied it.
/// `in_ghostty` also weighs Ghostty's selection pasteboard.
fn recent_copy(in_ghostty: bool) -> Option<String> {
    if !WATCHING.load(Ordering::Relaxed) {
        return None;
    }
    let board = NSPasteboard::generalPasteboard();
    let ghostty = in_ghostty.then(|| ghostty_board().changeCount());
    if !read_clipboard(&WATCH.lock().unwrap(), board.changeCount(), ghostty, RECENT_COPY) {
        return None;
    }
    let text = board.stringForType(unsafe { NSPasteboardTypeString })?.to_string();
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    log::info!("Selection: reading what was just copied");
    Some(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(10);

    fn seen(count: isize, at: Option<Instant>) -> Seen {
        Seen {
            last: Some((count, at)),
        }
    }

    fn watch(clipboard: Seen, ghostty: Seen, ours: Option<isize>) -> Watch {
        Watch {
            clipboard,
            ghostty,
            ours,
        }
    }

    fn ago(secs: u64) -> Option<Instant> {
        Some(Instant::now() - Duration::from_secs(secs))
    }

    #[test]
    fn a_copy_seen_a_moment_ago_is_read() {
        assert!(read_clipboard(
            &watch(seen(5, ago(1)), Seen::default(), None),
            5,
            None,
            WINDOW
        ));
    }

    #[test]
    fn an_old_copy_is_not_read() {
        assert!(!read_clipboard(
            &watch(seen(5, ago(30)), Seen::default(), None),
            5,
            None,
            WINDOW
        ));
    }

    #[test]
    fn the_clipboard_from_before_the_watch_is_not_read() {
        assert!(!read_clipboard(
            &watch(seen(5, None), Seen::default(), None),
            5,
            None,
            WINDOW
        ));
    }

    #[test]
    fn a_change_the_watcher_has_not_seen_yet_is_read() {
        assert!(read_clipboard(
            &watch(seen(5, None), Seen::default(), None),
            6,
            None,
            WINDOW
        ));
    }

    #[test]
    fn zpeaks_own_paste_or_restore_is_not_a_copy() {
        assert!(!read_clipboard(
            &watch(seen(7, ago(1)), Seen::default(), Some(7)),
            7,
            None,
            WINDOW
        ));
        assert!(!read_clipboard(
            &watch(seen(5, None), Seen::default(), Some(7)),
            7,
            None,
            WINDOW
        ));
    }

    #[test]
    fn in_ghostty_a_fresh_copy_beats_an_old_selection() {
        let w = watch(seen(5, ago(2)), seen(9, ago(60)), None);
        assert!(read_clipboard(&w, 5, Some(9), WINDOW));
        let w = watch(seen(5, ago(2)), seen(9, None), None);
        assert!(read_clipboard(&w, 5, Some(9), WINDOW));
    }

    #[test]
    fn in_ghostty_a_newer_selection_beats_the_copy() {
        let w = watch(seen(5, ago(5)), seen(9, ago(1)), None);
        assert!(!read_clipboard(&w, 5, Some(9), WINDOW));
    }
}
