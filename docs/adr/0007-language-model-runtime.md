# llama.cpp, not mistral.rs, for the Language Model

Status: accepted (2026-11-12) by the user, with Qwen3-4B-Instruct-2507, after the spike in SPEC → Open items → Skills, slice 5b.

The Language Model writes Better summaries and Explains (SPEC → Skills). It was also meant to do Cleanup's model pass; measured on 2026-11-13 it was too slow for the Dictation budget, missed the Vocabulary fixes it was for and followed instructions in the dictated text, so that pass is left to a Model Provider. On 2026-11-12 the spec chose Qwen3 4B run in-process through mistral.rs, so that no second native toolchain would sit beside ONNX Runtime, and asked for it to be measured against llama.cpp and a newer Qwen of the same size before adoption. This is that measurement, on the M4 Max (36 GB).

## Spike

Both runtimes got the same input: six Selections run through `summarize::relevant` (Quick Summarize's trimming, at most 60 sentences), the same system prompt, greedy decoding and a 220-token limit. Four are Zpeak documents (`docs/architecture.md`, ADR 0002, ADR 0004, `CONTRIBUTING.md`, 1.2–2.6k characters after trimming); two are long Wikipedia articles (Aurora and Honey bee, about 8–9k words, 10.6k and 11.4k characters after trimming). "First sentence" is when the first whole sentence has streamed, the moment Read Aloud could start speaking. Code: `tools/language-model/` (mistral.rs in `rust/`, llama.cpp through `llama.py` and Homebrew's `llama-server`, build 11146).

| | mistral.rs 0.8.1, Qwen3-4B-Instruct-2507 Q4_K_M | llama.cpp, Qwen3-4B-Instruct-2507 Q4_K_M | llama.cpp, Qwen3.5-4B Q4_K_M |
|---|---|---|---|
| Download | 2.50 GB | 2.50 GB | 2.74 GB |
| Load (warm disk) | 3.3 s; 35.5 s the first time, compiling Metal kernels | 0.9 s | about 1 s |
| Peak memory footprint | 6.4 GB on a short Selection, 8.6 GB with the long ones (its default context and buffers) | 2.1 GB (8k context) | 1.9 GB (8k context) |
| First sentence, Zpeak documents | 650–1,080 ms | 505–986 ms | 556–1,041 ms |
| First sentence, Wikipedia | 2.7–3.4 s | 2.1–2.5 s | 2.3–2.5 s |
| Generation | 80–81 tok/s (67–68 on long input) | 102–103 tok/s (92–94) | 82–86 tok/s (79–83) |
| Prompt reading | about 1,000 tok/s | 1,130–1,245 tok/s | 910–1,140 tok/s |
| Size | 64 MB spike binary (tokio and the spike included) | not measured (see below) | same as llama.cpp |

Times are with the model loaded and warmed by one short request, as the app would keep it between presses. Every number is from the M4 Max; a base 8 or 16 GB Mac will read prompts several times slower, which matters most for long Selections. Long Selections are bound by reading the prompt (about 2,500 tokens), so the trimming limit sets their wait: 30 sentences instead of 60 would roughly halve it.

**Summaries.** With the first prompt, Qwen3 wrote concrete but long sentences (about 30 words), and Qwen3.5 shorter, vaguer ones that often opened "This text explains…". A second prompt (three sentences under 20 words each, never "the text", only what the text says; `llama.py`'s `SYSTEM`) made both short and speakable, at 34–58 tokens, so the whole summary is done in 0.6–1.1 s for the documents and 2.4–2.9 s for the articles. Across the six texts each model still made about one loose claim (Qwen3: "Parakeet … keeps filler words"; Qwen3.5: "Users can choose cloud models for higher accuracy", which ADR 0004 rejects). Qwen3 also broke lines between sentences, which the Rust tidy step has to remove. Neither is clearly better at summarizing. Qwen3 is about 20% faster to generate and slightly more specific.

**mistral.rs in practice.**

- crates.io stops at 0.8.1 (April 2026). Newer releases (v0.9.5, October) are GitHub tags only.
- It cannot be built into Zpeak as it stands: mistral.rs needs `serde-saphyr` 0.0.16, which wants `regex` below 1.13, and `laya-onnx` (the Decision Model) needs `regex` 1.13.1 or later. A fork of one of them would be needed.
- Its build compiles Metal kernels with Xcode's Metal Toolchain, a separate download that CI would need too. `MISTRALRS_METAL_PRECOMPILE=0` compiles them at runtime instead. That works on 0.8.1, but makes the user's first load take 35 s. On v0.9.5 the runtime compile fails outright: two kernels define the same Metal function constant.
- It reads Qwen3.5 only as a full-size vision model, not as a GGUF file, in 0.8.1.
- It held three times the memory of llama.cpp for the same file. The two were not set up alike (llama.cpp capped at an 8k context, mistral.rs at its defaults), and mistral.rs was not tuned further, as the points above already rule it out.

**llama.cpp in practice.** Its Metal kernels ship as source inside the library and compile when it loads; Homebrew's build loaded in under a second on a Mac without the Metal Toolchain. It reads both models' GGUF files. In-process use goes through [`llama-cpp-2`](https://github.com/utilityai/llama-cpp-rs) (MIT or Apache 2.0, 0.1.161 from 2026-11-03), which builds llama.cpp with CMake, not yet installed on the test Mac. That it links beside ONNX Runtime and `laya-onnx`, and what it adds to the app, is not checked yet.

## Decision

Run the Language Model with **llama.cpp**, not mistral.rs. It is faster on every measure, used far less memory as set up here, loads in under a second without a toolchain download, and reads the newer Qwen models too.

- **Model: Qwen3-4B-Instruct-2507, Q4_K_M** (Apache 2.0, 2.5 GB), with the second prompt. It is the faster of the two at the same quality, and it has no thinking mode to switch off. Qwen3.5-4B stays the first alternative if the user prefers its summaries.
- **How**: in process through `llama-cpp-2` (`language_model.rs`), loaded and unloaded like the speech models (`cache.rs`). Building Zpeak needs CMake; installing it needs nothing extra, as llama.cpp is compiled into the app.
- **Before slice 5b ships**: time it on a smaller Mac before fixing the trimming limit (60 or 30 sentences) and Better's budget, and write a small held-out set of Selections to check summaries for claims the text does not make. The Rust tidy step (built) drops line breaks, Markdown, preambles and anything past the third sentence.

### Link check

`llama-cpp-2` 0.1.161 (`default-features = false`, `metal`) builds inside Zpeak's own crate with no dependency clash, in about 80 s with CMake 4.4. `examples/llm.rs` loads the Decision Model, then the Language Model, summarizes three texts and asks the Decision Model again, all in one process: both stay right ("open Safari" → open website 0.99, "turn the volume up" → volume up 0.99), the summaries are word for word those of `llama-server`, and the first sentence comes 490–850 ms after the request for the documents and 2.1 s for the Aurora article. The process peaks at a 1.5 GB footprint with both models loaded.

Its Metal kernels ship inside the library and compile the first time a Mac loads them: 3 s, then 0.01 s from macOS's cache, so a load takes 4.3 s once and 0.24–0.28 s after. With Better Summarize calling it, llama.cpp adds 9 MB to the app binary (46 to 55 MB). llama.cpp's Metal start-up lines still reach stderr, which the app's log does not keep.

## Small models for the Cleanup pass (2026-12-18)

Measured again through Ollama as the Model Provider (`examples/cleanup_models.rs`, M4 Max, model loaded): four texts with something to fix and four to leave alone, two of them written like instructions. It is a small set, enough to rule models out, not to rank close ones.

| Model | Median | Slowest | Fixes made | Left alone (after the guard) |
|---|---|---|---|---|
| qwen3:1.7b (1.4 GB) | 104 ms | 193 ms | 1 of 4 | 4 of 4 |
| gemma3:1b (0.8 GB) | 116 ms | 564 ms | 1 of 4 | 4 of 4, but it wrote a poem and answered a question, which the guard refused |
| qwen2.5:1.5b (1 GB) | 109 ms | 191 ms | 1 of 4 | 3 of 4 |
| qwen3:4b-instruct-2507-q4_K_M (2.5 GB) | 188 ms | 303 ms | 2 of 4 | 4 of 4 |
| qwen3-coder 30B (18.6 GB) | 219 ms | 389 ms | 3 of 4 | 4 of 4 |

All are well inside the 1.3 s limit on this Mac; a smaller Mac was not measured. The 1–2B models make only the fix ("Tuesday, no, Wednesday") that on-device Cleanup now makes itself, so none is bundled or recommended. The pass stays off by default and optional: Setup and Settings offer the models the user has in Ollama, and 4B is the smallest worth choosing.

## Considered Options

- **mistral.rs** (MIT, pure Rust, Metal). The spec's first choice, for one runtime in Rust. Rejected: slower, three times the memory, a dependency clash with `laya-onnx`, and either a Metal Toolchain in every build or a 35 s first load on the user's Mac.
- **Ollama**. Already the planned Model Provider for users who run it. Not bundled: it is a separate app the user installs and keeps running.
- **Qwen3 8B**. Rejected in the spec: about 5 GB on disk and 6 GB in memory, too heavy for 8 and 16 GB Macs, for three-sentence summaries.

## Zpeak's own model for the Cleanup pass (2026-12-18)

The user asked Setup to offer a 4B download for this pass. The 4B model measured above through Ollama is the Language Model itself, so it was measured in process too (`cleanup_models -- local`): median 330 ms, slowest 357 ms, the same two of four fixes, all four texts left alone, against 195 / 297 ms through Ollama, which keeps the prompt between requests. This replaces the 2026-11-13 decision against a local pass: that one had a 0.5 s budget and no guard; the pass now has 1.3 s, and `provider::guard` drops what strays from what was said.

So the Cleanup pass can run on the Language Model (`local_tidy.rs`), with no Ollama needed and one download for Summarize, Explain and this. It is off by default, chosen in Setup or Settings → Dictation, and a Model Provider that tidies Dictation goes first. The model loads when a Dictation starts (about 4 s cold, the first time after Zpeak starts); a Dictation shorter than that load is typed without it.
