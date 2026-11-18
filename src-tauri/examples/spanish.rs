//! Spanish speech spike (ADR 0008, option 2). Checks `spanish::phonemes` against ipa-dict's
//! es_ES list (sounds only: ipa-dict marks stress only on written accents and writes softened
//! b, d, g inconsistently), then speaks test sentences with Kokoro's two Spanish Voices the
//! way Read Aloud does (`Voice::speak_spanish`) into WAV files for a listening check, with
//! Parakeet transcribing them back.
//! Run: cargo run --release --example spanish -- <es_ES.txt> <out dir>

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zpeak_lib::recognizer::Recognizer;
use zpeak_lib::spanish::phonemes;
use zpeak_lib::voice::Voice;

const SENTENCES: &[&str] = &[
    "Hola, ¿cómo estás? Hoy hace muy buen tiempo en Madrid.",
    "La reunión se ha trasladado al jueves por la tarde, así que actualiza tu calendario, por favor.",
    "Las abejas viven en colonias de hasta sesenta mil obreras, guiadas por una sola reina.",
    "El perro de mi vecino ladra cada mañana cuando pasa el cartero.",
    "Pulsa la tecla otra vez para detenerlo.",
    "Quiero una taza de café con leche y un zumo de naranja.",
    "Mi abuela guardaba sus recuerdos en una caja de madera junto a la ventana.",
    // Numbers and a foreign name, which a lexicon would have skipped.
    "En 2026 vinieron 21 personas y Jennifer pagó 3,5 euros por el 15 % del billete.",
];

/// Reduces both sides to the sounds that must agree.
fn sounds(ipa: &str) -> String {
    ipa.chars()
        .filter(|c| !"ˈˌ/.".contains(*c))
        .map(|c| match c {
            'g' | 'ɡ' | 'ɣ' => 'g',
            'β' => 'b',
            'ð' => 'd',
            'j' => 'i',
            'w' => 'u',
            'z' => 's',
            'ŋ' => 'n',
            'ʝ' => 'y',
            'ʧ' => 'C',
            other => other,
        })
        .collect::<String>()
        .replace("tʃ", "C")
}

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
    let mut args = std::env::args().skip(1);
    let dict = PathBuf::from(args.next().expect("es_ES.txt"));
    let out = PathBuf::from(args.next().expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();

    // 1. Agreement with ipa-dict, sounds only.
    let text = std::fs::read_to_string(&dict).unwrap();
    let (mut total, mut same, mut refused) = (0, 0, 0);
    let mut misses: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples = Vec::new();
    for line in text.lines() {
        let Some((word, ipa)) = line.split_once('\t') else {
            continue;
        };
        let ipa = ipa.split(',').next().unwrap().trim();
        total += 1;
        let Some(ours) = phonemes(word) else {
            refused += 1;
            continue;
        };
        if sounds(&ours) == sounds(ipa) {
            same += 1;
        } else {
            let key = format!("{} vs {}", sounds(&ours), sounds(ipa));
            if examples.len() < 25 && total % 97 == 0 {
                examples.push(format!("{word}: ours {ours}  ipa-dict {ipa}"));
            }
            *misses.entry(key).or_default() += 1;
        }
    }
    println!(
        "{total} words: {same} agree ({:.1}%), {} differ, {refused} refused",
        same as f64 * 100.0 / total as f64,
        total - same - refused
    );
    for e in &examples {
        println!("  {e}");
    }

    // 2. Speak the sentences with Kokoro's Spanish Voices, as Read Aloud does: phonemes from
    // the rules, handed to Kokoro directly, so no lexicon and no word is ever unknown.
    let voice = Voice::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models")).expect("load Kokoro");
    // Parakeet understands Spanish, so it can say whether the speech is intelligible.
    let asr = Recognizer::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models")).expect("Parakeet");
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    for (name, sid) in [("ef_dora", 28), ("em_alex", 29)] {
        let mut all = Vec::new();
        let (mut heard_right, mut said) = (0, 0);
        for s in SENTENCES {
            let started = std::time::Instant::now();
            let samples = Rc::new(RefCell::new(Vec::new()));
            let sink = samples.clone();
            voice.speak_by_rules(s, &zpeak_lib::spanish::RULES, sid, 1.0, move |chunk| {
                sink.borrow_mut().extend_from_slice(chunk);
                true
            });
            let audio = samples.borrow().clone();
            let rate = voice.sample_rate();
            println!(
                "  {:.0} ms for {:.1} s of audio",
                started.elapsed().as_millis(),
                audio.len() as f64 / rate as f64
            );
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
            "{}: {:.1} s, Parakeet heard {heard_right} of {said} words ({:.0}%)",
            path.display(),
            all.len() as f64 / voice.sample_rate() as f64,
            heard_right as f64 * 100.0 / said as f64
        );
    }
}
