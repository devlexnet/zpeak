//! Prints Quick Summarize's result for a file or stdin, to judge it without the app; with
//! `relevant`, the trimmed prose Better Summarize sends the Language Model instead.
//! Run: cargo run --example summarize -- article.txt [longer|relevant]
//!      pbpaste | cargo run --example summarize

use std::io::Read;

use zpeak_lib::summarize::{quick, relevant, Length};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = String::new();
    match args.first().filter(|a| *a != "longer" && *a != "relevant") {
        Some(path) => text = std::fs::read_to_string(path).expect("read the file"),
        None => {
            std::io::stdin().read_to_string(&mut text).expect("read stdin");
        }
    }
    if args.iter().any(|a| a == "relevant") {
        let (prose, total) = relevant(&text, 60);
        eprintln!("{total} sentences, {} chars", prose.chars().count());
        println!("{prose}");
        return;
    }
    let length = if args.iter().any(|a| a == "longer") {
        Length::Longer
    } else {
        Length::Short
    };
    let started = std::time::Instant::now();
    match quick(&text, length) {
        Ok(s) => {
            eprintln!("kept {} of {} sentences in {:?}", s.kept, s.of, started.elapsed());
            println!("{}", s.text);
        }
        Err(why) => eprintln!("read as written: {why:?}"),
    }
}
