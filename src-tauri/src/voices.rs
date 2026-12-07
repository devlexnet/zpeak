//! The Voices the bundled Kokoro model really has (SPEC: Voices).
//!
//! sherpa-onnx only reports how many speakers there are, so the names are read
//! from the model file's own metadata (`speaker_names`), without loading it.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use std::sync::OnceLock;

use serde::Serialize;
use tauri::AppHandle;

use crate::models;
use crate::translate::Language;
use crate::voice::KOKORO_DIR;

pub const DEFAULT: &str = "af_heart";
/// The male Voice offered on the Console's panel.
const PANEL_MALE: &str = "am_michael";
/// Kokoro's own quality grades (its VOICES.md), best first. Names missing here
/// sort last, so a newer model's Voices still appear.
const GRADED: &[&str] = &[
    "af_heart",
    "af_bella",
    "af_nicole",
    "af_aoede",
    "af_kore",
    "af_sarah",
    "af_nova",
    "af_alloy",
    "af_sky",
    "af_jessica",
    "af_river",
    "am_michael",
    "am_fenrir",
    "am_puck",
    "am_echo",
    "am_eric",
    "am_liam",
    "am_onyx",
    "am_adam",
    "bf_emma",
    "bf_isabella",
    "bf_alice",
    "bf_lily",
    "bm_george",
    "bm_fable",
    "bm_lewis",
    "bm_daniel",
];
/// A seasonal novelty Voice, not one for reading.
const LEFT_OUT: &[&str] = &["am_santa"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VoiceInfo {
    /// Kokoro's name, stored in the settings but never shown.
    pub name: String,
    /// What the user sees, e.g. "English (American) Male 2".
    pub label: String,
    /// Kokoro's speaker id.
    pub id: i32,
    /// Offered on the Console's panel, not only in Settings.
    pub panel: bool,
}

/// Every speaker name in the bundled model, in speaker id order.
fn names(app: &AppHandle) -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let names = models::locate(app, KOKORO_DIR)
            .map(|root| root.join(KOKORO_DIR).join("model.onnx"))
            .ok_or_else(|| "Kokoro model not found".to_string())
            .and_then(|path| speaker_names(&path));
        names.unwrap_or_else(|err| {
            log::error!("Voices: {err}");
            Vec::new()
        })
    })
}

/// Every English Voice in the model, American then British, best first per gender.
pub fn list(app: &AppHandle) -> &'static [VoiceInfo] {
    static VOICES: OnceLock<Vec<VoiceInfo>> = OnceLock::new();
    VOICES.get_or_init(|| english(names(app)))
}

/// The Voice for `language` that matches the English Voice `name` in gender, for the
/// languages Zpeak speaks by rules (ADR 0008); None for English and the languages it can't speak.
pub fn spoken_id(app: &AppHandle, language: Language, name: &str) -> Option<i32> {
    // Kokoro's names: language letter, then f or m.
    let male = name.as_bytes().get(1) == Some(&b'm');
    let wanted = match language {
        Language::Es if male => "em_alex",
        Language::Es => "ef_dora",
        Language::Pt if male => "pm_alex",
        Language::Pt => "pf_dora",
        // Kokoro has one French Voice.
        Language::Fr => "ff_siwis",
        Language::It if male => "im_nicola",
        Language::It => "if_sara",
        Language::En => return None,
    };
    names(app).iter().position(|n| n == wanted).map(|i| i as i32)
}

/// The speaker id for `name`, falling back to the default Voice.
pub fn id(app: &AppHandle, name: &str) -> i32 {
    let voices = list(app);
    voices
        .iter()
        .find(|v| v.name == name)
        .or_else(|| voices.iter().find(|v| v.name == DEFAULT))
        .map_or(0, |v| v.id)
}

fn english(names: &[String]) -> Vec<VoiceInfo> {
    let mut voices = Vec::new();
    for (prefix, accent, gender) in [
        ("af_", "American", "Female"),
        ("am_", "American", "Male"),
        ("bf_", "British", "Female"),
        ("bm_", "British", "Male"),
    ] {
        let mut group: Vec<(usize, &String)> = names
            .iter()
            .enumerate()
            .filter(|(_, n)| n.starts_with(prefix) && !LEFT_OUT.contains(&n.as_str()))
            .collect();
        group.sort_by_key(|(_, n)| GRADED.iter().position(|g| g == n).unwrap_or(usize::MAX));
        for (rank, (id, name)) in group.into_iter().enumerate() {
            voices.push(VoiceInfo {
                name: name.clone(),
                label: format!("English ({accent}) {gender} {}", rank + 1),
                id: id as i32,
                panel: name == DEFAULT || name == PANEL_MALE,
            });
        }
    }
    voices
}

/// Reads `speaker_names` from an ONNX file's metadata. The model is a protobuf
/// `ModelProto`; its huge graph is skipped with a seek.
fn speaker_names(path: &Path) -> Result<Vec<String>, String> {
    let mut file = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let len = file.get_ref().metadata().map_err(|e| e.to_string())?.len();
    while file.stream_position().map_err(|e| e.to_string())? < len {
        let key = varint(&mut file)?;
        let (field, wire) = (key >> 3, key & 7);
        match wire {
            0 => {
                varint(&mut file)?;
            }
            1 => skip(&mut file, 8)?,
            5 => skip(&mut file, 4)?,
            2 => {
                let size = varint(&mut file)?;
                // Field 14: metadata_props, a StringStringEntryProto (key 1, value 2).
                if field == 14 {
                    let mut entry = vec![0; size as usize];
                    file.read_exact(&mut entry).map_err(|e| e.to_string())?;
                    if let Some(("speaker_names", value)) = entry_strings(&entry) {
                        return Ok(value.split(',').map(|n| n.trim().to_owned()).collect());
                    }
                } else {
                    skip(&mut file, size as i64)?;
                }
            }
            _ => return Err(format!("unexpected protobuf wire type {wire}")),
        }
    }
    Err("the model has no speaker_names".into())
}

fn entry_strings(entry: &[u8]) -> Option<(&str, &str)> {
    let mut reader = entry;
    let (mut key, mut value) = (None, None);
    while !reader.is_empty() {
        let tag = varint(&mut reader).ok()?;
        let size = varint(&mut reader).ok()? as usize;
        let (bytes, rest) = reader.split_at_checked(size)?;
        let text = std::str::from_utf8(bytes).ok()?;
        match tag >> 3 {
            1 => key = Some(text),
            2 => value = Some(text),
            _ => {}
        }
        reader = rest;
    }
    Some((key?, value?))
}

fn varint(r: &mut impl Read) -> Result<u64, String> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let mut byte = [0];
        r.read_exact(&mut byte).map_err(|e| e.to_string())?;
        value |= u64::from(byte[0] & 0x7f) << shift;
        if byte[0] & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err("bad varint".into())
}

fn skip(file: &mut BufReader<File>, n: i64) -> Result<(), String> {
    file.seek_relative(n).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn voices(app: AppHandle) -> Vec<VoiceInfo> {
    list(&app).to_vec()
}

/// One language's Voices, for the Console's Voices view.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub language: String,
    /// What the user can choose, or why not.
    pub note: String,
    /// The sample sentence, in the language.
    pub sample: String,
    /// The user picks one of these as their Voice; the others follow the chosen Voice's gender.
    pub choosable: bool,
    pub voices: Vec<VoiceInfo>,
}

/// Every Voice Zpeak speaks with, by language. All come with Zpeak in the one Kokoro model.
#[tauri::command]
pub fn voice_catalog(app: AppHandle) -> Vec<Group> {
    catalog(names(&app), list(&app))
}

fn catalog(names: &[String], english: &[VoiceInfo]) -> Vec<Group> {
    let accent = |label: &str| english.iter().filter(|v| v.label.contains(label)).cloned().collect();
    let pair = |language: &str, female: &str, male: &str| -> Vec<VoiceInfo> {
        [(female, "Female"), (male, "Male")]
            .into_iter()
            .filter_map(|(name, gender)| {
                let id = names.iter().position(|n| n == name)?;
                Some(VoiceInfo {
                    name: name.into(),
                    label: format!("{language} {gender}"),
                    id: id as i32,
                    panel: false,
                })
            })
            .collect()
    };
    let follows = "Read Aloud picks the one that matches your English Voice: female or male.";
    vec![
        Group {
            language: "English (American)".into(),
            note: "Choose one as your Voice.".into(),
            sample: "Hi, I'm Zpeak. Mark text in any app and I'll read it to you.".into(),
            choosable: true,
            voices: accent("(American)"),
        },
        Group {
            language: "English (British)".into(),
            note: "Choose one as your Voice; English is then read with British pronunciation.".into(),
            sample: "Hello, I'm Zpeak. Mark some text in any app and I'll read it to you.".into(),
            choosable: true,
            voices: accent("(British)"),
        },
        Group {
            language: "Spanish".into(),
            note: format!("For Spanish text and translations. {follows}"),
            sample: "Hola, soy Zpeak. Marca un texto en cualquier aplicación y te lo leo.".into(),
            choosable: false,
            voices: pair("Spanish", "ef_dora", "em_alex"),
        },
        Group {
            language: "French".into(),
            note: "For French text and translations. Kokoro has one French Voice, female.".into(),
            sample: "Bonjour, je suis Zpeak. Sélectionnez un texte dans une application et je vous le lis.".into(),
            choosable: false,
            voices: pair("French", "ff_siwis", "").into_iter().collect(),
        },
        Group {
            language: "Italian".into(),
            note: format!("For Italian text and translations. {follows}"),
            sample: "Ciao, sono Zpeak. Seleziona un testo in qualsiasi applicazione e te lo leggo.".into(),
            choosable: false,
            voices: pair("Italian", "if_sara", "im_nicola"),
        },
        Group {
            language: "Portuguese (Brazil)".into(),
            note: format!("For Portuguese text and translations. {follows}"),
            sample: "Olá, eu sou o Zpeak. Marque um texto em qualquer aplicativo e eu leio para você.".into(),
            choosable: false,
            voices: pair("Portuguese", "pf_dora", "pm_alex"),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bundled_models_speaker_names() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("models")
            .join(KOKORO_DIR)
            .join("model.onnx");
        if !path.exists() {
            return; // models are fetched separately (scripts/fetch-models.sh)
        }
        let names = speaker_names(&path).unwrap();
        assert_eq!(names.len(), 54);
        assert_eq!(names[3], "af_heart");
        assert_eq!(names[16], "am_michael");
    }

    #[test]
    fn the_catalog_groups_voices_by_language() {
        let names: Vec<String> = ["af_heart", "bm_george", "ef_dora", "em_alex", "pf_dora"]
            .map(String::from)
            .to_vec();
        let groups = catalog(&names, &english(&names));
        let shown: Vec<(&str, Vec<&str>)> = groups
            .iter()
            .map(|g| (g.language.as_str(), g.voices.iter().map(|v| v.label.as_str()).collect()))
            .collect();
        assert_eq!(
            shown,
            [
                ("English (American)", vec!["English (American) Female 1"]),
                ("English (British)", vec!["English (British) Male 1"]),
                ("Spanish", vec!["Spanish Female", "Spanish Male"]),
                ("French", vec![]),
                ("Italian", vec![]),
                // A Voice the model lacks is left out.
                ("Portuguese (Brazil)", vec!["Portuguese Female"]),
            ]
        );
        assert_eq!(groups[2].voices[1].id, 3);
    }

    #[test]
    fn lists_english_voices_by_accent_and_grade_with_two_on_the_panel() {
        let names: Vec<String> = [
            "af_alloy",
            "af_heart",
            "am_adam",
            "am_michael",
            "am_santa",
            "bf_emma",
            "af_new",
        ]
        .map(String::from)
        .to_vec();
        let voices = english(&names);
        let labels: Vec<(&str, &str)> = voices.iter().map(|v| (v.name.as_str(), v.label.as_str())).collect();
        assert_eq!(
            labels,
            [
                ("af_heart", "English (American) Female 1"),
                ("af_alloy", "English (American) Female 2"),
                ("af_new", "English (American) Female 3"),
                ("am_michael", "English (American) Male 1"),
                ("am_adam", "English (American) Male 2"),
                ("bf_emma", "English (British) Female 1"),
            ]
        );
        assert_eq!(voices[0].id, 1);
        let panel: Vec<&str> = voices.iter().filter(|v| v.panel).map(|v| v.name.as_str()).collect();
        assert_eq!(panel, ["af_heart", "am_michael"]);
    }
}
