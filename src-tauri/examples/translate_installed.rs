//! Translate through the app's own code (`translate::translate_with`) on models unpacked from
//! the release archives, as Settings would install them.
//! Run: cargo run --release --example translate_installed -- <models dir>

use std::path::PathBuf;
use std::time::Instant;

use zpeak_lib::translate::{detect, translate_with, Language, Translators};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("models dir"));
    let translators = Translators::default();
    let locate = |dir: &str| root.join(dir).is_dir().then(|| root.clone());
    for (text, to) in [
        (
            "Run git rebase -i HEAD~3 to squash the last three commits.",
            Language::Es,
        ),
        ("See you on Friday.", Language::Fr),
        ("La reunión se ha trasladado al jueves por la tarde.", Language::En),
        ("La reunión se ha trasladado al jueves por la tarde.", Language::Fr),
        ("A reunião foi transferida para quinta-feira à tarde.", Language::It),
    ] {
        let from = detect(text).unwrap_or(Language::En);
        let started = Instant::now();
        let out = translate_with(&translators, locate, text, from, to);
        println!(
            "{:>4} ms {}→{}: {out:?}",
            started.elapsed().as_millis(),
            from.code(),
            to.code()
        );
    }
}
