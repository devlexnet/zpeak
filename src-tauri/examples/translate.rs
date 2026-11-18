//! Translate spike (ADR 0008): fxtranslate, a Rust port of Firefox's translation engine, run in
//! the app's own binary beside the Decision Model (ONNX Runtime) and the Language Model
//! (llama.cpp). Downloads each pair into a cache, then times loading, a short Selection and a
//! paragraph, and prints the translations for a quality read.
//! Run: cargo run --release --example translate -- <cache dir> [pairs, e.g. en-es es-en]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use fxtranslate::{cache::Cache, engine::Engine, fetch::NetworkFetch, loader::ensure_files};
use zpeak_lib::decision::{DecisionModel, DECISION_DIR};
use zpeak_lib::language_model::{LanguageModel, LANGUAGE_DIR, MODEL_FILE};

fn peak_mb() -> f64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage.ru_maxrss as f64 / 1_048_576.0
}

const EN: &[&str] = &[
    "Press the Hotkey again to stop.",
    "The meeting has been moved to Thursday at 3 pm, so please update your calendar.",
    "Honey bees live in colonies of up to 60,000 workers led by a single queen. They make honey from nectar and store it in wax combs. Their waggle dance tells nestmates where food is, how far away it is, and in which direction.",
    "I'm not sure we can ship this by Friday; the build keeps failing on CI and nobody knows why.",
    "Run git rebase -i HEAD~3 to squash the last three commits.",
];
const ES: &[&str] = &[
    "Vuelve a pulsar la tecla para detenerlo.",
    "La reunión se ha trasladado al jueves a las tres de la tarde, así que actualiza tu calendario, por favor.",
];
const FR: &[&str] = &["Je voudrais une tasse de café, s'il vous plaît, et l'addition."];

fn main() {
    let mut args = std::env::args().skip(1);
    let cache = Cache::with_root(PathBuf::from(args.next().expect("cache dir")));
    let mut pairs: Vec<String> = args.collect();
    if pairs.is_empty() {
        pairs = ["en-es", "en-fr", "en-it", "en-pt", "es-en", "fr-en"]
            .map(String::from)
            .to_vec();
    }

    // The other two native runtimes, loaded first so a symbol clash shows at once.
    let models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
    let decision = DecisionModel::load(&models.join(DECISION_DIR)).expect("Decision Model");
    let lm_file = PathBuf::from(std::env::var("HOME").unwrap())
        .join("Library/Application Support/net.devlex.zpeak/models")
        .join(LANGUAGE_DIR)
        .join(MODEL_FILE);
    let lm = lm_file
        .exists()
        .then(|| LanguageModel::load(&lm_file).expect("Language Model"));
    if let Some(lm) = &lm {
        lm.generate("Answer in one word.", "Hi", 2, &AtomicBool::new(false), |_| true)
            .expect("Language Model runs");
    }
    println!(
        "Decision Model: {}, Language Model: {}, peak {:.0} MB",
        decision.decide("open Safari").unwrap().guesses[0].operation,
        if lm.is_some() { "loaded" } else { "not installed" },
        peak_mb()
    );

    for pair in &pairs {
        let (src, trg) = pair.split_once('-').expect("pair like en-es");
        let t = Instant::now();
        let files = ensure_files(&NetworkFetch::new(), &cache, src, trg).expect("download");
        let size: u64 = [&files.model, &files.src_vocab, &files.trg_vocab]
            .iter()
            .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
            .sum::<u64>();
        println!(
            "\n== {pair}: {:.1} MB, fetched in {:.1} s",
            size as f64 / 1e6,
            t.elapsed().as_secs_f64()
        );

        let before = peak_mb();
        let t = Instant::now();
        let engine = Engine::load_mmapped(&files.model, &files.src_vocab, &files.trg_vocab).expect("load");
        println!("loaded in {} ms", t.elapsed().as_millis());

        let texts = match src {
            "en" => EN,
            "es" => ES,
            _ => FR,
        };
        for (i, text) in texts.iter().enumerate() {
            let t = Instant::now();
            let out = engine.translate_long(text);
            let words = text.split_whitespace().count();
            println!(
                "{:>5} ms {}{words:>3} words  {out}",
                t.elapsed().as_millis(),
                if i == 0 { "(first) " } else { "" }
            );
        }
        println!("peak {:.0} MB (+{:.0})", peak_mb(), peak_mb() - before);
    }
}
