//! The languages Dictation can be set to (SPEC → Languages): Whisper's 100, of which Parakeet
//! covers 25 without a download. Codes are Whisper's.

/// (code, English name), by name.
pub const ALL: &[(&str, &str)] = &[
    ("af", "Afrikaans"),
    ("sq", "Albanian"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("hy", "Armenian"),
    ("as", "Assamese"),
    ("az", "Azerbaijani"),
    ("ba", "Bashkir"),
    ("eu", "Basque"),
    ("be", "Belarusian"),
    ("bn", "Bengali"),
    ("bs", "Bosnian"),
    ("br", "Breton"),
    ("bg", "Bulgarian"),
    ("my", "Burmese"),
    ("yue", "Cantonese"),
    ("ca", "Catalan"),
    ("zh", "Chinese"),
    ("hr", "Croatian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("et", "Estonian"),
    ("fo", "Faroese"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("gl", "Galician"),
    ("ka", "Georgian"),
    ("de", "German"),
    ("el", "Greek"),
    ("gu", "Gujarati"),
    ("ht", "Haitian Creole"),
    ("ha", "Hausa"),
    ("haw", "Hawaiian"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("jw", "Javanese"),
    ("kn", "Kannada"),
    ("kk", "Kazakh"),
    ("km", "Khmer"),
    ("ko", "Korean"),
    ("lo", "Lao"),
    ("la", "Latin"),
    ("lv", "Latvian"),
    ("ln", "Lingala"),
    ("lt", "Lithuanian"),
    ("lb", "Luxembourgish"),
    ("mk", "Macedonian"),
    ("mg", "Malagasy"),
    ("ms", "Malay"),
    ("ml", "Malayalam"),
    ("mt", "Maltese"),
    ("mi", "Maori"),
    ("mr", "Marathi"),
    ("mn", "Mongolian"),
    ("ne", "Nepali"),
    ("no", "Norwegian"),
    ("nn", "Norwegian Nynorsk"),
    ("oc", "Occitan"),
    ("ps", "Pashto"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("pa", "Punjabi"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sa", "Sanskrit"),
    ("sr", "Serbian"),
    ("sn", "Shona"),
    ("sd", "Sindhi"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("so", "Somali"),
    ("es", "Spanish"),
    ("su", "Sundanese"),
    ("sw", "Swahili"),
    ("sv", "Swedish"),
    ("tl", "Tagalog"),
    ("tg", "Tajik"),
    ("ta", "Tamil"),
    ("tt", "Tatar"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("bo", "Tibetan"),
    ("tr", "Turkish"),
    ("tk", "Turkmen"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("uz", "Uzbek"),
    ("vi", "Vietnamese"),
    ("cy", "Welsh"),
    ("yi", "Yiddish"),
    ("yo", "Yoruba"),
];

/// What Parakeet TDT v3 transcribes, telling them apart by itself (its model card).
pub const PARAKEET: &[&str] = &[
    "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro",
    "sk", "sl", "es", "sv", "ru", "uk",
];

/// Settings' Dictation language that lets Whisper tell which language is spoken.
pub const AUTO: &str = "auto";

pub fn name(code: &str) -> Option<&'static str> {
    ALL.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// Whether Dictation in `code` needs the Whisper download.
pub fn needs_whisper(code: &str) -> bool {
    !PARAKEET.contains(&code)
}

/// Which model Dictation uses, and in which language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engine {
    Parakeet,
    /// Whisper set to one language, or to "" so it tells which.
    Whisper(String),
    /// Auto-detect among Parakeet's and Whisper's languages: Parakeet starts, and language ID
    /// on the first seconds decides (`detected`). Holds the user's languages.
    Detect(Vec<String>),
}

/// The engine for the Dictation language `chosen` among the user's `languages`: Parakeet for
/// its 25, Whisper for the rest. Auto-detect stays with Parakeet while every language is one of
/// Parakeet's, which tells them apart itself, and with Whisper while none is; a mix detects.
pub fn engine(chosen: &str, languages: &[String]) -> Engine {
    if chosen == AUTO {
        let whisper = languages.iter().filter(|l| needs_whisper(l)).count();
        return match whisper {
            0 => Engine::Parakeet,
            n if n == languages.len() => Engine::Whisper(String::new()),
            _ => Engine::Detect(languages.to_vec()),
        };
    }
    if needs_whisper(chosen) {
        Engine::Whisper(chosen.to_owned())
    } else {
        Engine::Parakeet
    }
}

/// Auto-detect's choice once language ID has heard `heard`: Parakeet only for one of the
/// user's languages that Parakeet knows. Anything else, a Whisper language or one the user
/// didn't add (language ID names Norwegian Swedish or Danish at times), goes to Whisper, which
/// names the language itself: English taken for Norwegian is then still written in English.
pub fn detected(heard: Option<&str>, languages: &[String]) -> Engine {
    match heard {
        Some(l) if !needs_whisper(l) && languages.iter().any(|x| x == l) => Engine::Parakeet,
        _ => Engine::Whisper(String::new()),
    }
}

/// Keeps known codes once each, English when nothing is left, and a Dictation language that is
/// still one of them (or auto-detect).
pub fn tidy(languages: &[String], chosen: &str) -> (Vec<String>, String) {
    let mut kept: Vec<String> = Vec::new();
    for l in languages {
        if name(l).is_some() && !kept.contains(l) {
            kept.push(l.clone());
        }
    }
    if kept.is_empty() {
        kept.push("en".into());
    }
    let chosen = if chosen == AUTO && kept.len() > 1 || kept.iter().any(|l| l == chosen) {
        chosen.to_owned()
    } else {
        kept[0].clone()
    };
    (kept, chosen)
}

/// Whisper writes film-subtitle credits for silence and noise ("Teksting av Nicolai Winther",
/// "Subtitles by the Amara.org community"), learned from its training data. Such a credit is the
/// whole of a short output; the same words inside a sentence ("en tekst av dette") are dictation.
pub fn subtitle_credit(text: &str) -> bool {
    const CREDITS: &[&str] = &[
        "teksting av",
        "tekst av",
        "undertekster av",
        "subtitles by",
        "subtitled by",
        "untertitel von",
        "untertitel im auftrag",
        "sous-titres réalisés",
        "sous-titrage",
    ];
    let lower = text
        .trim()
        .trim_start_matches(['«', '"', '\'', '(', '['])
        .to_lowercase();
    let short = lower.split_whitespace().count() <= 8;
    short && (CREDITS.iter().any(|c| lower.starts_with(c)) || lower.contains("amara.org"))
}

/// A language as Settings lists it.
#[derive(serde::Serialize)]
pub struct Listed {
    code: &'static str,
    name: &'static str,
    /// Parakeet knows it: no download.
    built_in: bool,
}

#[tauri::command]
pub fn language_list() -> Vec<Listed> {
    ALL.iter()
        .map(|&(code, name)| Listed {
            code,
            name,
            built_in: !needs_whisper(code),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn every_parakeet_language_is_a_whisper_language() {
        assert_eq!(ALL.len(), 100);
        for code in PARAKEET {
            assert!(name(code).is_some(), "{code}");
        }
        assert_eq!(name("no"), Some("Norwegian"));
    }

    #[test]
    fn parakeet_where_it_can_whisper_where_it_must() {
        let en_no = langs(&["en", "no"]);
        assert_eq!(engine("en", &en_no), Engine::Parakeet);
        assert_eq!(engine("no", &en_no), Engine::Whisper("no".into()));
        assert_eq!(engine(AUTO, &en_no), Engine::Detect(en_no.clone()));
        assert_eq!(engine(AUTO, &langs(&["en", "de", "sv"])), Engine::Parakeet);
        assert_eq!(engine(AUTO, &langs(&["no", "ja"])), Engine::Whisper(String::new()));
    }

    #[test]
    fn auto_detect_trusts_parakeet_only_with_a_listed_language() {
        let en_no = langs(&["en", "no"]);
        assert_eq!(detected(Some("en"), &en_no), Engine::Parakeet);
        assert_eq!(detected(Some("no"), &en_no), Engine::Whisper(String::new()));
        assert_eq!(detected(Some("nn"), &en_no), Engine::Whisper(String::new()));
        // Norwegian heard as Swedish, a Parakeet language the user didn't add.
        assert_eq!(detected(Some("sv"), &en_no), Engine::Whisper(String::new()));
        assert_eq!(detected(None, &en_no), Engine::Whisper(String::new()));
    }

    #[test]
    fn tidy_keeps_a_valid_choice() {
        assert_eq!(
            tidy(&langs(&["en", "no", "en", "xx"]), "no"),
            (langs(&["en", "no"]), "no".into())
        );
        assert_eq!(tidy(&langs(&["en", "no"]), "de"), (langs(&["en", "no"]), "en".into()));
        assert_eq!(tidy(&langs(&["no"]), AUTO), (langs(&["no"]), "no".into()));
        assert_eq!(tidy(&[], AUTO), (langs(&["en"]), "en".into()));
        assert_eq!(tidy(&langs(&["en", "no"]), AUTO).1, AUTO);
    }

    #[test]
    fn subtitle_credits_are_not_dictation() {
        assert!(subtitle_credit("Teksting av Nicolai Winther"));
        assert!(subtitle_credit("Subtitles by the Amara.org community"));
        assert!(!subtitle_credit("Thank you."));
        assert!(!subtitle_credit("Vi må huske å bestille billetter til Bergen."));
        assert!(!subtitle_credit("Kan du lage en tekst av dette notatet?"));
        assert!(!subtitle_credit(
            "Tekst av dette notatet skal sendes til hele avdelingen i morgen tidlig før møtet."
        ));
    }
}
