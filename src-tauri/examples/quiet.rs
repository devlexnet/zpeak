//! Measures how Parakeet hears quiet speech: Kokoro sentences turned down to a whisper, with a
//! little room noise, decoded as they are and turned up first (peak to 0.5, at most 30 times).
//!
//! `cargo run --release --example quiet`

use std::path::Path;
use std::sync::{Arc, Mutex};

use zpeak_lib::{
    recognizer::{loud_frames, Recognizer},
    voice::Voice,
};

const SAID: &[&str] = &[
    "Can you send me the report before Friday?",
    "I talked to Anna and Erik about the release in Oslo.",
    "Please open the pull request and merge it after the review.",
    "First we test it, then we merge it, and then we release it.",
];

fn words(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Words of `said` missing from `heard`, as a share.
fn missed(said: &str, heard: &str) -> f32 {
    let (a, b) = (words(said), words(heard));
    a.iter().filter(|w| !b.contains(w)).count() as f32 / a.len() as f32
}

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let voice = Voice::load(&models).expect("load Kokoro");
    let recognizer = Recognizer::load(&models).expect("load Parakeet");
    let rate = voice.sample_rate();
    let mut seed = 1u32;
    let mut noise = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    for level in [1.0f32, 0.1, 0.03, 0.01, 0.005] {
        let (mut raw_miss, mut up_miss, mut loud) = (0.0, 0.0, 0);
        for said in SAID {
            let sink = Arc::new(Mutex::new(Vec::new()));
            let s2 = sink.clone();
            voice.speak(said, 3, 1.0, move |s| {
                s2.lock().unwrap().extend_from_slice(s);
                true
            });
            let audio: Vec<f32> = sink
                .lock()
                .unwrap()
                .iter()
                .map(|s| s * level + noise() * 0.0006)
                .collect();
            loud += loud_frames(&audio, rate as usize);
            let peak = audio.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let gain = (0.5 / peak.max(1e-6)).clamp(1.0, 30.0);
            let up: Vec<f32> = audio.iter().map(|s| s * gain).collect();
            let (h1, h2) = (recognizer.transcribe(&audio, rate), recognizer.transcribe(&up, rate));
            raw_miss += missed(said, &h1);
            up_miss += missed(said, &h2);
            if level <= 0.01 {
                println!("  {level}: as is: {h1:?}\n         louder: {h2:?}");
            }
        }
        let n = SAID.len() as f32;
        println!(
            "level {level:<6} loud frames {:>4}/sentence  words missed: as is {:>4.0} %, turned up {:>4.0} %",
            loud / SAID.len(),
            raw_miss / n * 100.0,
            up_miss / n * 100.0
        );
    }
}
