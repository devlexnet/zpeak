//! Headless check of Instructions against this Mac's apps, Shortcuts and files: what Zpeak
//! would ask, without running anything.
//! Run: cargo run --release --example plan -- "open Safari" "run Focus Time" ...
//!      cargo run --release --example plan < instructions.txt

use std::io::BufRead;
use std::path::Path;
use std::time::Instant;

use zpeak_lib::command::Catalog;
use zpeak_lib::decision::{DecisionModel, DECISION_DIR};
use zpeak_lib::instruction::{plan, Plan};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models").join(DECISION_DIR);
    let model = DecisionModel::load(&dir).expect("load the Decision Model");
    let catalog = Catalog::default();
    catalog.refresh_shortcuts();
    let (apps, shortcuts) = (catalog.apps(), catalog.shortcuts());
    println!("{} apps, {} Shortcuts", apps.len(), shortcuts.len());

    let args: Vec<String> = std::env::args().skip(1).collect();
    let lines: Vec<String> = if args.is_empty() {
        std::io::stdin().lock().lines().map_while(Result::ok).collect()
    } else {
        args
    };
    for line in lines.iter().filter(|l| !l.trim().is_empty()) {
        if std::env::var("VERBOSE").is_ok() {
            let names: Vec<String> = apps.iter().map(|a| a.name.clone()).collect();
            let t = Instant::now();
            let d = model
                .decide(&zpeak_lib::decision::hint(line.trim(), &names, &shortcuts))
                .unwrap();
            let top: Vec<String> = d
                .guesses
                .iter()
                .take(3)
                .map(|g| format!("{} {:.2}", g.operation, g.probability))
                .collect();
            println!(
                "  decide {} ms, confidence {:.2}: {}",
                t.elapsed().as_millis(),
                d.confidence,
                top.join(", ")
            );
        }
        let started = Instant::now();
        let planned = plan(&model, &apps, &shortcuts, line.trim());
        let ms = started.elapsed().as_millis();
        match planned {
            Ok(Plan::Ask(actions)) => {
                let asks: Vec<String> = actions.iter().map(|a| a.describe()).collect();
                println!("{line}  →  {}  ({ms} ms)", asks.join(" | "));
            }
            Ok(Plan::Say(text)) => println!("{line}  →  says: {text}  ({ms} ms)"),
            Err(err) => println!("{line}  →  error: {err}"),
        }
    }
}
