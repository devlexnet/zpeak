//! Measures Whisper on Norwegian before Zpeak commits to a model: word accuracy and decode time
//! for each test clip, one long clip for the Dictation budget, and language identification.
//!
//! `cargo run --release --example whisper_nb -- <model dir> <audio dir>`
//! The model dir holds a sherpa-onnx Whisper export (`*-encoder*.onnx`, `*-decoder*.onnx`,
//! `*-tokens.txt`); the audio dir holds `sN.wav` with the said text in `sN.txt`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use sherpa_onnx::{
    OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineWhisperModelConfig,
    SpokenLanguageIdentification, SpokenLanguageIdentificationConfig, SpokenLanguageIdentificationWhisperConfig, Wave,
};

fn find(dir: &Path, part: &str) -> String {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().unwrap().to_string_lossy().contains(part))
        .collect();
    // int8 first: what Zpeak would ship.
    files.sort_by_key(|p| !p.to_string_lossy().contains("int8"));
    files
        .first()
        .unwrap_or_else(|| panic!("no {part} in {}", dir.display()))
        .to_string_lossy()
        .into_owned()
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

fn distance(a: &[String], b: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if x == y {
                prev
            } else {
                1 + prev.min(row[j]).min(row[j + 1])
            };
            prev = cur;
        }
    }
    row[b.len()]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (model, audio) = (Path::new(&args[1]), Path::new(&args[2]));
    let (encoder, decoder, tokens) = (find(model, "encoder"), find(model, "decoder"), find(model, "tokens"));
    let threads = 8;
    let started = Instant::now();
    let recognizer = OfflineRecognizer::create(&OfflineRecognizerConfig {
        model_config: OfflineModelConfig {
            whisper: OfflineWhisperModelConfig {
                encoder: Some(encoder.clone()),
                decoder: Some(decoder.clone()),
                language: Some("no".into()),
                task: Some("transcribe".into()),
                tail_paddings: -1,
                ..Default::default()
            },
            tokens: Some(tokens),
            num_threads: threads,
            ..Default::default()
        },
        decoding_method: Some("greedy_search".into()),
        ..Default::default()
    })
    .expect("load Whisper");
    println!("loaded {} in {} ms", model.display(), started.elapsed().as_millis());

    let slid = SpokenLanguageIdentification::create(&SpokenLanguageIdentificationConfig {
        whisper: SpokenLanguageIdentificationWhisperConfig {
            encoder: Some(encoder),
            decoder: Some(decoder),
            tail_paddings: -1,
        },
        num_threads: threads,
        ..Default::default()
    })
    .expect("load language ID");

    let (mut errors, mut total) = (0, 0);
    let mut long: Vec<f32> = Vec::new();
    let mut i = 1;
    while audio.join(format!("s{i}.wav")).exists() {
        let wave = Wave::read(&audio.join(format!("s{i}.wav")).to_string_lossy()).expect("wav");
        let said = std::fs::read_to_string(audio.join(format!("s{i}.txt"))).unwrap();
        let t = Instant::now();
        let stream = recognizer.create_stream();
        stream.accept_waveform(wave.sample_rate(), wave.samples());
        recognizer.decode(&stream);
        let heard = stream.get_result().map(|r| r.text).unwrap_or_default();
        let ms = t.elapsed().as_millis();
        let t = Instant::now();
        let lid_stream = slid.create_stream();
        lid_stream.accept_waveform(wave.sample_rate(), wave.samples());
        let lang = slid.compute(&lid_stream).map(|r| r.lang).unwrap_or_default();
        let lid_ms = t.elapsed().as_millis();
        let (a, b) = (words(&said), words(&heard));
        errors += distance(&a, &b);
        total += a.len();
        println!("s{i}: {ms} ms, language {lang} in {lid_ms} ms | {}", heard.trim());
        long.extend_from_slice(wave.samples());
        long.extend(std::iter::repeat_n(0.0, 4000));
        i += 1;
    }
    println!(
        "word accuracy {:.0} % ({errors} errors in {total} words)",
        100.0 * (1.0 - errors as f32 / total as f32)
    );
    // About the SPEC's 15 s budget case: the clips back to back.
    let long: Vec<f32> = long.iter().copied().take(16000 * 15).collect();
    let t = Instant::now();
    let stream = recognizer.create_stream();
    stream.accept_waveform(16000, &long);
    recognizer.decode(&stream);
    let _ = stream.get_result();
    println!("15 s of speech decoded in {} ms", t.elapsed().as_millis());
}
