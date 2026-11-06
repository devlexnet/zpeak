//! Headless timing of the on-device models against the ADR 0003 budget.
//! Run: cargo run --release --example bench -- <wav>...

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use zpeak_lib::{recognizer::Recognizer, voice::Voice};

const TEXT: &str = "Zpeak reads the text you mark, out loud. It should sound natural, not robotic. \
                    This third sentence checks that streaming keeps up.";

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");

    let t = Instant::now();
    let voice = Voice::load(&models).expect("load Kokoro");
    println!("kokoro load: {:?}", t.elapsed());

    for run in ["cold", "warm"] {
        let t = Instant::now();
        let first = Arc::new(Mutex::new(None));
        let all = Arc::new(Mutex::new(Vec::new()));
        let (f, a) = (first.clone(), all.clone());
        voice.speak(TEXT, 3, 1.0, move |samples| {
            f.lock().unwrap().get_or_insert(t.elapsed());
            a.lock().unwrap().extend_from_slice(samples);
            true
        });
        let audio = all.lock().unwrap().len() as f32 / voice.sample_rate() as f32;
        println!(
            "kokoro {run}: first sentence {:?}, total {:?} for {audio:.1}s audio",
            first.lock().unwrap().unwrap(),
            t.elapsed()
        );
        if run == "warm" {
            write_wav("/tmp/zpeak-bench.wav", &all.lock().unwrap(), voice.sample_rate());
        }
    }

    let t = Instant::now();
    let recognizer = Recognizer::load(&models).expect("load Parakeet");
    println!("parakeet load: {:?}", t.elapsed());
    for path in std::env::args().skip(1) {
        let wave = sherpa_onnx::Wave::read(&path).expect("read wav");
        let samples = wave.samples();
        let secs = samples.len() as f32 / wave.sample_rate() as f32;
        let t = Instant::now();
        let text = recognizer.transcribe(samples, wave.sample_rate() as u32);
        println!("parakeet {secs:.1}s audio in {:?}: {text:?}", t.elapsed());
    }
}

fn write_wav(path: &str, samples: &[f32], rate: u32) {
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    let data = (samples.len() * 2) as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, out).unwrap();
}
