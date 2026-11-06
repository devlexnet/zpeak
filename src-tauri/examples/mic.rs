//! Records three seconds from the default microphone and prints what arrived.
//! Run: cargo run --release --example mic   (talk while it records)

use std::time::Duration;

use zpeak_lib::mic::Mic;

fn main() {
    let mic = Mic::start(|_| {}, |err| eprintln!("microphone error: {err}"));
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
