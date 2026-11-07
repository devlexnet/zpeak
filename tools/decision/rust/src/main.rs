//! Slice 1 spike (ADR 0006): runs the Decision Model over a labelled set of Instructions and
//! reports accuracy at the confidence thresholds and per-decision timing.
//!
//! It first speaks one sentence through Zpeak's Kokoro Voice, so both ONNX Runtime users run in one
//! process, as they would in the app.
//!
//! ORT_LIB_LOCATION=<zpeak>/src-tauri/target/sherpa-onnx-prebuilt/sherpa-onnx-v2.0.1-osx-arm64-static-lib/lib \
//!   cargo run --release -- <onnx model dir> <schema.json> <set.jsonl>...
//! ORT_LIB_LOCATION links `ort` to the ONNX Runtime sherpa-onnx already ships, so there is one copy.
//! With FLAT=1 it asks one question over every operation instead of group, then operation.
use std::time::Instant;

use laya::{LayaEngine, Question, QuestionSet};
use serde_json::Value;

fn choice(instructions: &str, criteria: &Value) -> QuestionSet {
    let options = criteria
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()));
    QuestionSet::new()
        .with("q", Question::choice(instructions, options).unwrap())
        .unwrap()
}

/// The chosen label and its calibrated confidence.
fn ask(engine: &LayaEngine, text: &str, questions: &QuestionSet) -> (String, f64) {
    let result = engine.predict(text, questions).unwrap();
    let answer = result.get("q").unwrap();
    let laya::Answer::Choice(c) = answer else {
        unreachable!()
    };
    (c.choice.clone(), answer.answer_confidence())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src-tauri/models");
    let voice = zpeak_lib::voice::Voice::load(&models).expect("load Kokoro");
    let samples = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = samples.clone();
    voice.speak("Zpeak open Safari.", 3, 1.0, move |s| {
        count.fetch_add(s.len(), std::sync::atomic::Ordering::Relaxed);
        true
    });
    println!(
        "Kokoro made {} samples in the same process",
        samples.load(std::sync::atomic::Ordering::Relaxed)
    );

    let started = Instant::now();
    let options = laya::LayaOptions {
        model_directory: Some(args[0].clone().into()),
        intra_op_threads: std::env::var("THREADS").ok().map(|t| t.parse().unwrap()),
        ..Default::default()
    };
    let engine = LayaEngine::create(options).expect("load the model");
    println!("loaded in {} ms", started.elapsed().as_millis());

    let schema: Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    let groups = choice(
        "Which kind of instruction is this for the computer?",
        &schema["groups"],
    );
    let operations = &schema["operations"];
    let flat = std::env::var("FLAT").is_ok();
    let all = flat.then(|| {
        choice(
            "What does the user want the computer to do?",
            &schema["flat"],
        )
    });

    // The first call pays for ONNX Runtime's lazy setup; time it on its own.
    let warm = Instant::now();
    ask(&engine, "open Safari", &groups);
    println!("first decision {} ms", warm.elapsed().as_millis());

    for path in &args[2..] {
        let mut results = Vec::new();
        let mut times = Vec::new();
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let text = row["text"].as_str().unwrap();
            let start = Instant::now();
            if flat {
                let (op, conf) = ask(&engine, text, all.as_ref().unwrap());
                times.push(start.elapsed().as_secs_f64() * 1000.0);
                results.push((conf, op == row["operation"].as_str().unwrap()));
                continue;
            }
            let (group, mut conf) = ask(&engine, text, &groups);
            let mut right = group == row["group"].as_str().unwrap();
            if let Some(ops) = operations.get(&group).filter(|_| right) {
                let (op, c) = ask(
                    &engine,
                    text,
                    &choice("Which operation does the user want?", ops),
                );
                right = op == row["operation"].as_str().unwrap();
                conf = conf.min(c);
            }
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            results.push((conf, right));
        }
        times.sort_by(f64::total_cmp);
        let n = results.len() as f64;
        let mut line = format!(
            "{path}: right {:.1}%",
            100.0 * results.iter().filter(|r| r.1).count() as f64 / n
        );
        for threshold in [0.9, 0.6] {
            let sel: Vec<_> = results.iter().filter(|r| r.0 >= threshold).collect();
            line += &format!(
                " | conf>={threshold}: {:.0}% of all, {:.1}% right",
                100.0 * sel.len() as f64 / n,
                100.0 * sel.iter().filter(|r| r.1).count() as f64 / sel.len().max(1) as f64
            );
        }
        let p = |q: f64| times[((times.len() as f64 * q) as usize).min(times.len() - 1)];
        println!("{line} | p50 {:.0} ms p95 {:.0} ms", p(0.5), p(0.95));
    }
}
