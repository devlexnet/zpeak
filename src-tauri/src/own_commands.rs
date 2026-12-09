//! The user's own Commands: a phrase said after the Wake Word ("Zpeak, standup") that opens a
//! link, an app or a file, runs a Shortcut, or types a snippet. Matched before the Decision
//! Model, so they work without it and always win over a guess.

use serde::{Deserialize, Serialize};

/// What an own Command does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum Does {
    Link(String),
    App(String),
    File(String),
    Shortcut(String),
    /// Types this text where the cursor is.
    Type(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnCommand {
    pub phrase: String,
    pub does: Does,
    /// Ask before doing it, like the built-in Commands. Off: it runs straight away.
    #[serde(default = "yes")]
    pub ask: bool,
}

fn yes() -> bool {
    true
}

/// Lowercase letters and digits only, so "Stand-up." matches "standup".
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The own Command `instruction` names: the whole Instruction is its phrase, give or take
/// politeness ("please", "can you", "run") and punctuation.
pub fn find<'a>(instruction: &str, commands: &'a [OwnCommand]) -> Option<&'a OwnCommand> {
    let said = squash(instruction);
    let target = squash(&crate::command::target_words(instruction));
    let bare = squash(
        crate::command::target_words(instruction)
            .split_whitespace()
            .skip_while(|w| ["run", "do", "open", "start", "type", "the"].contains(&w.to_lowercase().as_str()))
            .collect::<Vec<_>>()
            .join(" ")
            .as_str(),
    );
    commands.iter().find(|c| {
        let phrase = squash(&c.phrase);
        !phrase.is_empty() && (phrase == said || phrase == target || phrase == bare)
    })
}

/// Cleans a list from Settings: trimmed, no empty phrases or targets, the first of a phrase wins.
pub fn tidy(commands: Vec<OwnCommand>) -> Result<Vec<OwnCommand>, String> {
    let mut out: Vec<OwnCommand> = Vec::new();
    for mut c in commands {
        c.phrase = c.phrase.split_whitespace().collect::<Vec<_>>().join(" ");
        let target = match &mut c.does {
            Does::Link(t) | Does::App(t) | Does::File(t) | Does::Shortcut(t) => {
                *t = t.trim().to_owned();
                t.clone()
            }
            // A snippet keeps its own spacing and line breaks.
            Does::Type(t) => t.clone(),
        };
        if squash(&c.phrase).is_empty() || target.trim().is_empty() {
            continue;
        }
        if let Does::Link(url) = &mut c.does {
            if !url.contains("://") {
                *url = format!("https://{url}");
            }
        }
        if out.iter().any(|o| squash(&o.phrase) == squash(&c.phrase)) {
            return Err(format!("\"{}\" is already a Command", c.phrase));
        }
        out.push(c);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(phrase: &str, does: Does) -> OwnCommand {
        OwnCommand {
            phrase: phrase.into(),
            does,
            ask: true,
        }
    }

    #[test]
    fn the_phrase_said_after_the_wake_word_finds_its_command() {
        let list = vec![
            cmd("standup", Does::Link("https://meet.example.com/standup".into())),
            cmd("sign off", Does::Type("Best,\nAlex".into())),
        ];
        assert_eq!(find("standup", &list), Some(&list[0]));
        assert_eq!(find("Stand-up.", &list), Some(&list[0]));
        assert_eq!(find("please run standup", &list), Some(&list[0]));
        assert_eq!(find("can you do the standup", &list), Some(&list[0]));
        assert_eq!(find("Sign off", &list), Some(&list[1]));
    }

    #[test]
    fn a_longer_instruction_is_not_an_own_command() {
        let list = vec![cmd("standup", Does::Link("https://x".into()))];
        assert_eq!(find("open the standup notes in Safari", &list), None);
        assert_eq!(find("open Safari", &list), None);
    }

    #[test]
    fn tidy_fills_in_https_and_refuses_a_repeated_phrase() {
        let tidied = tidy(vec![
            cmd("  standup ", Does::Link(" meet.example.com ".into())),
            cmd("empty", Does::App("  ".into())),
        ])
        .unwrap();
        assert_eq!(
            tidied,
            vec![cmd("standup", Does::Link("https://meet.example.com".into()))]
        );
        assert!(tidy(vec![
            cmd("Standup", Does::App("Zoom".into())),
            cmd("stand up", Does::App("Meet".into()))
        ])
        .is_err());
    }

    #[test]
    fn settings_store_a_command_as_kind_and_target() {
        let json = serde_json::to_string(&cmd("notes", Does::App("Notes".into()))).unwrap();
        assert_eq!(
            json,
            r#"{"phrase":"notes","does":{"kind":"app","target":"Notes"},"ask":true}"#
        );
    }
}
