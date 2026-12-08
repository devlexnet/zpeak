//! Installs a Downloaded model into a folder, as Setup does: Parakeet, or with `language` the
//! Language Model (into the app's own folder, as the Settings switch will in slice 6), or with
//! `language-id` auto-detect's Whisper base.
//! Run: cargo run --release --example download -- <models folder> [language | language-id]
//!      cargo run --release --example download -- "$HOME/Library/Application Support/net.devlex.zpeak/models" language

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use zpeak_lib::download::{install, LANGUAGE, LANGUAGE_ID, PARAKEET};

fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).expect("models folder"));
    let archive = match std::env::args().nth(2).as_deref() {
        Some("language") => &LANGUAGE,
        Some("language-id") => &LANGUAGE_ID,
        _ => &PARAKEET,
    };
    let started = Instant::now();
    let mut last = 0;
    let result = install(archive, &root, &AtomicBool::new(false), |read| {
        let pct = read * 100 / archive.size;
        if pct >= last + 10 {
            println!("{pct}% after {:.1}s", started.elapsed().as_secs_f32());
            last = pct;
        }
    });
    println!("{result:?} after {:.1}s", started.elapsed().as_secs_f32());
}
