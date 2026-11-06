//! Reads the Selection from the frontmost app through the macOS Accessibility API.
//! Never falls back to the clipboard (SPEC: No Selection).

use std::ffi::c_void;

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};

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

/// The marked text in the frontmost app, or None when nothing is marked.
pub fn capture() -> Option<String> {
    let (pid, name, bundle) = frontmost()?;
    if bundle == GHOSTTY {
        return ghostty_selection();
    }
    let app = owned(unsafe { AXUIElementCreateApplication(pid) })?;
    unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 0.25) };
    // Electron and Chromium apps build their accessibility tree only on request.
    enable_manual_accessibility(&app);
    let text = selected_text(&app, &name).or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(60));
        selected_text(&app, &name)
    })?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn ghostty_selection() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let board = NSPasteboard::pasteboardWithName(&objc2_foundation::NSString::from_str(GHOSTTY_SELECTION));
    let text = board.stringForType(unsafe { NSPasteboardTypeString })?.to_string();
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
