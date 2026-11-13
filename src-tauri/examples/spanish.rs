//! Spanish speech spike (ADR 0008, option 2). Checks `spanish::phonemes` against ipa-dict's
//! es_ES list (sounds only: ipa-dict marks stress only on written accents and writes softened
//! b, d, g inconsistently), writes a Kokoro lexicon of every word in it, and speaks test
//! sentences with Kokoro's two Spanish Voices into WAV files for a listening check.
//! Run: cargo run --release --example spanish -- <es_ES.txt> <out dir>

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};
use zpeak_lib::recognizer::Recognizer;
use zpeak_lib::spanish::{lexicon_line, phonemes};

const SENTENCES: &[&str] = &[
    "Hola, ¿cómo estás? Hoy hace muy buen tiempo en Madrid.",
    "La reunión se ha trasladado al jueves por la tarde, así que actualiza tu calendario, por favor.",
    "Las abejas viven en colonias de hasta sesenta mil obreras, guiadas por una sola reina.",
    "El perro de mi vecino ladra cada mañana cuando pasa el cartero.",
    "Pulsa la tecla otra vez para detenerlo.",
    "Quiero una taza de café con leche y un zumo de naranja.",
    "Mi abuela guardaba sus recuerdos en una caja de madera junto a la ventana.",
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
    for v in [16u32] {
        f.write_all(&v.to_le_bytes()).unwrap();
    }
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
    let mut lexicon = Vec::new();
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
        lexicon.push(lexicon_line(word).unwrap());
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

    // 2. The lexicon, plus the test sentences' own words.
    for s in SENTENCES {
        for w in s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) {
            if let Some(l) = lexicon_line(w) {
                lexicon.push(l);
            }
        }
    }
    lexicon.sort();
    lexicon.dedup_by(|a, b| a.split(' ').next() == b.split(' ').next());
    let lex_path = out.join("lexicon-es.txt");
    std::fs::write(&lex_path, lexicon.join("\n") + "\n").unwrap();
    println!(
        "lexicon: {} words, {:.1} MB",
        lexicon.len(),
        std::fs::metadata(&lex_path).unwrap().len() as f64 / 1e6
    );

    // 3. Speak the sentences with Kokoro's Spanish Voices.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("models/kokoro-multi-lang-v1_0");
    let file = |p: &Path| Some(p.to_string_lossy().into_owned());
    let config = OfflineTtsConfig {
        model: OfflineTtsModelConfig {
            kokoro: OfflineTtsKokoroModelConfig {
                model: file(&dir.join("model.onnx")),
                voices: file(&dir.join("voices.bin")),
                tokens: file(&dir.join("tokens.txt")),
                lexicon: file(&lex_path),
                lang: Some("es".into()),
                ..Default::default()
            },
            num_threads: 4,
            ..Default::default()
        },
        ..Default::default()
    };
    let tts = OfflineTts::create(&config).expect("load Kokoro");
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
            // Kokoro's lexicon lookup keeps ¿ and ¡ on the word, so they go first.
            let clean = s.replace(['¿', '¡'], "");
            let audio = tts
                .generate_with_config(
                    &clean,
                    &GenerationConfig {
                        sid,
                        speed: 1.0,
                        ..Default::default()
                    },
                    None::<fn(&[f32], f32) -> bool>,
                )
                .expect("speak");
            let heard = asr.transcribe(audio.samples(), tts.sample_rate() as u32);
            let (want, got) = (words(s), words(&heard));
            heard_right += want.iter().filter(|w| got.contains(w)).count();
            said += want.len();
            println!("  {name} heard: {heard}");
            all.extend_from_slice(audio.samples());
            all.extend(std::iter::repeat_n(0.0, tts.sample_rate() as usize / 2));
        }
        let path = out.join(format!("{name}.wav"));
        write_wav(&path, &all, tts.sample_rate() as u32);
        println!(
            "{}: {:.1} s, Parakeet heard {heard_right} of {said} words ({:.0}%)",
            path.display(),
            all.len() as f64 / tts.sample_rate() as f64,
            heard_right as f64 * 100.0 / said as f64
        );
    }
}
