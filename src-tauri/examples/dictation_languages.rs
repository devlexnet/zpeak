//! Runs Dictation's language paths headless on WAV clips (SPEC → Languages): Zpeak's own
//! `Recognizer::whisper` and Cleanup for a fixed language or Whisper's auto-detect, or, with
//! "detect", auto-detect as Dictation does it for a mix of Parakeet's and Whisper's languages:
//! language ID on the first 3 s, then Parakeet or Whisper. Also checks that silence and room
//! noise come out empty.
//!
//! `cargo run --release --example dictation_languages -- <models dir> <language> <wav>...`
//! The models dir holds `sherpa-onnx-whisper-turbo` (and for "detect" `sherpa-onnx-whisper-base`
//! and Parakeet); `<language>` is a Whisper code, "auto", or "detect" (as English and Norwegian).

use std::path::Path;
use std::time::Instant;

use sherpa_onnx::Wave;
use zpeak_lib::cleanup;
use zpeak_lib::languages::{self, Engine};
use zpeak_lib::recognizer::{self, Detector, Recognizer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (models, language) = (Path::new(&args[1]), args[2].as_str());
    let detect = language == "detect";
    let whisper = if language == languages::AUTO || detect {
        ""
    } else {
        language
    };
    let started = Instant::now();
    let model = Recognizer::whisper(models, whisper).expect("load Whisper");
    let detection = detect.then(|| {
        (
            Detector::load(models).expect("load language ID"),
            Recognizer::load(models).expect("load Parakeet"),
        )
    });
    println!("loaded ({language}) in {} ms", started.elapsed().as_millis());
    let listed = ["en".to_string(), "no".to_string()];
    for path in &args[3..] {
        let wave = Wave::read(path).expect("read wav");
        let (samples, rate) = (wave.samples(), wave.sample_rate() as u32);
        let started = Instant::now();
        let mut label = String::new();
        let (chosen, known) = match &detection {
            Some((detector, parakeet)) => {
                // Where the app decides: polled every 150 ms until enough is speech, or the end.
                let step = rate as usize * 15 / 100;
                let mut n = step.min(samples.len());
                while n < samples.len() && !recognizer::ready_to_detect(&samples[..n], rate as usize) {
                    n = (n + step).min(samples.len());
                }
                let first = &samples[..n];
                let heard = detector.language(first, rate);
                let engine = languages::detected(heard.as_deref(), &listed);
                label = format!(
                    "ID at {:.2} s {} → {engine:?}, ",
                    n as f32 / rate as f32,
                    heard.unwrap_or_default()
                );
                match engine {
                    Engine::Parakeet => (parakeet, Some("en")),
                    _ => (&model, None),
                }
            }
            None => (&model, (!whisper.is_empty()).then_some(whisper)),
        };
        let heard = chosen.transcribe(samples, rate);
        let ms = started.elapsed().as_millis();
        let (cleaned, changes) = cleanup::clean_in(&heard, &[], cleanup::is_english(known, &heard));
        let name = Path::new(path).file_name().unwrap().to_string_lossy();
        println!(
            "{name}: {label}{ms} ms | {cleaned:?}{}",
            if changes.is_empty() { "" } else { " (cleaned)" }
        );
    }
}
