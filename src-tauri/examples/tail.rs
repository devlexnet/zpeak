//! Does Parakeet drop the last word when the audio ends right after it? Kokoro speaks sentences,
//! cut right at the end of the speech, and Parakeet transcribes them with and without silence after.
//! Run: cargo run --release --example tail

use std::path::Path;
use std::sync::{Arc, Mutex};

use zpeak_lib::{recognizer::Recognizer, voice::Voice};

const SAID: &[&str] = &[
    "Please send the report to Anna before Friday afternoon.",
    "We should move the meeting to the conference room upstairs.",
    "I think the build is broken on the main branch again.",
    "Let's ship the release tomorrow morning.",
];

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let voice = Voice::load(&models).expect("load Kokoro");
    let recognizer = Recognizer::load(&models).expect("load Parakeet");
    let rate = voice.sample_rate();
    for speaker in [3, 16, 21] {
        for said in SAID {
            let samples = Arc::new(Mutex::new(Vec::new()));
            let sink = samples.clone();
            voice.speak(said, speaker, 1.0, move |s| {
                sink.lock().unwrap().extend_from_slice(s);
                true
            });
            let mut audio = samples.lock().unwrap().clone();
            // Cut where the speech ends, as a quick Hotkey press does.
            let end = audio.iter().rposition(|s| s.abs() > 0.01).unwrap_or(audio.len());
            audio.truncate(end);
            let bare = recognizer.transcribe(&audio, rate);
            let mut padded = audio.clone();
            padded.extend(std::iter::repeat_n(0.0, rate as usize / 2));
            let with = recognizer.transcribe(&padded, rate);
            println!("{speaker:>2} cut:    {bare}\n   padded: {with}");
        }
    }
}
