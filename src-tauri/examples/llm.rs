//! Better Summarize headless, with the Decision Model loaded in the same process: checks that
//! llama.cpp and ONNX Runtime live side by side (ADR 0007) and times the first sentence.
//! Run: cargo run --release --example llm -- ~/zpeak-spike-models/Qwen3-4B-Instruct-2507-Q4_K_M.gguf text.md ...

use std::path::Path;
use std::time::Instant;

use zpeak_lib::decision::{DecisionModel, DECISION_DIR};
use zpeak_lib::language_model::{LanguageModel, SUMMARIZE};
use zpeak_lib::summarize::relevant;

fn peak_mb() -> f64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage.ru_maxrss as f64 / 1_048_576.0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (model_file, texts) = args.split_first().expect("usage: llm <model.gguf> <text>...");

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models").join(DECISION_DIR);
    let decision = DecisionModel::load(&dir).expect("load the Decision Model");
    let d = decision.decide("open Safari").expect("decide");
    println!("Decision Model: {} {:.2}", d.guesses[0].operation, d.confidence);

    let started = Instant::now();
    let model = LanguageModel::load(Path::new(model_file)).expect("load the Language Model");
    println!("Language Model loaded in {:.2} s", started.elapsed().as_secs_f64());
    model
        .generate("Answer in one word.", "Hi", 2, |_| true)
        .expect("warm up");

    for path in texts {
        let raw = std::fs::read_to_string(path).expect("read the text");
        let (prose, total) = relevant(&raw, 60);
        let asked = Instant::now();
        let mut first = None;
        let mut so_far = String::new();
        let answer = model
            .generate(SUMMARIZE, &prose, 220, |piece| {
                so_far.push_str(piece);
                if first.is_none()
                    && so_far.trim_end().ends_with(['.', '!', '?'])
                    && so_far.split_whitespace().count() > 3
                {
                    first = Some(asked.elapsed());
                }
                true
            })
            .expect("summarize");
        println!(
            "\n== {path}\n{total} sentences; first sentence {:.0} ms, done {:.2} s, peak {:.0} MB\n{}",
            first.unwrap_or_default().as_secs_f64() * 1000.0,
            asked.elapsed().as_secs_f64(),
            peak_mb(),
            answer.trim()
        );
    }
    let d = decision.decide("turn the volume up").expect("decide again");
    println!("\nDecision Model after: {} {:.2}", d.guesses[0].operation, d.confidence);
}
