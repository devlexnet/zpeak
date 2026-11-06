//! Plays streamed mono samples on the default output device.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Controls shared by every playback: pause, volume and the output level.
#[derive(Clone)]
pub struct Output {
    pub paused: Arc<AtomicBool>,
    /// Volume as f32 bits, so the knob applies while speaking.
    gain: Arc<AtomicU32>,
    /// RMS of what was just played, as f32 bits; read off the audio thread.
    level: Arc<AtomicU32>,
}

impl Default for Output {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl Output {
    pub fn new(volume: f32) -> Self {
        Self {
            paused: Arc::default(),
            gain: Arc::new(AtomicU32::new(volume.to_bits())),
            level: Arc::default(),
        }
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    fn set_level(&self, rms: f32) {
        self.level.store(rms.to_bits(), Ordering::Relaxed);
    }

    pub fn set_volume(&self, volume: f32) {
        self.gain.store(volume.to_bits(), Ordering::Relaxed);
    }

    fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Relaxed))
    }
}

pub struct Player {
    queue: Arc<Mutex<VecDeque<f32>>>,
    fed: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Player {
    /// Opens the output device in the background, so synthesis can start at
    /// once. `stop` silences playback when set; `on_first_audio` runs when the
    /// device first plays real samples.
    pub fn start(
        source_rate: u32,
        stop: Arc<AtomicBool>,
        output: Output,
        on_first_audio: impl FnOnce() + Send + 'static,
    ) -> Self {
        let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let fed = Arc::new(AtomicBool::new(false));
        let (q, f) = (queue.clone(), fed.clone());
        // cpal streams are not Send on every platform, so one thread owns it.
        let thread = std::thread::spawn(move || {
            if let Err(err) = play(source_rate, &q, &f, &stop, output, on_first_audio) {
                log::error!("audio output: {err}");
            }
        });
        Self {
            queue,
            fed,
            thread: Mutex::new(Some(thread)),
        }
    }

    pub fn push(&self, samples: &[f32]) {
        self.queue.lock().unwrap().extend(samples);
    }

    /// Marks the end of input and blocks until playback finishes or is stopped.
    pub fn finish(&self) {
        self.fed.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

fn play(
    source_rate: u32,
    queue: &Arc<Mutex<VecDeque<f32>>>,
    fed: &Arc<AtomicBool>,
    stop: &Arc<AtomicBool>,
    output: Output,
    on_first_audio: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no audio output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("unsupported output format {}", config.sample_format()));
    }
    let config: cpal::StreamConfig = config.into();
    let channels = config.channels as usize;
    // Linear interpolation; Kokoro's 24 kHz speech has nothing near the
    // device's Nyquist limit, so this is clean enough.
    let step = source_rate as f64 / config.sample_rate as f64;
    let mut pos = 0.0f64;

    let drained = Arc::new(AtomicBool::new(false));
    let (q, f, s, d) = (queue.clone(), fed.clone(), stop.clone(), drained.clone());
    let mut on_first_audio = Some(on_first_audio);
    let level_every = config.sample_rate as usize / 50;
    let (mut level_sum, mut level_n) = (0.0f32, 0usize);
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], _| {
                let mut queue = q.lock().unwrap();
                if s.load(Ordering::Relaxed) {
                    queue.clear();
                }
                // Paused: play silence and keep the queue and position.
                if output.paused.load(Ordering::Relaxed) && !s.load(Ordering::Relaxed) {
                    data.fill(0.0);
                    output.set_level(0.0);
                    return;
                }
                let gain = output.gain();
                if !queue.is_empty() {
                    if let Some(cb) = on_first_audio.take() {
                        cb();
                    }
                }
                for frame in data.chunks_mut(channels) {
                    let i = pos as usize;
                    let sample = match (queue.get(i), queue.get(i + 1)) {
                        (Some(a), Some(b)) => a + (b - a) * (pos - i as f64) as f32,
                        (Some(a), None) if f.load(Ordering::Relaxed) => *a,
                        // Waiting on the next sentence: play silence, keep position.
                        _ => {
                            frame.fill(0.0);
                            continue;
                        }
                    };
                    let sample = (sample * gain).clamp(-1.0, 1.0);
                    frame.fill(sample);
                    pos += step;
                    level_sum += sample * sample;
                    level_n += 1;
                    if level_n >= level_every {
                        output.set_level((level_sum / level_n as f32).sqrt());
                        (level_sum, level_n) = (0.0, 0);
                    }
                }
                let consumed = (pos as usize).min(queue.len());
                queue.drain(..consumed);
                pos -= consumed as f64;
                if queue.is_empty() && f.load(Ordering::Relaxed) {
                    d.store(true, Ordering::Relaxed);
                }
            },
            |err| log::error!("audio output: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    while !drained.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(20));
    }
    // Let the device play out its last buffer before closing.
    std::thread::sleep(Duration::from_millis(60));
    Ok(())
}
