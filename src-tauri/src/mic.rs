//! Records mono audio from the default input device for Dictation.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Shared recording buffer at the device's native rate.
#[derive(Clone, Default)]
pub struct Recording {
    samples: Arc<Mutex<Vec<f32>>>,
    rate: Arc<AtomicU32>,
}

impl Recording {
    /// The device's sample rate, or 0 until the microphone is open.
    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    pub fn len(&self) -> usize {
        self.samples.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The loudest sample so far; 0.0 means the device delivered silence.
    pub fn peak(&self) -> f32 {
        self.samples.lock().unwrap().iter().fold(0.0, |m, s| m.max(s.abs()))
    }

    /// Takes everything recorded so far, for a listener that runs for hours.
    pub fn drain(&self) -> Vec<f32> {
        std::mem::take(&mut *self.samples.lock().unwrap())
    }

    pub fn slice(&self, from: usize, to: usize) -> Vec<f32> {
        let s = self.samples.lock().unwrap();
        s[from.min(s.len())..to.min(s.len())].to_vec()
    }
}

pub struct Mic {
    stop: std::sync::mpsc::Sender<()>,
    pub recording: Recording,
}

impl Mic {
    /// Starts recording and returns at once: opening the device takes 50–150 ms,
    /// which must not hold up the Listening Indicator. `on_level` receives the
    /// RMS of each device buffer; `on_error` runs if the device cannot open.
    /// `preferred` names the user's chosen microphone; None means automatic.
    pub fn start(
        preferred: Option<String>,
        on_level: impl Fn(f32) + Send + 'static,
        on_error: impl FnOnce(String) + Send + 'static,
    ) -> Self {
        let recording = Recording::default();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let rec = recording.clone();
        std::thread::spawn(move || match open(&rec, preferred.as_deref(), on_level) {
            Ok(stream) => {
                let _ = stopped.recv();
                drop(stream);
            }
            Err(err) => on_error(err),
        });
        Self { stop, recording }
    }

    pub fn stop(self) -> Recording {
        let _ = self.stop.send(());
        self.recording
    }
}

pub fn debug() {
    for (_, d) in inputs() {
        println!("{} {:?}", d.name(), d.interface_type());
    }
    for d in cpal::default_host().input_devices().unwrap() {
        println!("id {:?}", d.id().map(|i| i.to_string()));
    }
    println!("lid closed: {}", lid_closed());
}

/// The names of the microphones the user can choose from.
pub fn names() -> Vec<String> {
    inputs().into_iter().map(|(_, d)| d.name().to_string()).collect()
}

/// The name of the microphone `preferred` resolves to right now.
pub fn current(preferred: Option<&str>) -> Option<String> {
    choose(preferred)
        .and_then(|d| d.description().ok())
        .map(|d| d.name().to_string())
}

fn inputs() -> Vec<(cpal::Device, cpal::DeviceDescription)> {
    let Ok(devices) = cpal::default_host().input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|d| d.description().ok().map(|desc| (d, desc)))
        .collect()
}

/// The user's chosen microphone if it is connected; otherwise the system
/// default, unless that is the built-in mic of a closed laptop, which records
/// silence: then the likeliest headset.
fn choose(preferred: Option<&str>) -> Option<cpal::Device> {
    let inputs = inputs();
    if let Some((d, _)) = preferred.and_then(|name| inputs.iter().find(|(_, desc)| desc.name() == name)) {
        return Some(d.clone());
    }
    let default = cpal::default_host().default_input_device();
    if default.as_ref().is_some_and(|d| rank(d) == Rank::BuiltIn) && lid_closed() {
        if let Some((d, _)) = inputs
            .iter()
            .filter(|(d, _)| rank(d) != Rank::BuiltIn)
            .min_by_key(|(d, _)| rank(d))
        {
            return Some(d.clone());
        }
    }
    default
}

/// How likely a microphone is to be the one the user talks into, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Headset,
    Other,
    BuiltIn,
}

/// cpal leaves the interface type unknown on macOS, so this reads CoreAudio's
/// device UID: "BuiltInMicrophoneDevice", "AppleUSBAudioEngine:…" for USB, and
/// a MAC address for Bluetooth.
fn rank(device: &cpal::Device) -> Rank {
    rank_uid(&device.id().map(|id| id.to_string()).unwrap_or_default())
}

fn rank_uid(uid: &str) -> Rank {
    let uid = uid.trim_start_matches("coreaudio:");
    let mac = uid.len() >= 17 && uid[..17].split('-').filter(|p| p.len() == 2).count() == 6;
    if uid.starts_with("BuiltIn") {
        Rank::BuiltIn
    } else if uid.starts_with("AppleUSBAudioEngine") || mac {
        Rank::Headset
    } else {
        Rank::Other
    }
}

/// Whether a laptop's lid is shut, which switches its built-in mic off.
#[cfg(target_os = "macos")]
fn lid_closed() -> bool {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::string::CFString;

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOServiceMatching(name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
        fn IOServiceGetMatchingService(main_port: u32, matching: *mut std::ffi::c_void) -> u32;
        fn IORegistryEntryCreateCFProperty(
            entry: u32,
            key: core_foundation::string::CFStringRef,
            allocator: *const std::ffi::c_void,
            options: u32,
        ) -> core_foundation::base::CFTypeRef;
        fn IOObjectRelease(object: u32) -> i32;
    }
    unsafe {
        // IOServiceGetMatchingService takes ownership of the matching dictionary.
        let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOPMrootDomain".as_ptr()));
        if service == 0 {
            return false;
        }
        let key = CFString::from_static_string("AppleClamshellState");
        let value = IORegistryEntryCreateCFProperty(service, key.as_concrete_TypeRef(), std::ptr::null(), 0);
        IOObjectRelease(service);
        if value.is_null() {
            return false;
        }
        CFType::wrap_under_create_rule(value)
            .downcast::<CFBoolean>()
            .is_some_and(bool::from)
    }
}

#[cfg(not(target_os = "macos"))]
fn lid_closed() -> bool {
    false
}

fn open(
    rec: &Recording,
    preferred: Option<&str>,
    on_level: impl Fn(f32) + Send + 'static,
) -> Result<cpal::Stream, String> {
    let device = choose(preferred).ok_or("no microphone")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("unsupported input format {}", config.sample_format()));
    }
    let config: cpal::StreamConfig = config.into();
    log::info!(
        "Microphone: {}, {} Hz, {} channel(s)",
        device.description().map(|d| d.name().to_string()).unwrap_or_default(),
        config.sample_rate,
        config.channels
    );
    let channels = config.channels as usize;
    rec.rate.store(config.sample_rate, Ordering::Relaxed);
    let buffer = rec.samples.clone();
    let stream = device
        .build_input_stream(
            config,
            move |data: &[f32], _| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|f| f.iter().sum::<f32>() / channels as f32)
                    .collect();
                let rms = (mono.iter().map(|s| s * s).sum::<f32>() / mono.len().max(1) as f32).sqrt();
                buffer.lock().unwrap().extend_from_slice(&mono);
                on_level(rms);
            },
            |err| log::error!("microphone: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_microphones_by_uid() {
        assert_eq!(rank_uid("coreaudio:BuiltInMicrophoneDevice"), Rank::BuiltIn);
        assert_eq!(
            rank_uid("coreaudio:AppleUSBAudioEngine:GN Netcom A/S:Jabra EVOLVE LINK MS:0000C4E24D660A:1"),
            Rank::Headset
        );
        assert_eq!(rank_uid("coreaudio:AC-80-0A-12-34-56:input"), Rank::Headset);
        assert_eq!(rank_uid("coreaudio:69EBBDE6-5119-4FF3-BF4C-30AA00000003"), Rank::Other);
    }
}
