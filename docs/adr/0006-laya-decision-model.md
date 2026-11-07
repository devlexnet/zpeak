# Laya as the Decision Model, run from Rust

Status: proposed (2026-11-07). The spike (SPEC → Open items → Skills, slice 1) is done; awaiting the user's decision.

An Instruction ("Zpeak open Safari") has to become one operation and its target, on the user's Mac and fast enough to feel instant. Zpeak only needs a choice among known options here, not generated text, so we use a decision model rather than a language model: **Laya** by Convai Innovations (Apache 2.0), an encoder with heads that pick one option, give a score, or answer yes/no in a single forward pass. It runs through the official [`laya-onnx`](https://github.com/NandhaKishorM/laya/tree/main/laya-rust) crate (Apache 2.0, Rust, `ort` and `tokenizers`), linked to the ONNX Runtime 1.28.2 that sherpa-onnx already ships (`ORT_LIB_LOCATION`). The spike binary links Zpeak itself, speaks a sentence with Kokoro and then runs Laya in the same process: one runtime, no clash, and no Python.

Each Instruction takes two choices: which group (open, run, system, media, browser, Finder, mail, translate, none), then which operation inside it. The target comes from a list Zpeak builds itself (installed apps, the user's Shortcuts, languages), and Zpeak tells the model which names in the Instruction are apps or Shortcuts ("open Slack (Slack is an installed app)"). Free text such as a search query or the words to translate is cut from the Instruction by rules.

## Spike results

Fine-tuned on 444 generated Instructions (`tools/decision/`), 6 epochs, 3–6 minutes on the M4 Max. Tested on 400 Instructions phrased in ways training never saw, and 48 written by hand. "Confident" means confidence 0.9 or higher, the level at which Zpeak would act without asking. Times are per Instruction (both questions), measured in Rust with Kokoro loaded in the same process; 4 threads stands in for a Mac with fewer performance cores. Memory is the whole process, Kokoro included (about 0.7 GB of it).

| Checkpoint | Right overall (test / hand) | Right when confident (test / hand) | Confident share (test / hand) | p50 / p95, 8 threads | p50 / p95, 4 threads | Memory | Download |
|---|---|---|---|---|---|---|---|
| English (ModernBERT-large), untrained, group question only | 17% / 31% | 17% / 31% | 68% / 67% | — | — | — | — |
| English, tuned, fp32 | 88.8% / 93.8% | 95.0% / 97.7% | 85% / 90% | 220 / 296 ms | 352 / 420 ms | 2.2 GB | 1.7 GB |
| English, tuned, int8 | 84.5% / 93.8% | 93.5% / 97.6% | 81% / 85% | 164 / 253 ms | 261 / 293 ms | 1.1 GB | 0.6 GB |
| **Multilingual (mmBERT-base), tuned, fp32** | **93.2% / 95.8%** | **95.8% / 97.7%** | **96% / 92%** | **74 / 93 ms** | **126 / 137 ms** | **1.7 GB** | **1.2 GB** |
| Multilingual, tuned, int8 | 90.5% / 91.7% | 95.6% / 90.2% | 92% / 85% | 59 / 78 ms | 100 / 125 ms | 1.3 GB | 0.9 GB |
| Multilingual, one question over 21 operations | 92.2% / 97.9% | 93.8% / 100% | 97% / 96% | 88 / 124 ms | 154 / 178 ms | 1.7 GB | 1.2 GB |

- Rust reproduces the Python scores exactly.
- The **accuracy bar is met**; the **speed bar only on the M4 Max**. With 4 threads the recommended model takes about 125 ms, so on a smaller Mac an Instruction would land at roughly 300–450 ms after the user finishes, including Parakeet, close to Dictation's 500 ms budget (ADR 0003).
- CPU only: `laya-onnx` offers no CoreML (GPU) option, though Laya on the GPU through PyTorch took about 23 ms. ONNX Runtime has a CoreML execution provider, but whether sherpa's static build includes it is untested.
- Load takes about 0.6 s and the first decision about 0.05 s. The model loads on first use and unloads after idle, like the others.
- Most of the multilingual download is its 256k-token vocabulary, which int8 does not shrink.
- Untrained, Laya is confidently wrong, so it must always ship fine-tuned on Zpeak's own Instructions.

**What the figures do not cover yet.** They are on the generator's own phrasings and app names. The test set has no non-instructions ("none"), so rejecting ordinary sentences is measured on 7 hand-written lines only; and real Macs have apps named News, Weather, Home, Books or Clock that match everyday words. Because Commands run without confirmation, slice 2 needs a real test set of non-instructions and of names that collide with common words before anything ships.

**Licence check still open.** mmBERT-base is MIT and Laya is Apache 2.0, but mmBERT uses the Gemma 2 tokenizer, released by Google under the Gemma Terms of Use. Whether those terms reach the tokenizer file must be settled before the multilingual checkpoint ships; if they do, the English checkpoint is the fallback despite its speed.

Recommended, subject to the licence check: the multilingual checkpoint, fine-tuned, fp32, two questions. It is the most accurate, meets the 95 % bar, is the route to Norwegian later, and is under 100 ms on the M4 Max. Its costs are a 1.2 GB download, about 1 GB of memory while loaded, and about 125 ms on a smaller Mac. Before release: measure on a slower Mac, try CoreML, and try trimming the vocabulary to the five v1 languages to shrink the download.

## Considered Options

- **Strands Decider** (Apache 2.0): about 95 % right at confidence 0.9 or above without training, but 1.9B parameters, a 5 GB download, Python and MLX only, and LoRA training needs an NVIDIA GPU. It would mean shipping a Python server beside a Rust app.
- **English Laya (ModernBERT-large)**: less accurate than the multilingual checkpoint on new wording and three times slower.
- **A small instruct language model** (e.g. Qwen2.5 1.5B) choosing tools by generating JSON: handles any phrasing and can extract arguments, but decodes token by token (about 0.3–1 s), gives no calibrated confidence and can produce invalid output. Zpeak uses one for Summarize and Explain, not for decisions.
- **Rules and fuzzy matching only**: instant and needs no model, but only understands fixed phrasings. Kept as the fallback.
- **Model Provider** (Cloud or Ollama): breaks "nothing leaves your Mac" for Cloud and requires setup for Ollama. Left for later.
