//! Does Parakeet write the Wake Word? Kokoro speaks Instructions in several Voices, Parakeet
//! transcribes them, and the Wake Word check runs on the raw text.
//! Run: cargo run --release --example wake

use std::path::Path;
use std::sync::{Arc, Mutex};

use zpeak_lib::instruction::strip_wake;
use zpeak_lib::{recognizer::Recognizer, voice::Voice};

const SAID: &[&str] = &[
    "Zpeak, open Safari.",
    "Z peak, open Safari.",
    "Zee peak, open Safari.",
    "Zpeak open my notes.",
    "Speak to Anna about Friday.",
];

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let voice = Voice::load(&models).expect("load Kokoro");
    let recognizer = Recognizer::load(&models).expect("load Parakeet");
    // af_heart, am_michael, bf_emma, bm_george
    for speaker in [3, 16, 21, 26] {
        for said in SAID {
            let samples = Arc::new(Mutex::new(Vec::new()));
            let sink = samples.clone();
            voice.speak(said, speaker, 1.0, move |s| {
                sink.lock().unwrap().extend_from_slice(s);
                true
            });
            let heard = recognizer.transcribe(&samples.lock().unwrap(), voice.sample_rate());
            println!(
                "{speaker:>2} {said:<30} → {heard:<32} → {:?}",
                strip_wake(&heard, "Zpeak")
            );
        }
    }
}
