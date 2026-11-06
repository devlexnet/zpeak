//! Records three seconds from the default microphone and prints what arrived.
//! Run: cargo run --release --example mic [microphone name]   (talk while it records)

use std::time::Duration;

use zpeak_lib::mic::{self, Mic};

fn main() {
    let preferred = std::env::args().nth(1);
    println!("Microphones: {:?}", mic::names());
    println!("Using: {:?}", mic::current(preferred.as_deref()));
    let mic = Mic::start(
        std::env::args().nth(1),
        |_| {},
        |err| eprintln!("microphone error: {err}"),
    );
    println!("Recording 3 s, say something…");
    std::thread::sleep(Duration::from_secs(3));
    let rec = mic.stop();
    println!(
        "{} samples at {} Hz, peak level {:.4}",
        rec.len(),
        rec.rate(),
        rec.peak()
    );
}
