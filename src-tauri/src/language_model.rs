//! The Language Model (ADR 0007): Qwen3-4B-Instruct-2507 through llama.cpp, in process.
//!
//! It writes Better summaries; Explain and Cleanup's model pass come later. Text streams out as
//! it is generated, so Read Aloud speaks the first sentence while the rest is written. Errors
//! never quote the prompt, so they are safe to log.

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;

use crate::summarize::{relevant, tidy, Length, SentenceStream};

/// The Language Model's folder, as `models::locate` finds it.
pub const LANGUAGE_DIR: &str = "qwen3-4b-instruct-2507-q4km";
/// The model file inside it.
pub const MODEL_FILE: &str = "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";

/// Room for the prompt and the answer.
const CONTEXT: u32 = 4096;
/// Prompt tokens decoded per batch; the stop flag is checked between batches, so pressing again
/// stops a long prompt within about 0.2 s (512 took up to 0.75 s, at no gain in speed).
const BATCH: usize = 256;
/// Sentences of the Selection sent to the model, then fewer if that is too long.
const SENTENCES: [usize; 2] = [60, 30];
/// The most tokens a summary may take; three short sentences use about 60.
const ANSWER_TOKENS: usize = 220;

/// The prompt ADR 0007 measured, with the sentence count filled in.
fn summarize_prompt(sentences: usize) -> String {
    let count = match sentences {
        3 => "three".to_owned(),
        6 => "six".to_owned(),
        n => n.to_string(),
    };
    format!(
        "You summarize text so that it can be read aloud. Write {count} plain sentences, each under 20 words, \
         in the same language as the text: what it is about, then its main points. Say only what the text \
         says. Never mention \"the text\" or \"this article\". No headings, lists, Markdown or preamble."
    )
}

/// Explain's prompt: what the Selection is or means, whatever kind of text it is.
const EXPLAIN: &str = "You explain things so that the explanation can be read aloud. Say briefly what the text is \
or means: for a word or name, what it is; for a sentence or passage, what it means; for code or a command, what it \
does. Write at most three plain sentences, each under 20 words. Only say what you are sure of, and add nothing the \
text does not call for, such as advice. If you do not recognize a word or name, say only that you don't know it. \
Never mention \"the text\". No headings, lists, Markdown or preamble.";
/// A Selection up to this long goes to Explain as written; a longer one is trimmed like
/// Summarize's. About 1,500 tokens.
const EXPLAIN_AS_WRITTEN: usize = 6000;

/// What the Language Model is asked to do with a Selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    Summarize(Length),
    Explain,
}

impl Task {
    /// The most sentences spoken.
    pub(crate) fn most(self) -> usize {
        match self {
            Task::Summarize(length) => length.better_sentences(),
            Task::Explain => 3,
        }
    }

    pub(crate) fn system(self) -> String {
        match self {
            Task::Summarize(length) => summarize_prompt(length.better_sentences()),
            Task::Explain => EXPLAIN.to_owned(),
        }
    }

    /// What the model reads: Summarize gets the key sentences; Explain gets a short Selection
    /// as written (a word, a name or code has no sentences to pick) and trims a long one.
    pub(crate) fn input(self, text: &str, limit: usize) -> String {
        let text = text.trim();
        match self {
            Task::Explain if text.chars().count() <= EXPLAIN_AS_WRITTEN => text.to_owned(),
            _ => relevant(text, limit).0,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The prompt does not fit the context.
    TooLong,
    /// Stopped by the user.
    Stopped,
    Other(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::TooLong => write!(f, "the prompt is longer than the Language Model takes"),
            Failure::Stopped => write!(f, "stopped"),
            Failure::Other(e) => write!(f, "{e}"),
        }
    }
}

fn other(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::Other(format!("{what}: {e}"))
}

/// llama.cpp's backend may be started once per process.
fn backend() -> Result<&'static LlamaBackend, Failure> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    let backend = BACKEND.get_or_init(|| {
        let mut backend = LlamaBackend::init().map_err(|e| e.to_string())?;
        // llama.cpp logs every layer it loads; Zpeak's log keeps only its own timing lines.
        backend.void_logs();
        Ok(backend)
    });
    backend.as_ref().map_err(|e| Failure::Other(e.clone()))
}

pub struct LanguageModel {
    model: LlamaModel,
}

impl LanguageModel {
    pub fn load(file: &Path) -> Result<Self, String> {
        let params = LlamaModelParams::default().with_n_gpu_layers(1000);
        let backend = backend().map_err(|e| e.to_string())?;
        let model = LlamaModel::load_from_file(backend, file, &params)
            .map_err(|e| format!("could not load the Language Model: {e}"))?;
        Ok(Self { model })
    }

    /// Better Summarize or Explain: the model reads the Selection (see `Task::input`), and each
    /// finished, tidied sentence of its answer goes to `on_sentence` as soon as the next one
    /// starts. Returns how many sentences were handed on. `stop` cancels, also while the prompt
    /// is read.
    pub fn answer(
        &self,
        task: Task,
        text: &str,
        stop: &AtomicBool,
        mut on_sentence: impl FnMut(String),
    ) -> Result<usize, Failure> {
        let most = task.most();
        let system = task.system();
        for (attempt, limit) in SENTENCES.into_iter().enumerate() {
            let prose = task.input(text, limit);
            if prose.is_empty() {
                return Ok(0);
            }
            let mut stream = SentenceStream::default();
            let mut spoken = 0;
            let mut hand_on = |sentence: String, spoken: &mut usize| {
                if *spoken < most {
                    if let Some(s) = tidy(&sentence) {
                        on_sentence(s);
                        *spoken += 1;
                    }
                }
            };
            let result = self.generate(&system, &prose, ANSWER_TOKENS, stop, |piece| {
                for sentence in stream.push(piece) {
                    hand_on(sentence, &mut spoken);
                }
                spoken < most
            });
            match result {
                Err(Failure::TooLong) if attempt + 1 < SENTENCES.len() => continue,
                Err(e) => return Err(e),
                Ok(_) => {
                    if let Some(last) = stream.finish() {
                        hand_on(last, &mut spoken);
                    }
                    return Ok(spoken);
                }
            }
        }
        Err(Failure::TooLong)
    }

    /// Answers `user` under the `system` prompt with greedy decoding, handing each piece of text
    /// to `on_text` as it is written; `on_text` returns false to stop. Returns the whole answer.
    pub fn generate(
        &self,
        system: &str,
        user: &str,
        max_tokens: usize,
        stop: &AtomicBool,
        mut on_text: impl FnMut(&str) -> bool,
    ) -> Result<String, Failure> {
        let template = self.model.chat_template(None).map_err(|e| other("chat template", e))?;
        let message = |role: &str, content: &str| {
            LlamaChatMessage::new(role.into(), content.into())
                .map_err(|_| Failure::Other("the text holds a NUL character".into()))
        };
        let chat = [message("system", system)?, message("user", user)?];
        let prompt = self
            .model
            .apply_chat_template(&template, &chat, true)
            .map_err(|e| other("chat template", e))?;
        let tokens = self.model.vocab().tokenize(prompt.as_bytes(), false, true);
        if tokens.is_empty() || tokens.len() + max_tokens > CONTEXT as usize {
            return Err(Failure::TooLong);
        }

        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(BATCH as u32);
        let mut ctx = self
            .model
            .new_context(backend()?, params)
            .map_err(|e| other("could not start the Language Model", e))?;

        let mut batch = LlamaBatch::new(BATCH, 1);
        let last = tokens.len() - 1;
        for (start, chunk) in tokens.chunks(BATCH).enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err(Failure::Stopped);
            }
            batch.clear();
            for (k, &token) in chunk.iter().enumerate() {
                let i = start * BATCH + k;
                batch
                    .add(token, i as i32, &[0], i == last)
                    .map_err(|e| other("batch", e))?;
            }
            ctx.decode(&mut batch).map_err(|e| other("decode", e))?;
        }

        let mut sampler = LlamaSampler::greedy();
        let (mut answer, mut pending) = (String::new(), Vec::new());
        for position in (tokens.len() as i32..).take(max_tokens) {
            if stop.load(Ordering::Relaxed) {
                return Err(Failure::Stopped);
            }
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            sampler.accept(token);
            if self.model.vocab().is_eog(token) {
                break;
            }
            // A piece can end inside a multi-byte character; hold the rest until it is whole.
            pending.extend(self.model.vocab().token_to_piece(token, false, None));
            let whole = match std::str::from_utf8(&pending) {
                Ok(s) => s.len(),
                Err(e) => e.valid_up_to(),
            };
            if whole > 0 {
                let text = String::from_utf8(pending.drain(..whole).collect()).unwrap();
                answer.push_str(&text);
                if !on_text(&text) {
                    break;
                }
            }
            batch.clear();
            batch.add(token, position, &[0], true).map_err(|e| other("batch", e))?;
            ctx.decode(&mut batch).map_err(|e| other("decode", e))?;
        }
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_names_the_sentence_count() {
        assert!(summarize_prompt(3).contains("Write three plain sentences"));
        assert!(summarize_prompt(6).contains("Write six plain sentences"));
    }

    #[test]
    fn explain_reads_a_word_or_code_as_written() {
        assert_eq!(Task::Explain.input("  Kubernetes ", 60), "Kubernetes");
        assert_eq!(Task::Explain.input("ls -la | grep x", 60), "ls -la | grep x");
        // A word alone has no sentences for Summarize's trimming to keep.
        assert_eq!(Task::Summarize(Length::Short).input("Kubernetes", 60), "");
        let long = "Bees make honey in hives. ".repeat(400);
        assert!(Task::Explain.input(&long, 60).len() < long.len());
    }
}
