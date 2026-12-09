//! Measures spoken language ID (Whisper's, through sherpa-onnx) for Dictation's auto-detect:
//! which language each clip is, on the whole clip and on its first seconds, and how long it takes.
//!
//! `cargo run --release --example language_id -- <whisper model dir> <wav>...`
//! The model dir holds a sherpa-onnx Whisper export (`*-encoder*.onnx`, `*-decoder*.onnx`).

use std::path::{Path, PathBuf};
use std::time::Instant;

use sherpa_onnx::{
    SpokenLanguageIdentification, SpokenLanguageIdentificationConfig, SpokenLanguageIdentificationWhisperConfig, Wave,
};

fn find(dir: &Path, part: &str) -> String {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().unwrap().to_string_lossy().contains(part))
        .collect();
    files.sort_by_key(|p| !p.to_string_lossy().contains("int8"));
    files
        .first()
        .unwrap_or_else(|| panic!("no {part} in {}", dir.display()))
        .to_string_lossy()
        .into_owned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = Path::new(&args[1]);
    let started = Instant::now();
    let slid = SpokenLanguageIdentification::create(&SpokenLanguageIdentificationConfig {
        whisper: SpokenLanguageIdentificationWhisperConfig {
            encoder: Some(find(model, "encoder")),
            decoder: Some(find(model, "decoder")),
            tail_paddings: -1,
        },
        num_threads: 4,
        ..Default::default()
    })
    .expect("load language ID");
    println!("loaded {} in {} ms", model.display(), started.elapsed().as_millis());
    for wav in &args[2..] {
        let wave = Wave::read(wav).expect("wav");
        let rate = wave.sample_rate();
        let samples = wave.samples();
        let mut line = format!("{:<28}", Path::new(wav).file_name().unwrap().to_string_lossy());
        for seconds in [1.5f32, 3.0, 0.0] {
            let n = if seconds == 0.0 {
                samples.len()
            } else {
                ((seconds * rate as f32) as usize).min(samples.len())
            };
            let t = Instant::now();
            let stream = slid.create_stream();
            stream.accept_waveform(rate, &samples[..n]);
            let lang = slid.compute(&stream).map(|r| r.lang).unwrap_or_default();
            let label = if seconds == 0.0 {
                "all".to_string()
            } else {
                format!("{seconds}s")
            };
            line += &format!(" {label}={lang:<3} {:>4} ms |", t.elapsed().as_millis());
        }
        println!("{line}");
    }
}
