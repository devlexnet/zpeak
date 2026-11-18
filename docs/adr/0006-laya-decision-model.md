# Laya on ModernBERT-base as the Decision Model, run from Rust

Status: accepted (2026-11-07), after the spike in SPEC → Open items → Skills, slice 1.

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

### Follow-up: a Laya model on ModernBERT-base

The Gemma Terms of Use define "Gemma" as Google's models, weights and parameters and never name the tokenizer; whether a vocabulary reused by another model is a "work based on Gemma" is a grey area the terms do not settle. If they apply, they carry use restrictions that must be passed on to users, which is not the permissive licensing Zpeak requires. So we built a Laya model ourselves: the pretrained **ModernBERT-base** encoder (Apache 2.0, 149M, a 50k vocabulary that is not Gemma's) with Laya's decision head trained from scratch (`tools/decision/fresh.py`, then the same training, 12 epochs).

Two more test sets, written by hand: `real.jsonl` (82 lines; 50 ordinary sentences that mention apps whose names are everyday words, such as News, Books or Paper, plus 32 Instructions), hinted with the apps actually installed on the test Mac; and `fresh.jsonl` (55 lines, 35 ordinary sentences), written before round 3 and never used to shape training. A **false action** is an ordinary sentence the model would act on without asking.

| Model | Right when confident: test / hand | Real-app set: false actions | Fresh set: right when confident / false actions | p50 / p95, 8 threads | 4 threads | Download |
|---|---|---|---|---|---|---|
| Multilingual (mmBERT-base), round 2 | 95.8% / 97.7% | 13 / 50 | — | 74 / 93 ms | 126 / 137 ms | 1.2 GB |
| **ModernBERT-base, round 2** | **96.5% / 97.8%** | **1 / 50** | **88.6% / 4 / 35** | **76 / 88 ms** | **131 / 142 ms** | **0.63 GB** |
| ModernBERT-base, round 3 (220 negative examples added) | 86.3% / 92.9% | 0 / 50 (set shaped the negatives) | 90.4% / 4 / 35 | — | — | 0.63 GB |

- ModernBERT-base matches the multilingual model's speed, is more accurate, is half the download (about 0.5 GB in memory), and carries no Gemma question.
- Its last false actions are idioms built on command words: "a new tab at the bar", "translate that feeling into words", "screen the candidates first", "keep the volume of work down". More negative examples in round 3 did not remove them and cost 10 points on real Instructions, so this is a data problem for slice 2, not a tuning one.
- The risk is bounded: a false action needs a sentence that starts with the Wake Word, and every v1 Command is reversible (opening something, a tab, volume, playback).
- The GPU is not available: sherpa's ONNX Runtime is built without the CoreML provider, so using it means replacing that runtime for both sherpa and Laya. Later, if speed on smaller Macs demands it.

## Decision

The Decision Model is **Laya's decision head on ModernBERT-base**, fine-tuned on Zpeak's own Instructions, run in fp32 through `laya-onnx` on sherpa's ONNX Runtime: about 75 ms per Instruction on the M4 Max and about 130 ms on four threads, a 0.63 GB download, about 0.5 GB while loaded. English only; Norwegian Instructions would need a multilingual encoder with a permissive tokenizer, revisited with Norwegian Dictation.

Before slice 2 ships Commands: a larger and more varied training set (balanced positives and negatives, command-word idioms, real names from users' apps), a held-out set that is never used to shape training, and a target of no false actions above 0.9 on it. Until it meets that target, Commands ask first (decided 2026-11-07): the Listening Indicator shows what will happen and waits for Enter; Esc cancels.

### Slice 2: more data did not help

A held-out set (`tools/decision/holdout.jsonl`: 45 ordinary sentences, 35 Instructions) was written and frozen before any slice 2 data or result was seen. Round 4 added 2,000 varied Instructions and ordinary sentences written by Qwen3.5 27B (Apache 2.0) through Ollama, filtered by the same model for sentences that could really be requests.

| ModernBERT-base | Held-out: right / right when confident | Held-out: false actions | Test / hand, right when confident |
|---|---|---|---|
| **Round 2 (shipped)** | **88.8% / 93.0%** | **2 / 45** | **96.5% / 97.8%** |
| Round 4 (generated data) | 86.2% / 87.8% | 6 / 45 | 86.9% / 95.3% |

Round 4 is confident on almost everything and right less often. The cause is not isolated: its training set still held round 3's 220 template negatives, which alone had cut confident accuracy on the test set to 86.3%, and some generated labels are doubtful (for example "I need to see the project plan" labelled as showing a file in Finder). The held-out set has now been used once, to choose between rounds 2 and 4. Round 2 ships; its two false actions are "we should translate the menu for the tourists someday" and "please find attached the invoice for October". The target is not met, so Commands ask first. In the app, a decision with its rules and target lookup takes about 80–105 ms on the M4 Max (`examples/plan.rs`); a file search adds Spotlight's 0.7–2 s.

Round 5 tested that: round 2's rows plus the generated set, without the template negatives. On the regression sets it is still worse than round 2 (right when confident 91.1% on test and 93.6% on hand, against 96.5% and 97.8%; 6 false actions in 50 on the real-app set, against 1), so the generated data itself hurts, and the held-out set was not read for it. Next, if the target is to be met: hand-checked labels rather than generated ones, and Instructions from real use once users opt in.

Slice 3's end-to-end check used Instructions copied from the held-out set, and its one rule (dark mode's on or off comes from the words) was prompted by one of them; the model's held-out figures stand, but a future end-to-end check needs Instructions the rules have not seen.

Round 2 is published as the `decision-model-v1` release of Zpeak's repository (`zpeak-decision-v1.tar.bz2`, 290 MB, Apache 2.0 with a NOTICE naming Laya and ModernBERT-base), pinned by SHA-256 in `download.rs`. Other hosts can come later.

## Considered Options

- **Strands Decider** (Apache 2.0): about 95 % right at confidence 0.9 or above without training, but 1.9B parameters, a 5 GB download, Python and MLX only, and LoRA training needs an NVIDIA GPU. It would mean shipping a Python server beside a Rust app.
- **English Laya (ModernBERT-large)**: less accurate on new wording and three times slower than the base-size models.
- **Multilingual Laya (mmBERT-base)**: as fast and nearly as accurate, but twice the download, 13 false actions in 50 on common-word app names, and a tokenizer from Gemma 2 whose licence is unclear.
- **A small instruct language model** (e.g. Qwen2.5 1.5B) choosing tools by generating JSON: handles any phrasing and can extract arguments, but decodes token by token (about 0.3–1 s), gives no calibrated confidence and can produce invalid output. Zpeak uses one for Summarize and Explain, not for decisions.
- **Rules and fuzzy matching only**: instant and needs no model, but only understands fixed phrasings. Kept as the fallback.
- **Model Provider** (Cloud or Ollama): breaks "nothing leaves your Mac" for Cloud and requires setup for Ollama. Left for later.
