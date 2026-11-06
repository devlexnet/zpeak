//! Installs the Parakeet model into a folder, as Setup does.
//! Run: cargo run --release --example download -- <models folder>

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use zpeak_lib::download::{install, PARAKEET};

fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).expect("models folder"));
    let started = Instant::now();
    let mut last = 0;
    let result = install(&PARAKEET, &root, &AtomicBool::new(false), |read| {
        let pct = read * 100 / PARAKEET.size;
        if pct >= last + 10 {
            println!("{pct}% after {:.1}s", started.elapsed().as_secs_f32());
            last = pct;
        }
    });
    println!("{result:?} after {:.1}s", started.elapsed().as_secs_f32());
}
