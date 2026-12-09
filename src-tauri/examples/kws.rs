//! Does the keyword spotter hear the Voice Phrases, and only them? Kokoro speaks each phrase and
//! some ordinary sentences in several Voices; the spotter listens as it would to a microphone.
//! Run: cargo run --release --example kws -- <keyword model dir> [stop phrase]

use std::path::Path;
use std::sync::{Arc, Mutex};

use zpeak_lib::voice::Voice;

const SAID: &[&str] = &[
    "Zpeak start.",
    "Zpeak stop.",
    "Zpeak end.",
    "Zpeak done.",
    "We need more time to speak and think.",
    "That was the end of the story, and we were done.",
    "Zpeak read.",
    "Okay, Zpeak start.",
    "Speak start.",
    "Speak to Anna about Friday.",
    "Let's start the meeting now.",
    "Please stop reading that.",
    "I read the peak report yesterday.",
    "The speaker started to read the notes.",
    "Over and out.",
    "When we speak about the start of the project, the peak load matters most. I stopped by the office, read the report, and then we spoke to the team about stopping the old service before the start of next week. Speaking of reading, start with the summary.",
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let voice = Voice::load(&models).expect("load Kokoro");
    let mut phrases = zpeak_lib::settings::Phrases::default();
    if let Some(stop) = args.get(2) {
        phrases.stop = stop.clone();
    }
    let spotter = zpeak_lib::listen::spotter(dir, &phrases).expect("create the keyword spotter");
    // af_heart, am_michael, bf_emma, bm_george, af_bella
    for speaker in [3, 16, 21, 26, 2] {
        for said in SAID {
            let samples = Arc::new(Mutex::new(Vec::new()));
            let sink = samples.clone();
            voice.speak(said, speaker, 1.0, move |s| {
                sink.lock().unwrap().extend_from_slice(s);
                true
            });
            let rate = voice.sample_rate();
            let mut audio = vec![0.0; rate as usize / 2];
            audio.extend_from_slice(&samples.lock().unwrap());
            audio.extend(std::iter::repeat_n(0.0, rate as usize));
            let stream = spotter.create_stream();
            let mut heard = Vec::new();
            for chunk in audio.chunks(rate as usize / 10) {
                stream.accept_waveform(rate as i32, chunk);
                while spotter.is_ready(&stream) {
                    spotter.decode(&stream);
                    if let Some(r) = spotter.get_result(&stream).filter(|r| !r.keyword.is_empty()) {
                        heard.push(r.keyword);
                        spotter.reset(&stream);
                    }
                }
            }
            println!("{speaker:>2} {said:<40} → {heard:?}");
        }
    }
}
