//! Runs Dictation's Whisper path headless: Zpeak's own `Recognizer::whisper` and Cleanup, on WAV
//! clips, for a fixed language and for auto-detect (SPEC → Languages). Also checks that silence
//! and room noise come out empty.
//!
//! `cargo run --release --example dictation_languages -- <models dir> <language> <wav>...`
//! The models dir holds `sherpa-onnx-whisper-turbo`; `<language>` is a Whisper code or "auto".

use std::path::Path;
use std::time::Instant;

use sherpa_onnx::Wave;
use zpeak_lib::{cleanup, languages, recognizer::Recognizer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (models, language) = (Path::new(&args[1]), args[2].as_str());
    let whisper = if language == languages::AUTO { "" } else { language };
    let started = Instant::now();
    let model = Recognizer::whisper(models, whisper).expect("load Whisper");
    println!("loaded Whisper ({language}) in {} ms", started.elapsed().as_millis());
    for path in &args[3..] {
        let wave = Wave::read(path).expect("read wav");
        let started = Instant::now();
        let heard = model.transcribe(wave.samples(), wave.sample_rate() as u32);
        let ms = started.elapsed().as_millis();
        let known = (!whisper.is_empty()).then_some(whisper);
        let (cleaned, changes) = cleanup::clean_in(&heard, &[], cleanup::is_english(known, &heard));
        let name = Path::new(path).file_name().unwrap().to_string_lossy();
        println!(
            "{name}: {ms} ms | {cleaned:?}{}",
            if changes.is_empty() { "" } else { " (cleaned)" }
        );
    }
}
