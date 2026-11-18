//! Portuguese speech spike (ADR 0008, option 2). Checks `portuguese::phonemes` against
//! ipa-dict's pt_BR list, sounds and stress separately, then speaks test sentences with
//! Kokoro's Brazilian Portuguese Voices the way Read Aloud does (`Voice::speak_by_rules`)
//! into WAV files for a listening check, with Parakeet transcribing them back.
//! Run: cargo run --release --example portuguese -- <pt_BR.txt> <out dir>

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zpeak_lib::portuguese::{phonemes, RULES};
use zpeak_lib::recognizer::Recognizer;
use zpeak_lib::voice::Voice;

const SENTENCES: &[&str] = &[
    "Olá, tudo bem? Hoje está fazendo um tempo ótimo no Rio de Janeiro.",
    "A reunião foi transferida para quinta-feira à tarde, então atualize sua agenda, por favor.",
    "As abelhas vivem em colônias de até sessenta mil operárias, guiadas por uma única rainha.",
    "O cachorro do meu vizinho late toda manhã quando o carteiro passa.",
    "Pressione a tecla novamente para parar.",
    "Eu queria um café com leite e um suco de laranja.",
    "Minha avó guardava suas lembranças numa caixa de madeira perto da janela.",
    // Numbers and a foreign name.
    "Em 2026 vieram 21 pessoas e Jennifer pagou 3,5 euros por 15 % da passagem.",
];

const VOWELS: &str = "aɐeɛiɪoɔuʊ";

/// Writes both sides alike: nasal vowels as a vowel and a tilde, ʧ and ʤ as one letter, the
/// stress mark just before its vowel.
fn norm(ipa: &str) -> String {
    let mut s = String::new();
    for c in ipa.chars() {
        match c {
            'ã' => s.push_str("a\u{303}"),
            'ẽ' => s.push_str("e\u{303}"),
            'ĩ' => s.push_str("i\u{303}"),
            'õ' => s.push_str("o\u{303}"),
            'ũ' => s.push_str("u\u{303}"),
            'ỹ' => s.push_str("j\u{303}"),
            'y' => s.push('j'),
            'ə' => s.push('ɐ'),
            'g' => s.push('ɡ'),
            'ɣ' | 'ʁ' | 'h' => s.push('x'),
            '.' | '/' => {}
            c => s.push(c),
        }
    }
    let s = s.replace("tʃ", "ʧ").replace("dʒ", "ʤ").replace("ʊ\u{303}", "w\u{303}");
    // Move each stress mark from the syllable's start to its vowel.
    let mut out = String::new();
    let mut pending = false;
    for c in s.chars() {
        if c == 'ˈ' {
            pending = true;
            continue;
        }
        if pending && VOWELS.contains(c) {
            out.push('ˈ');
            pending = false;
        }
        out.push(c);
    }
    out
}

/// The sounds without stress, with the reduced vowels merged into their full ones, nasal a
/// written one way, and s before a consonant as s (ipa-dict writes Rio's ʃ there).
fn sounds(norm: &str) -> String {
    let chars: Vec<char> = norm
        .replace("ɐ\u{303}", "a\u{303}")
        .chars()
        .filter(|&c| c != 'ˈ')
        .collect();
    (0..chars.len())
        .map(|i| match chars[i] {
            'ʃ' if chars
                .get(i + 1)
                .is_some_and(|c| !VOWELS.contains(*c) && *c != '\u{303}') =>
            {
                's'
            }
            c => c,
        })
        .map(|c| match c {
            'ɪ' => 'i',
            'ʊ' => 'u',
            other => other,
        })
        .collect()
}

/// How many vowels come before the stress mark.
fn stress(norm: &str) -> Option<usize> {
    let i = norm.find('ˈ')?;
    Some(norm[..i].chars().filter(|c| VOWELS.contains(*c)).count())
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
    let dict = PathBuf::from(args.next().expect("pt_BR.txt"));
    let out = PathBuf::from(args.next().expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();

    // 1. Agreement with ipa-dict: sounds, stress, both.
    let text = std::fs::read_to_string(&dict).unwrap();
    let (mut total, mut same_sounds, mut same_stress, mut same_both, mut refused) = (0, 0, 0, 0, 0);
    let mut misses: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples = Vec::new();
    for line in text.lines() {
        let Some((word, ipa)) = line.split_once('\t') else {
            continue;
        };
        let theirs = norm(ipa.split(',').next().unwrap().trim());
        total += 1;
        let Some(ours) = phonemes(word) else {
            refused += 1;
            continue;
        };
        let ours = norm(&ours);
        let sound = sounds(&ours) == sounds(&theirs);
        // ipa-dict stresses every word; ours leaves short words like "de" unstressed.
        let stressed = stress(&ours).is_none() || stress(&ours) == stress(&theirs);
        same_sounds += sound as usize;
        same_stress += stressed as usize;
        same_both += (sound && stressed) as usize;
        if !sound {
            let (a, b): (Vec<char>, Vec<char>) = (sounds(&ours).chars().collect(), sounds(&theirs).chars().collect());
            let k = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
            let pick = |v: &[char]| v[k.saturating_sub(1)..(k + 2).min(v.len())].iter().collect::<String>();
            let key = format!("{} vs {}", pick(&a), pick(&b));
            if std::env::var("KEY").is_ok_and(|k| k == key) {
                println!("  {word}: ours {ours}  ipa-dict {theirs}");
            }
            *misses.entry(key).or_default() += 1;
        }
        if (!sound || !stressed) && examples.len() < 40 && total % 211 == 0 {
            examples.push(format!("{word}: ours {ours}  ipa-dict {theirs}"));
        }
    }
    let pc = |n: usize| n as f64 * 100.0 / total as f64;
    println!(
        "{total} words, {refused} refused: sounds {:.1}%, stress {:.1}%, both {:.1}%",
        pc(same_sounds),
        pc(same_stress),
        pc(same_both)
    );
    let mut top: Vec<_> = misses.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (k, n) in top.iter().take(30) {
        println!("  {n:6}  ours {k}");
    }
    for e in &examples {
        println!("  {e}");
    }

    if args.next().as_deref() == Some("dict") {
        return;
    }

    // 2. Speak the sentences with Kokoro's Portuguese Voices, as Read Aloud does: phonemes from
    // the rules, handed to Kokoro directly, so no lexicon and no word is ever unknown.
    let voice = Voice::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models")).expect("load Kokoro");
    // Parakeet understands Portuguese, so it can say whether the speech is intelligible.
    let asr = Recognizer::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("models")).expect("Parakeet");
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    for (name, sid) in [("pf_dora", 42), ("pm_alex", 43)] {
        let mut all = Vec::new();
        let (mut heard_right, mut said) = (0, 0);
        for s in SENTENCES {
            let started = std::time::Instant::now();
            let samples = Rc::new(RefCell::new(Vec::new()));
            let sink = samples.clone();
            voice.speak_by_rules(s, &RULES, sid, 1.0, move |chunk| {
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
