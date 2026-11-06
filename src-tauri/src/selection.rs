//! Reads the Selection from the focused app through the macOS Accessibility API.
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
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(element: AXUIElementRef, attribute: CFStringRef, value: *mut CFTypeRef)
        -> AXError;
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

/// The marked text in the focused app, or None when nothing is marked.
pub fn capture() -> Option<String> {
    let system = owned(unsafe { AXUIElementCreateSystemWide() })?;
    unsafe { AXUIElementSetMessagingTimeout(system.as_CFTypeRef(), 0.25) };
    let app = attribute(&system, "AXFocusedApplication")?;
    // Electron and Chromium apps build their accessibility tree only on request.
    enable_manual_accessibility(&app);
    let text = selected_text(&app).or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(60));
        selected_text(&app)
    })?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn selected_text(app: &CFType) -> Option<String> {
    let focused = attribute(app, "AXFocusedUIElement")?;
    let value = attribute(&focused, "AXSelectedText")?;
    value.downcast::<CFString>().map(|s| s.to_string())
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

fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let name = CFString::new(name);
    let mut value: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element.as_CFTypeRef(), name.as_concrete_TypeRef(), &mut value) };
    if err != AX_SUCCESS {
        return None;
    }
    owned(value)
}

fn owned(ptr: CFTypeRef) -> Option<CFType> {
    (!ptr.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(ptr) })
}
