//! Times Better Summarize through mistral.rs: Rust trims the Selection (summarize::relevant), a
//! local GGUF model writes the summary, streamed. Prints, per text, the time to the first token,
//! to the first whole sentence (when Read Aloud could start speaking), and to the end, plus the
//! load time and peak memory.
//!
//! Run: MISTRALRS_METAL_PRECOMPILE=0 cargo run --release -- ~/zpeak-spike-models Qwen3-4B-Instruct-2507-Q4_K_M.gguf text1.md text2.txt ...

use std::time::Instant;

use anyhow::{Context, Result};
use mistralrs::{
    ChatCompletionChunkResponse, ChunkChoice, Delta, GgufModelBuilder, RequestBuilder, Response,
    TextMessageRole,
};
#[path = "../../../../src-tauri/src/summarize.rs"]
#[allow(dead_code)]
mod summarize;
use summarize::relevant;

/// The most sentences sent to the model; about 1,500 tokens of prose.
const MOST_SENTENCES: usize = 60;

/// The first prompt (llama.py's SYSTEM_V1), which ADR 0007's mistral.rs numbers used.
pub const SYSTEM: &str = "You summarize text so that it can be read aloud. Write about three short, plain \
sentences in the same language as the text, saying what it is about and its main points. No headings, \
lists, Markdown, quotes or preamble: start with the first sentence of the summary.";

fn peak_mb() -> f64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage.ru_maxrss as f64 / 1_048_576.0 // bytes on macOS
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, file, texts @ ..] = args.as_slice() else {
        anyhow::bail!("usage: summarize-llm <model dir> <file.gguf> <text>...");
    };
    let started = Instant::now();
    let model = GgufModelBuilder::new(dir, vec![file]).build().await?;
    println!("loaded {file} in {:.2} s, peak {:.0} MB", started.elapsed().as_secs_f64(), peak_mb());

    // A first, short request warms Metal's kernels, as the app would at load.
    let warm = Instant::now();
    model
        .send_chat_request(RequestBuilder::new().add_message(TextMessageRole::User, "Hi").set_sampler_max_len(4))
        .await?;
    println!("warm-up {:.2} s", warm.elapsed().as_secs_f64());

    for path in texts {
        let raw = std::fs::read_to_string(path).with_context(|| path.clone())?;
        let trim = Instant::now();
        let (prose, total) = relevant(&raw, MOST_SENTENCES);
        let trimmed_ms = trim.elapsed().as_secs_f64() * 1000.0;
        let request = RequestBuilder::new()
            .add_message(TextMessageRole::System, SYSTEM)
            .add_message(TextMessageRole::User, &prose)
            .set_deterministic_sampler()
            .set_sampler_max_len(220);

        let asked = Instant::now();
        let mut stream = model.stream_chat_request(request).await?;
        let (mut out, mut first_token, mut first_sentence, mut tokens) = (String::new(), None, None, 0);
        while let Some(chunk) = stream.next().await {
            match chunk {
                Response::Chunk(ChatCompletionChunkResponse { choices, .. }) => {
                    if let Some(ChunkChoice { delta: Delta { content: Some(piece), .. }, .. }) = choices.first() {
                        first_token.get_or_insert_with(|| asked.elapsed());
                        tokens += 1;
                        out.push_str(piece);
                        let ended = out.trim_end().ends_with(['.', '!', '?']) && out.split_whitespace().count() > 3;
                        if ended {
                            first_sentence.get_or_insert_with(|| asked.elapsed());
                        }
                    }
                }
                Response::Done(_) => break,
                Response::InternalError(e) | Response::ValidationError(e) => anyhow::bail!("{e}"),
                Response::ModelError(e, _) => anyhow::bail!("{e}"),
                _ => {}
            }
        }
        let done = asked.elapsed();
        let gen = done - first_token.unwrap_or_default();
        println!(
            "\n== {path}\n{total} sentences, {} chars to the model (trim {trimmed_ms:.1} ms); first token {:.0} ms, \
             first sentence {:.0} ms, done {:.2} s, {} tokens at {:.0} tok/s, peak {:.0} MB\n{}",
            prose.chars().count(),
            first_token.unwrap_or_default().as_secs_f64() * 1000.0,
            first_sentence.unwrap_or_default().as_secs_f64() * 1000.0,
            done.as_secs_f64(),
            tokens,
            tokens as f64 / gen.as_secs_f64().max(1e-3),
            peak_mb(),
            out.trim()
        );
    }
    Ok(())
}
