# Laya as the Decision Model, run from Rust

Status: proposed (2026-11-07). The spike (SPEC → Open items → Skills, slice 1) is done; awaiting the user's decision.

An Instruction ("Zpeak open Safari") has to become one operation and its target, on the user's Mac and fast enough to feel instant. Zpeak only needs a choice among known options here, not generated text, so we use a decision model rather than a language model: **Laya** by Convai Innovations (Apache 2.0), an encoder with heads that pick one option, give a score, or answer yes/no in a single forward pass. It runs through the official [`laya-onnx`](https://github.com/NandhaKishorM/laya/tree/main/laya-rust) crate (Apache 2.0, Rust, `ort` and `tokenizers`), linked to the ONNX Runtime 1.28.2 that sherpa-onnx already ships (`ORT_LIB_LOCATION`), so the app carries one runtime and no Python.

Each Instruction takes two choices: which group (open, run, system, media, browser, Finder, mail, translate, none), then which operation inside it. The target comes from a list Zpeak builds itself (installed apps, the user's Shortcuts, languages), and Zpeak tells the model which names in the Instruction are apps or Shortcuts ("open Slack (Slack is an installed app)"). Free text such as a search query or the words to translate is cut from the Instruction by rules.

## Spike results

Fine-tuned on 444 generated Instructions (`tools/decision/`), 6 epochs, 3–6 minutes on the M4 Max. Tested on 400 Instructions phrased in ways training never saw, and 48 written by hand. "Confident" means confidence 0.9 or higher, the level at which Zpeak would act without asking.

| Checkpoint | Right overall (test / hand) | Confident share (test / hand) | Right when confident (test / hand) | Per Instruction, p50 / p95, 8 threads | Memory | Download |
|---|---|---|---|---|---|---|
| English (ModernBERT-large), untrained | 17% / 31% | 68% / 67% | 17% / 31% | — | — | — |
| English, tuned, fp32 | 88.8% / 93.8% | 85% / 90% | 95.0% / 97.7% | 285 / 492 ms | 1.6 GB | 1.7 GB |
| English, tuned, int8 | 84.5% / 93.8% | 81% / 85% | 93.5% / 97.6% | 210 / 280 ms | 0.5 GB | 0.6 GB |
| **Multilingual (mmBERT-base), tuned, fp32** | **93.2% / 95.8%** | **96% / 92%** | **95.8% / 97.7%** | **78 / 99 ms** | **1.0 GB** | **1.2 GB** |
| Multilingual, tuned, int8 | 90.5% / 91.7% | 92% / 85% | 95.6% / 90.2% | 66 / 72 ms | 0.7 GB | 0.9 GB |
| Multilingual, one question over 21 operations | 92.2% / 97.9% | 97% / 96% | 93.8% / 100% | 115 / 191 ms | 1.0 GB | 1.2 GB |

- Rust reproduces the Python scores exactly.
- Time grows with fewer threads: the multilingual model takes 447 ms on 1 thread, 235 ms on 2, 130 ms on 4 and 73 ms on 8. A Mac with fewer performance cores than the M4 Max will be slower, likely 130–250 ms.
- Load takes about 0.6 s and the first decision about 0.05 s. It loads on first use and unloads after idle, like the other models.
- Most of the multilingual download is its 256k-token vocabulary, which int8 does not shrink.
- Untrained, Laya is confidently wrong, so it must always ship fine-tuned on Zpeak's own Instructions.

Recommended: the multilingual checkpoint, fine-tuned, fp32, two questions. It is the most accurate, meets the 95 % bar, is the route to Norwegian later, and is under 100 ms on the M4 Max. Its cost is a 1.2 GB download and 1 GB of memory while loaded. Before release: measure on a slower Mac, and try trimming the vocabulary to the five v1 languages to shrink the download.

## Considered Options

- **Strands Decider** (Apache 2.0): about 95 % right at confidence 0.9 or above without training, but 1.9B parameters, a 5 GB download, Python and MLX only, and LoRA training needs an NVIDIA GPU. It would mean shipping a Python server beside a Rust app.
- **English Laya (ModernBERT-large)**: less accurate than the multilingual checkpoint on new wording and three times slower.
- **A small instruct language model** (e.g. Qwen2.5 1.5B) choosing tools by generating JSON: handles any phrasing and can extract arguments, but decodes token by token (about 0.3–1 s), gives no calibrated confidence and can produce invalid output. Zpeak uses one for Summarize and Explain, not for decisions.
- **Rules and fuzzy matching only**: instant and needs no model, but only understands fixed phrasings. Kept as the fallback.
- **Model Provider** (Cloud or Ollama): breaks "nothing leaves your Mac" for Cloud and requires setup for Ollama. Left for later.
