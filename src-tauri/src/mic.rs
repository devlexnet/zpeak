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
    pub fn start(on_level: impl Fn(f32) + Send + 'static, on_error: impl FnOnce(String) + Send + 'static) -> Self {
        let recording = Recording::default();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let rec = recording.clone();
        std::thread::spawn(move || match open(&rec, on_level) {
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

fn open(rec: &Recording, on_level: impl Fn(f32) + Send + 'static) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_input_device().ok_or("no microphone")?;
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
