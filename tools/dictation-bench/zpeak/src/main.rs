//! Transcribes WAV files with Zpeak's speech recognition and prints one JSON line per file and
//! system: {"id", "system", "hypothesis", "decode_ms", "audio_s"}.
//!
//!   zpeak-bench <models dir> <parakeet|whisper:LANG> <wav>...
//!
//! For each file it gives what the recognizer heard, and what Dictation would type after Cleanup
//! (fillers, stutters, corrections said aloud, questions, addresses), in the Formal style with an
//! empty Vocabulary, as a new user has it. The whole file is decoded at once: the app decodes
//! while the user talks, so its wait after they finish is shorter than `decode_ms` (live mode
//! measures that).

use std::path::Path;
use std::time::Instant;

use sherpa_onnx::Wave;
use zpeak_lib::cleanup;
use zpeak_lib::recognizer::Recognizer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: zpeak-bench <models dir> <parakeet|whisper:LANG> <wav>...");
        std::process::exit(1);
    }
    let (models, engine) = (Path::new(&args[1]), args[2].as_str());
    let (recognizer, name, english) = match engine.split_once(':') {
        None if engine == "parakeet" => (Recognizer::load(models), "Parakeet", true),
        Some(("whisper", language)) => (
            Recognizer::whisper(models, language),
            "Whisper turbo",
            language == "en",
        ),
        _ => {
            eprintln!("Unknown engine {engine}");
            std::process::exit(1);
        }
    };
    let recognizer = recognizer.unwrap_or_else(|err| {
        eprintln!("Couldn't load {name}: {err}");
        std::process::exit(1);
    });
    // One unscored decode first, so the first clip doesn't pay for warming up.
    recognizer.transcribe(&vec![0.0; 16_000], 16_000);
    for path in &args[3..] {
        let wave = Wave::read(path).unwrap_or_else(|| panic!("can't read {path}"));
        let (samples, rate) = (wave.samples(), wave.sample_rate() as u32);
        let audio_s = samples.len() as f64 / rate as f64;
        let id = Path::new(path).file_stem().unwrap().to_string_lossy();
        let started = Instant::now();
        let heard = recognizer.transcribe(samples, rate);
        let decode_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let typed = cleanup::clean_ctx(
            &heard,
            &cleanup::Ctx {
                english,
                ..cleanup::Ctx::default()
            },
        )
        .text;
        let cleanup_ms = started.elapsed().as_secs_f64() * 1000.0;
        for (system, text, ms) in [
            (format!("Zpeak {name}, as heard"), heard.as_str(), decode_ms),
            (
                format!("Zpeak {name} + Cleanup"),
                typed.as_str(),
                decode_ms + cleanup_ms,
            ),
        ] {
            let line = serde_json::json!({
                "id": id, "system": system, "hypothesis": text, "decode_ms": ms, "audio_s": audio_s,
            });
            println!("{line}");
        }
    }
}
