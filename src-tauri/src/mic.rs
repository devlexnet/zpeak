//! Records mono audio from the default input device for Dictation.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Shared recording buffer at the device's native rate.
#[derive(Clone, Default)]
pub struct Recording {
    samples: Arc<Mutex<Vec<f32>>>,
    pub rate: u32,
}

impl Recording {
    pub fn len(&self) -> usize {
        self.samples.lock().unwrap().len()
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
    /// Starts recording; `on_level` receives the RMS of each device buffer.
    pub fn start(on_level: impl Fn(f32) + Send + 'static) -> Result<Self, String> {
        let device = cpal::default_host().default_input_device().ok_or("no microphone")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("unsupported input format {}", config.sample_format()));
        }
        let config: cpal::StreamConfig = config.into();
        let channels = config.channels as usize;
        let recording = Recording {
            samples: Default::default(),
            rate: config.sample_rate,
        };

        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let (ready, started) = std::sync::mpsc::channel::<Result<(), String>>();
        let buffer = recording.samples.clone();
        std::thread::spawn(move || {
            let stream = device.build_input_stream(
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
            );
            let stream = match stream
                .map_err(|e| e.to_string())
                .and_then(|s| s.play().map(|_| s).map_err(|e| e.to_string()))
            {
                Ok(s) => s,
                Err(err) => return drop(ready.send(Err(err))),
            };
            let _ = ready.send(Ok(()));
            let _ = stopped.recv();
            drop(stream);
        });
        started.recv().map_err(|e| e.to_string())??;
        Ok(Self { stop, recording })
    }

    pub fn stop(self) -> Recording {
        let _ = self.stop.send(());
        self.recording
    }
}
