//! The Language Model (ADR 0007): Qwen3-4B-Instruct-2507 through llama.cpp, in process.
//!
//! It writes Better summaries; Explain and Cleanup's model pass come later. Text streams out as
//! it is generated, so Read Aloud can speak the first sentence while the rest is written.

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;

/// The model file, inside the Language Model's folder.
pub const MODEL_FILE: &str = "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";

/// Room for the prompt (Better Summarize sends at most about 2,600 tokens) and the answer.
const CONTEXT: u32 = 4096;
/// Prompt tokens decoded per batch.
const BATCH: usize = 512;

/// The prompt that ADR 0007 measured: short sentences that read well aloud.
pub const SUMMARIZE: &str = "You summarize text so that it can be read aloud. Write three plain sentences, \
each under 20 words, in the same language as the text: what it is about, then its main points. Say only \
what the text says. Never mention \"the text\" or \"this article\". No headings, lists, Markdown or preamble.";

/// llama.cpp's backend may be started once per process.
fn backend() -> Result<&'static LlamaBackend, String> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    let backend = BACKEND.get_or_init(|| {
        let mut backend = LlamaBackend::init().map_err(|e| e.to_string())?;
        // llama.cpp logs every layer it loads; Zpeak's log keeps only its own timing lines.
        backend.void_logs();
        Ok(backend)
    });
    backend.as_ref().map_err(Clone::clone)
}

pub struct LanguageModel {
    model: LlamaModel,
}

impl LanguageModel {
    pub fn load(file: &Path) -> Result<Self, String> {
        let params = LlamaModelParams::default().with_n_gpu_layers(1000);
        let model = LlamaModel::load_from_file(backend()?, file, &params)
            .map_err(|e| format!("could not load the Language Model: {e}"))?;
        Ok(Self { model })
    }

    /// Answers `user` under the `system` prompt with greedy decoding, handing each piece of text
    /// to `on_text` as it is written; `on_text` returns false to stop. Returns the whole answer.
    pub fn generate(
        &self,
        system: &str,
        user: &str,
        max_tokens: usize,
        mut on_text: impl FnMut(&str) -> bool,
    ) -> Result<String, String> {
        let template = self.model.chat_template(None).map_err(|e| e.to_string())?;
        let chat = [
            LlamaChatMessage::new("system".into(), system.into()).map_err(|e| e.to_string())?,
            LlamaChatMessage::new("user".into(), user.into()).map_err(|e| e.to_string())?,
        ];
        let prompt = self
            .model
            .apply_chat_template(&template, &chat, true)
            .map_err(|e| e.to_string())?;
        let tokens = self.model.vocab().tokenize(prompt.as_bytes(), false, true);
        if tokens.len() + max_tokens > CONTEXT as usize {
            return Err(format!(
                "{} prompt tokens is more than the Language Model takes",
                tokens.len()
            ));
        }

        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(BATCH as u32);
        let mut ctx = self
            .model
            .new_context(backend()?, params)
            .map_err(|e| format!("could not start the Language Model: {e}"))?;

        let mut batch = LlamaBatch::new(BATCH, 1);
        let last = tokens.len() - 1;
        for (start, chunk) in tokens.chunks(BATCH).enumerate() {
            batch.clear();
            for (k, &token) in chunk.iter().enumerate() {
                let i = start * BATCH + k;
                batch.add(token, i as i32, &[0], i == last).map_err(|e| e.to_string())?;
            }
            ctx.decode(&mut batch).map_err(|e| e.to_string())?;
        }

        let mut sampler = LlamaSampler::greedy();
        let (mut answer, mut pending) = (String::new(), Vec::new());
        for position in (tokens.len() as i32..).take(max_tokens) {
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
            batch.add(token, position, &[0], true).map_err(|e| e.to_string())?;
            ctx.decode(&mut batch).map_err(|e| e.to_string())?;
        }
        Ok(answer)
    }
}
