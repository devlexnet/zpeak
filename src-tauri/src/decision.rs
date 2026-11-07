//! The Decision Model (ADR 0006): Laya on ModernBERT-base picks what an Instruction asks for,
//! first the group (open, run, system, …), then the operation inside it.
//!
//! The questions, options and hint wording must match training exactly
//! (`tools/decision/schema.json`, `gen.py`'s `hint`), or confidence means nothing.

use std::path::Path;

use laya::{Answer, LayaEngine, LayaOptions, Question, QuestionSet};
use serde_json::Value;

pub const DECISION_DIR: &str = "zpeak-decision-v1";

const SCHEMA: &str = include_str!("../../tools/decision/schema.json");
const GROUP_QUESTION: &str = "Which kind of instruction is this for the computer?";
const OPERATION_QUESTION: &str = "Which operation does the user want?";
/// Groups below this probability are not worth a second question.
const CONSIDER: f64 = 0.05;

pub struct DecisionModel {
    engine: LayaEngine,
    groups: QuestionSet,
    operations: Vec<(String, QuestionSet)>,
}

/// One operation the Instruction may mean, with how likely it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    pub group: String,
    pub operation: String,
    pub probability: f64,
}

/// The ranked guesses, and the calibrated confidence in the first one: the lower of the
/// group's and the operation's, as measured in the spike.
#[derive(Debug)]
pub struct Decision {
    pub guesses: Vec<Guess>,
    pub confidence: f64,
}

fn choice(question: &str, options: &Value) -> Result<QuestionSet, String> {
    let options = options
        .as_object()
        .ok_or("schema options must be an object")?
        .iter()
        .map(|(label, description)| (label.clone(), description.clone()));
    let question = Question::choice(question, options).map_err(|e| e.to_string())?;
    QuestionSet::new().with("q", question).map_err(|e| e.to_string())
}

/// The chosen label's calibrated confidence and every label's probability.
fn ask(engine: &LayaEngine, text: &str, questions: &QuestionSet) -> Result<(f64, Vec<(String, f64)>), String> {
    let result = engine.predict(text, questions).map_err(|e| e.to_string())?;
    let answer = result.get("q").ok_or("no answer")?;
    let Answer::Choice(c) = answer else {
        return Err("not a choice answer".into());
    };
    let mut probabilities: Vec<_> = c.probabilities.iter().map(|(k, v)| (k.clone(), *v)).collect();
    probabilities.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok((answer.answer_confidence(), probabilities))
}

impl DecisionModel {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let schema: Value = serde_json::from_str(SCHEMA).map_err(|e| e.to_string())?;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as u32;
        let engine = LayaEngine::create(LayaOptions {
            model_directory: Some(dir.to_path_buf()),
            intra_op_threads: Some(threads),
            ..Default::default()
        })
        .map_err(|e| format!("Decision Model failed to load: {e}"))?;
        let operations = schema["operations"]
            .as_object()
            .ok_or("schema has no operations")?
            .iter()
            .map(|(group, ops)| Ok((group.clone(), choice(OPERATION_QUESTION, ops)?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            engine,
            groups: choice(GROUP_QUESTION, &schema["groups"])?,
            operations,
        })
    }

    /// `text` is the Instruction after the Wake Word, already hinted.
    pub fn decide(&self, text: &str) -> Result<Decision, String> {
        let (group_confidence, groups) = ask(&self.engine, text, &self.groups)?;
        let mut guesses = Vec::new();
        let mut confidence = group_confidence;
        for (rank, (group, p)) in groups.iter().enumerate() {
            if rank > 0 && *p < CONSIDER {
                break;
            }
            match self.operations.iter().find(|(g, _)| g == group) {
                Some((_, questions)) => {
                    let (op_confidence, ops) = ask(&self.engine, text, questions)?;
                    if rank == 0 {
                        confidence = confidence.min(op_confidence);
                    }
                    guesses.extend(ops.into_iter().map(|(operation, q)| Guess {
                        group: group.clone(),
                        operation,
                        probability: p * q,
                    }));
                }
                // A group with one operation is named after it in the schema.
                None => guesses.push(Guess {
                    group: group.clone(),
                    operation: single_operation(group).into(),
                    probability: *p,
                }),
            }
        }
        guesses.sort_by(|a, b| b.probability.total_cmp(&a.probability));
        Ok(Decision { guesses, confidence })
    }
}

/// The operation of a group that has only one.
pub fn single_operation(group: &str) -> &str {
    match group {
        "run" => "run_shortcut",
        "browser" => "new_tab",
        "mail" => "mail_new",
        other => other,
    }
}

/// What Zpeak knows that the words alone don't say: which names are installed apps or the
/// user's Shortcuts. Longest names first; a name inside one already found is skipped.
pub fn hint(text: &str, apps: &[String], shortcuts: &[String]) -> String {
    let mut known: Vec<(&str, &str)> = apps
        .iter()
        .map(|a| (a.as_str(), "an installed app"))
        .chain(shortcuts.iter().map(|s| (s.as_str(), "one of the user's Shortcuts")))
        .collect();
    known.sort_by_key(|(name, _)| std::cmp::Reverse(name.chars().count()));
    let mut found: Vec<(&str, &str)> = Vec::new();
    for (name, kind) in known {
        let inside = found
            .iter()
            .any(|(f, _)| f.to_lowercase().contains(&name.to_lowercase()));
        if !inside && find_word(text, name).is_some() {
            found.push((name, kind));
        }
    }
    if found.is_empty() {
        return text.to_string();
    }
    let parts: Vec<String> = found.iter().map(|(n, k)| format!("{n} is {k}")).collect();
    format!("{text} ({})", parts.join("; "))
}

/// Where `name` occurs in `text` as whole words, ignoring case, like the regex `\bname\b`.
pub fn find_word(text: &str, name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let (hay, needle) = (text.to_lowercase(), name.to_lowercase());
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut from = 0;
    while let Some(i) = hay[from..].find(&needle).map(|i| i + from) {
        let end = i + needle.len();
        // `\b` holds where a word character meets a non-word one, at either end.
        let starts = word(hay[..i].chars().next_back()) != word(needle.chars().next());
        let ends = word(hay[end..].chars().next()) != word(needle.chars().next_back());
        if starts && ends {
            return Some(i);
        }
        from = i + needle.chars().next().map_or(1, char::len_utf8);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn hint_matches_training_format() {
        let apps = s(&["Activity Monitor", "Notes", "Arc"]);
        let shortcuts = s(&["Leave Work"]);
        assert_eq!(
            hint("open Activity Monitor and run Leave Work", &apps, &shortcuts),
            "open Activity Monitor and run Leave Work (Activity Monitor is an installed app; \
             Leave Work is one of the user's Shortcuts)"
        );
        assert_eq!(hint("search the web", &apps, &shortcuts), "search the web");
        assert_eq!(
            hint("open notes", &apps, &shortcuts),
            "open notes (Notes is an installed app)"
        );
    }

    #[test]
    fn a_name_inside_a_longer_one_is_skipped() {
        let apps = s(&["Microsoft Word", "Word"]);
        assert_eq!(
            hint("open Microsoft Word", &apps, &[]),
            "open Microsoft Word (Microsoft Word is an installed app)"
        );
    }

    #[test]
    fn words_match_whole() {
        assert_eq!(find_word("open Safari please", "safari"), Some(5));
        assert_eq!(find_word("research it", "search"), None);
        assert_eq!(find_word("open Arc.", "Arc"), Some(5));
        // As in Python, `\b` never holds between "+" and a space, so this does not match.
        assert_eq!(find_word("start C++ now", "C++"), None);
    }

    #[test]
    fn every_group_without_operations_has_one() {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let single: Vec<&str> = schema["groups"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|g| schema["operations"].get(g.as_str()).is_none())
            .map(|g| single_operation(g))
            .collect();
        assert_eq!(single, ["run_shortcut", "new_tab", "mail_new", "translate", "none"]);
    }
}
