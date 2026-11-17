//! Spanish pronunciation for Kokoro (ADR 0008, option 2): spelling rules that turn a Spanish
//! word into the phonemes Kokoro's Spanish Voices were trained on, Castilian as espeak-ng
//! writes it, with the stress mark before the stressed vowel and "tʃ" as "ʧ". Kokoro has no
//! Spanish lexicon of its own without espeak-ng (GPL), and Spanish spelling is regular enough
//! for rules: written accents mark irregular stress, and every letter has a fixed sound in
//! its context.

/// Unstressed words, said without a stress mark as espeak-ng does.
const UNSTRESSED: &[&str] = &[
    "a", "al", "con", "de", "del", "el", "en", "la", "las", "le", "les", "lo", "los", "me", "mi", "mis", "nos", "o",
    "os", "para", "pero", "por", "que", "se", "si", "su", "sus", "te", "tu", "tus", "u", "un", "una", "unos", "unas",
    "y", "e", "ni", "sin", "como", "cuando", "donde",
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Vowel,
    Consonant,
}

/// One sound, with what the stress rules need to know about it.
#[derive(Clone, Debug)]
struct Sound {
    ipa: &'static str,
    kind: Kind,
    /// a, e, o, or any vowel with a written accent.
    strong: bool,
    accented: bool,
}

fn vowel(ipa: &'static str, strong: bool, accented: bool) -> Sound {
    Sound {
        ipa,
        kind: Kind::Vowel,
        strong: strong || accented,
        accented,
    }
}

fn consonant(ipa: &'static str) -> Sound {
    Sound {
        ipa,
        kind: Kind::Consonant,
        strong: false,
        accented: false,
    }
}

/// The phonemes for one lowercase or capitalised Spanish word, or None if it has letters
/// Spanish doesn't use (digits, "k" and "w" are fine; "ç" is not).
pub fn phonemes(word: &str) -> Option<String> {
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    if lower.is_empty() || !lower.iter().all(|c| "abcdefghijklmnñopqrstuvwxyzáéíóúü".contains(*c)) {
        return None;
    }
    let sounds = letters_to_sounds(&lower);
    let nuclei = nuclei(&sounds);
    if nuclei.is_empty() {
        return None;
    }
    let stressed = if UNSTRESSED.contains(&word.to_lowercase().as_str()) {
        None
    } else {
        Some(stressed_syllable(&lower, &sounds, &nuclei))
    };

    let mut out = String::new();
    for (i, s) in sounds.iter().enumerate() {
        let syllable = nuclei.iter().position(|n| n.contains(&i));
        let ipa = match (s.kind, syllable) {
            // A weak vowel beside another vowel in its syllable glides: "gracias" → θjas.
            (Kind::Vowel, Some(n)) if nuclei[n].len() > 1 && nucleus_peak(&sounds, &nuclei[n]) != i => match s.ipa {
                "i" => "j",
                "u" => "w",
                other => other,
            },
            _ => s.ipa,
        };
        if let (Some(n), Some(stress)) = (syllable, stressed) {
            if n == stress && nucleus_peak(&sounds, &nuclei[n]) == i {
                out.push('ˈ');
            }
        }
        out.push_str(ipa);
    }
    Some(out)
}

/// Kokoro's phonemes for Spanish `text`, one string per sentence: each word through
/// [`phonemes`], numbers as Spanish words, and the punctuation Kokoro pauses on. Marks Kokoro
/// has no use for ("¿", "¡", quotes, brackets) are dropped, and a word with letters Spanish
/// doesn't use is read without their accents ("façade" as "facade").
pub fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    let say = |current: &mut String, words: &str| {
        for p in words.split(' ').filter_map(word_phonemes) {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&p);
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            say(&mut current, &chars[start..i].iter().collect::<String>());
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (matches!(chars[i], '.' | ',') && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            say(&mut current, &number_words(&chars[start..i].iter().collect::<String>()));
            continue;
        }
        match c {
            ',' | ';' | ':' | '—' | '–' if !current.is_empty() && !current.ends_with(',') => {
                current.push(if matches!(c, '—' | '–') { ',' } else { c })
            }
            '.' | '!' | '?' | '…' | '\n' if !current.is_empty() => {
                current.push(if c == '\n' { '.' } else { c });
                out.push(std::mem::take(&mut current));
            }
            '%' => say(&mut current, "por ciento"),
            _ => {}
        }
        i += 1;
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// A word's phonemes, reading letters Spanish doesn't use without their accents.
fn word_phonemes(word: &str) -> Option<String> {
    phonemes(word).or_else(|| {
        let plain: String = word
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                'à' | 'â' | 'ä' | 'ã' | 'å' => Some('a'),
                'è' | 'ê' | 'ë' => Some('e'),
                'ì' | 'î' | 'ï' => Some('i'),
                'ò' | 'ô' | 'ö' | 'õ' | 'ø' => Some('o'),
                'ù' | 'û' => Some('u'),
                'ç' | 'ß' => Some('s'),
                c if "abcdefghijklmnñopqrstuvwxyzáéíóúü".contains(c) => Some(c),
                _ => None,
            })
            .collect();
        phonemes(&plain)
    })
}

const UNITS: [&str; 30] = [
    "cero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const TENS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];

/// A number as written ("60.000", "3,5", "2026") in Spanish words. A dot between groups of
/// three digits separates thousands; a comma, or another dot, starts the decimals.
pub fn number_words(number: &str) -> String {
    let whole = number.split(',').next().unwrap_or(number);
    let groups: Vec<&str> = whole.split('.').collect();
    let thousands = groups.len() > 1 && groups[1..].iter().all(|g| g.len() == 3);
    let number = if thousands {
        number.replace('.', "")
    } else {
        number.to_owned()
    };
    if let Some((whole, decimals)) = number.split_once([',', '.']) {
        let point = if number.contains(',') { "coma" } else { "punto" };
        return format!("{} {point} {}", number_words(whole), digits_or_number(decimals));
    }
    match number.parse::<u64>() {
        Ok(n) if n < 1_000_000_000_000 && !(number.len() > 1 && number.starts_with('0')) => integer(n),
        _ => digits(&number),
    }
}

fn digits(s: &str) -> String {
    s.chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| UNITS[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

fn digits_or_number(s: &str) -> String {
    if s.starts_with('0') || s.len() > 3 {
        digits(s)
    } else {
        number_words(s)
    }
}

/// `n` below a hundred; `short` uses "un" and "veintiún", as before "mil" and "millones".
fn below_hundred(n: u64, short: bool) -> String {
    let n = n as usize;
    let unit = |u: usize| if short && u == 1 { "un" } else { UNITS[u] };
    match n {
        21 if short => "veintiún".into(),
        0..30 => unit(n).into(),
        _ if n.is_multiple_of(10) => TENS[n / 10].into(),
        _ => format!("{} y {}", TENS[n / 10], unit(n % 10)),
    }
}

fn below_thousand(n: u64, short: bool) -> String {
    match (n / 100, n % 100) {
        (1, 0) => "cien".into(),
        (0, r) => below_hundred(r, short),
        (h, 0) => HUNDREDS[h as usize].into(),
        (h, r) => format!("{} {}", HUNDREDS[h as usize], below_hundred(r, short)),
    }
}

fn below_million(n: u64, short: bool) -> String {
    let (thousands, rest) = (n / 1000, n % 1000);
    let head = match thousands {
        0 => String::new(),
        1 => "mil".into(),
        t => format!("{} mil", below_thousand(t, true)),
    };
    match (head.is_empty(), rest) {
        (true, r) => below_thousand(r, short),
        (false, 0) => head,
        (false, r) => format!("{head} {}", below_thousand(r, short)),
    }
}

fn integer(n: u64) -> String {
    if n == 0 {
        return UNITS[0].into();
    }
    let (millions, rest) = (n / 1_000_000, n % 1_000_000);
    let head = match millions {
        0 => String::new(),
        1 => "un millón".into(),
        m => format!("{} millones", below_million(m, true)),
    };
    match (head.is_empty(), rest) {
        (true, r) => below_million(r, false),
        (false, 0) => head,
        (false, r) => format!("{head} {}", below_million(r, false)),
    }
}

fn is_vowel_letter(c: char) -> bool {
    "aeiouáéíóúü".contains(c)
}

fn letters_to_sounds(w: &[char]) -> Vec<Sound> {
    let at = |i: usize| w.get(i).copied();
    let front = |i: usize| matches!(at(i), Some('e' | 'i' | 'é' | 'í'));
    let mut out: Vec<Sound> = Vec::new();
    // b, d and g are stops at the start, after a nasal, and (d) after l; elsewhere softer.
    let soft = |out: &Vec<Sound>, d: bool| match out.last() {
        None => false,
        Some(p) => !(p.ipa == "m" || p.ipa == "n" || p.ipa == "ŋ" || (d && p.ipa == "l")),
    };
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        let next = at(i + 1);
        let mut step = 1;
        match c {
            'a' => out.push(vowel("a", true, false)),
            'e' => out.push(vowel("e", true, false)),
            'o' => out.push(vowel("o", true, false)),
            'i' => out.push(vowel("i", false, false)),
            'u' => out.push(vowel("u", false, false)),
            'ü' => out.push(vowel("u", false, false)),
            'á' => out.push(vowel("a", true, true)),
            'é' => out.push(vowel("e", true, true)),
            'ó' => out.push(vowel("o", true, true)),
            'í' => out.push(vowel("i", false, true)),
            'ú' => out.push(vowel("u", false, true)),
            'y' => {
                // A vowel at the end ("hoy", "muy") or alone ("y"); a consonant elsewhere.
                if next.is_none() && i > 0 && is_vowel_letter(w[i - 1]) || w.len() == 1 {
                    out.push(vowel("i", false, false));
                } else {
                    out.push(consonant("ʝ"));
                }
            }
            'b' | 'v' => out.push(consonant(if soft(&out, false) { "β" } else { "b" })),
            'd' => out.push(consonant(if soft(&out, true) { "ð" } else { "d" })),
            'g' => {
                if front(i + 1) {
                    out.push(consonant("x"));
                } else {
                    out.push(consonant(if soft(&out, false) { "ɣ" } else { "ɡ" }));
                    // "gue", "gui": the u is silent; "güe" keeps it.
                    if next == Some('u') && front(i + 2) {
                        step = 2;
                    }
                }
            }
            'c' => {
                if next == Some('h') {
                    out.push(consonant("ʧ"));
                    step = 2;
                } else if front(i + 1) {
                    out.push(consonant("θ"));
                } else {
                    out.push(consonant("k"));
                }
            }
            'q' => {
                out.push(consonant("k"));
                if next == Some('u') {
                    step = 2;
                }
            }
            'z' => out.push(consonant("θ")),
            'j' => out.push(consonant("x")),
            'h' => {}
            'l' => {
                if next == Some('l') {
                    out.push(consonant("ʎ"));
                    step = 2;
                } else {
                    out.push(consonant("l"));
                }
            }
            'r' => {
                let trill = next == Some('r') || i == 0 || matches!(out.last().map(|s| s.ipa), Some("n" | "l" | "s"));
                out.push(consonant(if trill { "r" } else { "ɾ" }));
                if next == Some('r') {
                    step = 2;
                }
            }
            'ñ' => out.push(consonant("ɲ")),
            'n' => {
                // Before k, g and j it is said at the back of the mouth: "tengo", "banco".
                let velar = matches!(next, Some('k' | 'q' | 'j'))
                    || (next == Some('c') && !front(i + 2) && at(i + 2) != Some('h'))
                    || (next == Some('g'));
                // And with the lips before b, v, p and m: "enviar" → embjar.
                let labial = matches!(next, Some('b' | 'v' | 'p' | 'm'));
                out.push(consonant(if velar {
                    "ŋ"
                } else if labial {
                    "m"
                } else {
                    "n"
                }));
            }
            'x' => {
                out.push(consonant("k"));
                out.push(consonant("s"));
            }
            's' => {
                // Voiced before a voiced consonant: "mismo" → mizmo.
                let voiced = matches!(next, Some('b' | 'v' | 'd' | 'g' | 'l' | 'm' | 'n' | 'r'));
                out.push(consonant(if voiced { "z" } else { "s" }));
            }
            'w' => out.push(consonant("w")),
            'k' => out.push(consonant("k")),
            'm' => out.push(consonant("m")),
            'p' => out.push(consonant("p")),
            't' => out.push(consonant("t")),
            'f' => out.push(consonant("f")),
            _ => {}
        }
        i += step;
    }
    out
}

/// Each syllable's vowels, as indices into `sounds`. Two strong vowels part ("le·o");
/// a weak one joins its neighbour ("cie·lo", "cui·da").
fn nuclei(sounds: &[Sound]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut last_vowel: Option<usize> = None;
    for (i, s) in sounds.iter().enumerate() {
        if s.kind != Kind::Vowel {
            last_vowel = None;
            continue;
        }
        let joins = last_vowel.is_some_and(|p| {
            let (a, b) = (&sounds[p], s);
            let group = out.last().unwrap();
            // At most three vowels in one syllable ("buey"), and never two strong ones.
            !(a.strong && b.strong) && !group.iter().filter(|&&g| sounds[g].strong).any(|_| b.strong)
        });
        if joins {
            out.last_mut().unwrap().push(i);
        } else {
            out.push(vec![i]);
        }
        last_vowel = Some(i);
    }
    out
}

/// The vowel a syllable's stress falls on: its strong vowel, else the last ("cuí", "ciu·dad").
fn nucleus_peak(sounds: &[Sound], nucleus: &[usize]) -> usize {
    nucleus
        .iter()
        .copied()
        .find(|&i| sounds[i].strong)
        .unwrap_or(*nucleus.last().unwrap())
}

/// Which syllable is stressed: a written accent wins; otherwise the next to last when the
/// word ends in a vowel, n or s, and the last when it doesn't.
fn stressed_syllable(word: &[char], sounds: &[Sound], nuclei: &[Vec<usize>]) -> usize {
    if let Some(n) = nuclei.iter().position(|n| n.iter().any(|&i| sounds[i].accented)) {
        return n;
    }
    let last = nuclei.len() - 1;
    let ends_open = matches!(word.last(), Some('a' | 'e' | 'i' | 'o' | 'u' | 'n' | 's'));
    if ends_open && last > 0 {
        last - 1
    } else {
        last
    }
}

#[cfg(test)]
mod tests {
    use super::phonemes;

    fn p(word: &str) -> String {
        phonemes(word).unwrap()
    }

    #[test]
    fn stress_follows_the_spelling_rules() {
        assert_eq!(p("casa"), "kˈasa");
        assert_eq!(p("hablan"), "ˈaβlan");
        assert_eq!(p("ciudad"), "θjuðˈað");
        assert_eq!(p("reloj"), "relˈox");
        assert_eq!(p("canción"), "kanθjˈon");
        assert_eq!(p("teléfono"), "telˈefono");
        assert_eq!(p("país"), "paˈis");
        assert_eq!(p("día"), "dˈia");
    }

    #[test]
    fn letters_take_their_sounds_in_context() {
        assert_eq!(p("gracias"), "ɡɾˈaθjas");
        assert_eq!(p("guerra"), "ɡˈera");
        assert_eq!(p("pingüino"), "piŋɡwˈino");
        assert_eq!(p("gente"), "xˈente");
        assert_eq!(p("agua"), "ˈaɣwa");
        assert_eq!(p("lobo"), "lˈoβo");
        assert_eq!(p("hombre"), "ˈombɾe");
        assert_eq!(p("nada"), "nˈaða");
        assert_eq!(p("calle"), "kˈaʎe");
        assert_eq!(p("mañana"), "maɲˈana");
        assert_eq!(p("muchacho"), "muʧˈaʧo");
        assert_eq!(p("queso"), "kˈeso");
        assert_eq!(p("rosa"), "rˈosa");
        assert_eq!(p("honra"), "ˈonra");
        assert_eq!(p("pero"), "peɾo");
        assert_eq!(p("perro"), "pˈero");
        assert_eq!(p("tengo"), "tˈeŋɡo");
        assert_eq!(p("mismo"), "mˈizmo");
        assert_eq!(p("examen"), "eksˈamen");
        assert_eq!(p("yo"), "ʝˈo");
        assert_eq!(p("hoy"), "ˈoj");
        assert_eq!(p("y"), "i");
        assert_eq!(p("zapato"), "θapˈato");
        assert_eq!(p("aldea"), "aldˈea");
        assert_eq!(p("enviar"), "embjˈaɾ");
        assert_eq!(p("inmenso"), "immˈenso");
    }

    #[test]
    fn numbers_are_spanish_words() {
        use super::number_words as n;
        assert_eq!(n("0"), "cero");
        assert_eq!(n("1"), "uno");
        assert_eq!(n("16"), "dieciséis");
        assert_eq!(n("21"), "veintiuno");
        assert_eq!(n("31"), "treinta y uno");
        assert_eq!(n("60"), "sesenta");
        assert_eq!(n("100"), "cien");
        assert_eq!(n("101"), "ciento uno");
        assert_eq!(n("555"), "quinientos cincuenta y cinco");
        assert_eq!(n("1000"), "mil");
        assert_eq!(n("21000"), "veintiún mil");
        assert_eq!(n("60.000"), "sesenta mil");
        assert_eq!(n("2026"), "dos mil veintiséis");
        assert_eq!(n("1000000"), "un millón");
        assert_eq!(n("2.500.000"), "dos millones quinientos mil");
        assert_eq!(n("3,5"), "tres coma cinco");
        assert_eq!(n("3.5"), "tres punto cinco");
        assert_eq!(n("1.000,25"), "mil coma veinticinco");
        assert_eq!(n("007"), "cero cero siete");
    }

    #[test]
    fn sentences_keep_pauses_and_drop_marks() {
        use super::sentences;
        assert_eq!(
            sentences("¡Hola, Ana! ¿Cómo estás?"),
            vec!["ˈola, ˈana!", "kˈomo estˈas?"]
        );
        assert_eq!(sentences("Son 60 abejas."), vec!["sˈon sesˈenta aβˈexas."]);
        assert_eq!(sentences("Un 5 % más"), vec!["un θˈiŋko poɾ θjˈento mˈas"]);
        assert_eq!(sentences("Una façade"), vec!["una fasˈaðe"]);
        assert!(sentences("¿?").is_empty());
    }

    #[test]
    fn foreign_letters_are_refused() {
        assert_eq!(phonemes("façade"), None);
        assert_eq!(phonemes("3D"), None);
        assert_eq!(phonemes(""), None);
    }
}
