//! Better Summarize headless through the app's own code path (`LanguageModel::summarize`), with
//! the Decision Model loaded in the same process: checks that llama.cpp and ONNX Runtime live
//! side by side (ADR 0007), times each sentence as Read Aloud would get it, and checks that the
//! stop flag ends a summary while the prompt is still being read.
//! Run: cargo run --release --example llm -- [model.gguf] text.md ... [longer|explain]
//! The model defaults to the installed one in the app's folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use zpeak_lib::decision::{DecisionModel, DECISION_DIR};
use zpeak_lib::language_model::{Failure, LanguageModel, Task, LANGUAGE_DIR, MODEL_FILE};
use zpeak_lib::summarize::Length;

fn peak_mb() -> f64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage.ru_maxrss as f64 / 1_048_576.0
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let length = if args.iter().any(|a| a == "longer") {
        Length::Longer
    } else {
        Length::Short
    };
    let task = if args.iter().any(|a| a == "explain") {
        Task::Explain
    } else {
        Task::Summarize(length)
    };
    args.retain(|a| a != "longer" && a != "explain");
    let model_file = match args.first().filter(|a| a.ends_with(".gguf")) {
        Some(_) => PathBuf::from(args.remove(0)),
        None => PathBuf::from(std::env::var("HOME").unwrap())
            .join("Library/Application Support/net.devlex.zpeak/models")
            .join(LANGUAGE_DIR)
            .join(MODEL_FILE),
    };

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models").join(DECISION_DIR);
    let decision = DecisionModel::load(&dir).expect("load the Decision Model");
    let d = decision.decide("open Safari").expect("decide");
    println!("Decision Model: {} {:.2}", d.guesses[0].operation, d.confidence);

    let started = Instant::now();
    let model = Arc::new(LanguageModel::load(&model_file).expect("load the Language Model"));
    println!("Language Model loaded in {:.2} s", started.elapsed().as_secs_f64());
    let go = AtomicBool::new(false);
    model
        .generate("Answer in one word.", "Hi", 2, &go, |_| true)
        .expect("warm up");

    for path in &args {
        let raw = std::fs::read_to_string(path).expect("read the text");
        let asked = Instant::now();
        let mut times = Vec::new();
        let mut sentences = Vec::new();
        let n = model
            .answer(task, &raw, &go, |s| {
                times.push(format!("{:.0}", asked.elapsed().as_secs_f64() * 1000.0));
                sentences.push(s);
            })
            .expect("summarize");
        println!(
            "\n== {path}\n{n} sentences at {} ms, peak {:.0} MB",
            times.join(", "),
            peak_mb()
        );
        for s in sentences {
            println!("  {s}");
        }
    }

    // Pressing the Hotkey again while a long prompt is read stops it within a batch.
    if let Some(long) = args
        .iter()
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
    {
        let raw = std::fs::read_to_string(long).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            s.store(true, Ordering::Relaxed);
        });
        let asked = Instant::now();
        let result = model.answer(task, &raw, &stop, |_| {});
        println!(
            "\nstop after 150 ms: {:?} after {} ms",
            result.err().unwrap_or(Failure::Other("not stopped".into())),
            asked.elapsed().as_millis()
        );
    }

    let d = decision.decide("turn the volume up").expect("decide again");
    println!("\nDecision Model after: {} {:.2}", d.guesses[0].operation, d.confidence);
}
