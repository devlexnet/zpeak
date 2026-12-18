//! British speech check: speaks test sentences with Kokoro's British Voices the way Read Aloud
//! does (`Voice::speak_by_lexicon`, phonemes from Kokoro's British lexicon), into WAV files for a
//! listening check, with Parakeet transcribing them back. An American Voice reads the same
//! sentences for comparison.
//! Run: cargo run --release --example british -- <out dir>

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zpeak_lib::british::{Lexicon, LEXICON};
use zpeak_lib::recognizer::Recognizer;
use zpeak_lib::voice::Voice;

const SENTENCES: &[&str] = &[
    "I'd like a tomato and a glass of water, please.",
    "The schedule for the garage was moved to half past four on Tuesday.",
    "Don't forget your umbrella; it's going to rain in London tomorrow.",
    // Numbers, an acronym and a name the lexicon doesn't have.
    "In 2026, 21 people paid 3 pounds each for the NHS leaflet from Zpeak.",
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
    let lexicon = Lexicon::load(&models.join("kokoro-multi-lang-v1_0"), LEXICON).expect("British lexicon");
    let asr = Recognizer::load(&models).expect("Parakeet");
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    // Speaker ids from the model's speaker_names.
    for (name, sid) in [
        ("bf_emma", 21),
        ("bm_george", 26),
        ("af_heart", 3),
        ("af_heart_lexicon", 3),
    ] {
        let mut all = Vec::new();
        let (mut heard_right, mut said) = (0, 0);
        for s in SENTENCES {
            let started = std::time::Instant::now();
            let samples = Rc::new(RefCell::new(Vec::new()));
            let sink = samples.clone();
            let on_audio = move |chunk: &[f32]| {
                sink.borrow_mut().extend_from_slice(chunk);
                true
            };
            if name.starts_with('b') {
                voice.speak_by_lexicon(&lexicon, s, &[], sid, 1.0, on_audio);
            } else if name.ends_with("lexicon") {
                // The route of text with a Pronunciation in phonemes.
                voice.speak_by_lexicon(voice.american().unwrap(), s, &[], sid, 1.0, on_audio);
            } else {
                voice.speak(s, sid, 1.0, on_audio);
            }
            let audio = samples.borrow().clone();
            let rate = voice.sample_rate();
            let heard = asr.transcribe(&audio, rate);
            let (want, got) = (words(s), words(&heard));
            heard_right += want.iter().filter(|w| got.contains(w)).count();
            said += want.len();
            println!(
                "  {name} {:.0} ms for {:.1} s, heard: {heard}",
                started.elapsed().as_millis(),
                audio.len() as f64 / rate as f64
            );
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
