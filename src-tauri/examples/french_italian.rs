//! French and Italian speech check (ADR 0008): speaks test sentences with Kokoro's French and
//! Italian Voices the way Read Aloud does (`Voice::speak_by_rules` with `french::RULES` and
//! `italian::RULES`) into WAV files for a listening check, with Parakeet transcribing them back.
//! Run: cargo run --release --example french_italian -- <out dir>

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zpeak_lib::recognizer::Recognizer;
use zpeak_lib::spoken::Rules;
use zpeak_lib::voice::Voice;

const FRENCH: &[&str] = &[
    "Bonjour, comment allez-vous aujourd'hui ?",
    "La réunion a été déplacée à jeudi après-midi, alors mettez votre calendrier à jour.",
    "Les abeilles vivent en colonies de soixante mille ouvrières, guidées par une seule reine.",
    "Le chien de mon voisin aboie chaque matin quand le facteur passe.",
    "Je voudrais une tasse de café au lait et un jus d'orange, s'il vous plaît.",
    "En 2026, 21 personnes ont payé 3,5 euros pour la maison.",
];

const ITALIAN: &[&str] = &[
    "Ciao, come stai? Oggi fa molto bel tempo a Roma.",
    "La riunione è stata spostata a giovedì pomeriggio, quindi aggiorna il calendario.",
    "Le api vivono in colonie fino a sessantamila operaie, guidate da una sola regina.",
    "Il cane del mio vicino abbaia ogni mattina quando passa il postino.",
    "Vorrei una tazza di caffè con latte e un succo d'arancia, per favore.",
    "Nel 2026, 21 persone hanno pagato 3,5 euro per il biglietto.",
];

fn write_wav(path: &Path, samples: &[f32], rate: u32) {
    let mut f = std::fs::File::create(path).unwrap();
    let data = (samples.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    for v in [1u16, 1] {
        f.write_all(&v.to_le_bytes()).unwrap();
    }
    f.write_all(&rate.to_le_bytes()).unwrap();
    f.write_all(&(rate * 2).to_le_bytes()).unwrap();
    for v in [2u16, 16] {
        f.write_all(&v.to_le_bytes()).unwrap();
    }
    f.write_all(b"data").unwrap();
    f.write_all(&data.to_le_bytes()).unwrap();
    for s in samples {
        f.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
            .unwrap();
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let voice = Voice::load(&models).expect("load Kokoro");
    let asr = Recognizer::load(&models).expect("Parakeet");
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    // Speaker ids from the model's speaker_names.
    let runs: [(&str, i32, &Rules, &[&str]); 3] = [
        ("ff_siwis", 30, &zpeak_lib::french::RULES, FRENCH),
        ("if_sara", 35, &zpeak_lib::italian::RULES, ITALIAN),
        ("im_nicola", 36, &zpeak_lib::italian::RULES, ITALIAN),
    ];
    for (name, sid, rules, sentences) in runs {
        let mut all = Vec::new();
        let (mut heard_right, mut said) = (0, 0);
        for s in sentences {
            let samples = Rc::new(RefCell::new(Vec::new()));
            let sink = samples.clone();
            voice.speak_by_rules(s, rules, sid, 1.0, move |chunk| {
                sink.borrow_mut().extend_from_slice(chunk);
                true
            });
            let audio = samples.borrow().clone();
            let rate = voice.sample_rate();
            let heard = asr.transcribe(&audio, rate);
            let (want, got) = (words(s), words(&heard));
            heard_right += want.iter().filter(|w| got.contains(w)).count();
            said += want.len();
            println!("  {name} heard: {heard}");
            all.extend_from_slice(&audio);
            all.extend(std::iter::repeat_n(0.0, rate as usize / 2));
        }
        let path = out.join(format!("{name}.wav"));
        write_wav(&path, &all, voice.sample_rate());
        println!(
            "{}: Parakeet heard {heard_right} of {said} words ({:.0}%)",
            path.display(),
            heard_right as f64 * 100.0 / said as f64
        );
    }
}
