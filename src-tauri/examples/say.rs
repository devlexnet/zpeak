//! Speaks a sentence through the real output device and times first audio.
//! Run: cargo run --release --example say -- "text"

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use zpeak_lib::{
    player::{Output, Player},
    voice::Voice,
};

fn main() {
    let text = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Zpeak reads the text you mark, built in 2026 on GitHub.".into());
    let voice = Voice::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models")).unwrap();
    for run in ["first", "second"] {
        println!("{run} press:");
        let started = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let player = Arc::new(Player::start(voice.sample_rate(), stop, Output::default(), move || {
            println!("first audio after {} ms", started.elapsed().as_millis())
        }));
        let p = player.clone();
        voice.speak(&text, 3, 1.0, move |s| {
            p.push(s);
            true
        });
        player.finish();
        println!("done after {} ms", started.elapsed().as_millis());
    }
}
