//! Measures Dictation's punctuation and capitals: what Parakeet writes for questions, names,
//! web addresses and email addresses spoken by Kokoro, and what sherpa-onnx's English
//! punctuation model (CNN-BiLSTM, punctuation and casing) makes of the same words.
//! Each question is spoken twice: as a question, and flat (said with a full stop), as people
//! often say them while dictating.
//!
//! `cargo run --release --example punctuation -- <punctuation model dir>`

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use sherpa_onnx::{OnlinePunctuation, OnlinePunctuationConfig, OnlinePunctuationModelConfig};
use zpeak_lib::{cleanup, recognizer::Recognizer, voice::Voice};

const SAID: &[&str] = &[
    "What is left to build?",
    "Can you send me the report before Friday?",
    "Do we need a decision model for this?",
    "Is the build green on main?",
    "Where should I put the new settings page?",
    "I talked to Anna and Erik about the release in Oslo.",
    "Please open the pull request from Maria and merge it after the review.",
    "Go to example dot com slash docs.",
    "Send it to anna at example dot com.",
    "That is amazing, we finally shipped it!",
    "First we test it, then we merge it, and then we release it.",
];

fn main() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let punct_dir = Path::new(&std::env::args().nth(1).expect("punctuation model dir")).to_path_buf();
    let voice = Voice::load(&models).expect("load Kokoro");
    let recognizer = Recognizer::load(&models).expect("load Parakeet");
    let file = |name: &str| Some(punct_dir.join(name).to_string_lossy().into_owned());
    let started = Instant::now();
    let punct = OnlinePunctuation::create(&OnlinePunctuationConfig {
        model: OnlinePunctuationModelConfig {
            cnn_bilstm: file("model.int8.onnx"),
            bpe_vocab: file("bpe.vocab"),
            num_threads: 2,
            ..Default::default()
        },
    })
    .expect("load punctuation model");
    println!("punctuation model loaded in {} ms\n", started.elapsed().as_millis());
    let rate = voice.sample_rate();
    // How long decoding one longer piece takes, for decoding what isn't typed again at the end.
    let mut all = Vec::new();
    for said in SAID {
        let sink = Arc::new(Mutex::new(Vec::new()));
        let s2 = sink.clone();
        voice.speak(said, 3, 1.0, move |s| {
            s2.lock().unwrap().extend_from_slice(s);
            true
        });
        all.extend_from_slice(&sink.lock().unwrap());
    }
    recognizer.transcribe(&all[..rate as usize], rate); // warm up
    for seconds in [5usize, 10, 20] {
        let n = (seconds * rate as usize).min(all.len());
        let t = Instant::now();
        recognizer.transcribe(&all[..n], rate);
        println!("decoded {seconds} s in {} ms", t.elapsed().as_millis());
    }
    for said in SAID {
        let flat = said.replace('?', ".");
        let mut versions = vec![("asked", said.to_string())];
        if flat != *said {
            versions.push(("flat", flat));
        }
        println!("said:     {said}");
        for (how, text) in versions {
            let samples = Arc::new(Mutex::new(Vec::new()));
            let sink = samples.clone();
            voice.speak(&text, 3, 1.0, move |s| {
                sink.lock().unwrap().extend_from_slice(s);
                true
            });
            let audio = samples.lock().unwrap().clone();
            let heard = recognizer.transcribe(&audio, rate);
            let bare: String = heard
                .chars()
                .filter(|c| !matches!(c, '.' | ',' | '?' | '!'))
                .collect::<String>()
                .to_lowercase();
            let t = Instant::now();
            let fixed = punct.add_punctuation(&bare).unwrap_or_default();
            let ms = t.elapsed().as_millis();
            println!("  {how:<6} Parakeet: {heard}");
            println!("         Cleanup:  {}", cleanup::clean_in(&heard, &[], true).0);
            println!("         model:    {fixed}  ({ms} ms)");
        }
        println!();
    }
}
