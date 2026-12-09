# Third-party notices

Zpeak is MIT licensed. It bundles or downloads the following, each under its own licence.

## Models

| Model | Use | Licence | How it reaches you |
|---|---|---|---|
| [Kokoro-82M v1.0](https://huggingface.co/hexgrad/Kokoro-82M) by hexgrad, in the [sherpa-onnx conversion](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) | Read Aloud Voices, with its American and British English lexicons | Apache License 2.0 | Bundled; the licence ships beside it in `Contents/Resources/models/kokoro-multi-lang-v1_0/LICENSE` |
| [Whisper large-v3-turbo](https://github.com/openai/whisper) by OpenAI, in the [sherpa-onnx int8 conversion](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) | Dictation in languages Parakeet doesn't know | [MIT](https://github.com/openai/whisper/blob/main/LICENSE) | Downloaded from Settings → Dictation → Languages |
| [Whisper base](https://github.com/openai/whisper) by OpenAI, in the [sherpa-onnx int8 conversion](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) | Telling languages apart for Dictation's auto-detect | [MIT](https://github.com/openai/whisper/blob/main/LICENSE) | Downloaded with Whisper large-v3-turbo |
| [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) by NVIDIA, in the [sherpa-onnx int8 conversion](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) | Dictation | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Downloaded during Setup from the sherpa-onnx release |
| The Decision Model: [Laya](https://huggingface.co/convaiinnovations/laya)'s decision head by Convai Innovations on [ModernBERT-base](https://huggingface.co/answerdotai/ModernBERT-base) by Answer.AI and LightOn, fine-tuned by Zpeak on Instructions written with [Qwen3.5](https://huggingface.co/Qwen) (Apache 2.0) | Commands | Apache License 2.0 | Downloaded when Command is turned on, from the `decision-model-v1` release of [devlexnet/zpeak-models](https://github.com/devlexnet/zpeak-models); LICENSE and NOTICE ship inside it |
| The Language Model: [Qwen3-4B-Instruct-2507](https://huggingface.co/Qwen/Qwen3-4B-Instruct-2507) by the Qwen team, Alibaba Cloud, in [Unsloth's Q4_K_M GGUF conversion](https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF) | Better Summarize | Apache License 2.0 | Downloaded when the Language Model is turned on, from Hugging Face at a pinned revision, checked against a pinned SHA-256 |
| [Firefox translation models](https://github.com/mozilla/translations) by Mozilla, English with Spanish, French, Italian and Portuguese in both directions | Translate | Mozilla Public License 2.0 | Downloaded per language when it is first used, from the `translate-models-v1` release of [devlexnet/zpeak-models](https://github.com/devlexnet/zpeak-models), repackaged unchanged by `tools/translate/package.py`; SOURCE.json inside names each file's Remote Settings record |

## Runtimes

| Project | Licence |
|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache License 2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime), linked once and shared by sherpa-onnx and laya-onnx | MIT |
| [laya-onnx](https://github.com/NandhaKishorM/laya/tree/main/laya-rust), which runs the Decision Model | Apache License 2.0 |
| [ort](https://github.com/pykeio/ort) and [tokenizers](https://github.com/huggingface/tokenizers), used by laya-onnx | MIT or Apache License 2.0 / Apache License 2.0 |
| [Tauri](https://tauri.app) and its plugins | MIT or Apache License 2.0 |
| [SQLite](https://sqlite.org), bundled through rusqlite | Public domain |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) and [ggml](https://github.com/ggml-org/ggml), compiled in, which run the Language Model | MIT |
| [llama-cpp-2](https://github.com/utilityai/llama-cpp-rs), their Rust binding | MIT or Apache License 2.0 |
| [fxtranslate](https://crates.io/crates/fxtranslate), a Rust port of Firefox's translation engine, with Mozilla's [gemmology](https://github.com/mozilla/gemmology) kernel compiled in, which runs Translate | Mozilla Public License 2.0 (unmodified) |
| [whatlang](https://github.com/greyblake/whatlang-rs), which detects the language Translate starts from | MIT |

## Rust and JavaScript dependencies

The Rust crates Zpeak links are under permissive licences: mostly MIT and/or Apache 2.0, and also BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, CC0, 0BSD, bzip2-1.0.6, CDLA-Permissive-2.0 and MPL-2.0 (the last only for unmodified crates used by Tauri). None is GPL. CI checks every pull request against that list (`src-tauri/deny.toml`). The full list with licence texts, `THIRD_PARTY_LICENSES.md`, is attached to each release; `scripts/licenses.sh` writes it locally. The web pages use `@tauri-apps/api` (MIT or Apache 2.0).
