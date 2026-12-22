# Brief for writing about Zpeak

For an agent writing the launch blog post, or anything else about Zpeak. It says where each kind of material lives, which numbers can be quoted and how, and the facts that are easy to get wrong. Every claim in the post should trace to a file named here: read the file, then write. Where this brief and a file disagree, the file wins, as it is kept up to date and this brief summarises it.

## What Zpeak is

A free, open-source (MIT) macOS menu-bar app for Apple Silicon, macOS 13 or later, with two core features that run entirely on the Mac:

- **Read Aloud**: mark text in any app, press ⌃⌥R, and hear it in a natural neural voice (Kokoro, bundled).
- **Dictation**: press ⌃⌥S and talk; Zpeak types what you said at the cursor, after Cleanup drops fillers and stutters and applies your Vocabulary. Parakeet does the recognition (25 European languages); Whisper, an optional download, adds about 100 more, Norwegian among them.

Around them: optional Skills (Summarize, Explain, Translate, spoken Commands), a Console window styled after 1980s broadcast gear, Pronunciations, an opt-in History, and an optional Model Provider (Ollama, Anthropic or any OpenAI-compatible service) for users who want a bigger model. No account, no cloud needed, audio never saved.

The best one-page overview is [README.md](../README.md); the website copy is [site/index.html](../site/index.html). Use the project's own words for features: they are defined in [GLOSSARY.md](../GLOSSARY.md) (Read Aloud, Dictation, Cleanup, Vocabulary, Pronunciations, Skills, Console, Hotkey, Voice Phrases…), and the post should use them the same way.

## Where to find what

| For | Read |
|---|---|
| Features, as a user sees them | [README.md](../README.md), [CHANGELOG.md](../CHANGELOG.md) (the 0.1.0 section lists everything in the first release) |
| How it works, with diagrams | [docs/architecture.md](architecture.md): five Mermaid diagrams (the parts, Read Aloud, Dictation, Skills, Vocabulary and Pronunciations) and where data lives |
| Why each technology was chosen, with the alternatives turned down and measurements | [docs/adr/](adr/): eight decision records, listed below |
| The full behaviour, decisions and their dates | [docs/SPEC.md](SPEC.md) |
| The benchmark against Apple's speech recognition | [tools/dictation-bench/README.md](../tools/dictation-bench/README.md) (method), `tools/dictation-bench/results/<language>/report.md` (numbers) |
| Privacy promises, exactly as made | README → "Private by design", and the privacy section of [site/index.html](../site/index.html) |
| Screenshots | [site/images/](../site/images/): `console-read.png` (hero), `console-dictate.png`, `console-pronunciations.png`, `console-history.png`, `console-help.png`, `setup.png`, `icon.png` |
| Models, licences and credits | [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |
| How it was built, commit by commit | `git log` (from 2026-11-01), and the merged pull requests on GitHub |

The decision records, each a short story of "we needed X, measured A, B and C, and chose B because…":

1. [Tauri 2 with a Rust core, macOS first](adr/0001-tauri-with-rust-core.md)
2. [Bundled open-source neural voices over the OS voices](adr/0002-bundled-neural-voices.md): why the macOS voices weren't good enough, and why the larger Kokoro model ships (first sentence in 0.3 s instead of 1.1 s)
3. [Performance budget](adr/0003-performance-budget.md): "fast and snappy" pinned to milliseconds per step
4. [On-device speech recognition](adr/0004-on-device-speech-recognition.md): Parakeet against Whisper, Qwen3-ASR and cloud services
5. [History in SQLite with full-text search](adr/0005-history-in-sqlite.md)
6. [A small decision model for spoken Commands](adr/0006-laya-decision-model.md): four variants measured for accuracy, speed and memory
7. [llama.cpp for the local language model](adr/0007-language-model-runtime.md), and why a model pass over every Dictation was first too slow
8. [Firefox's translation models for Translate](adr/0008-translation-engine.md): 5–60 ms per sentence, on the Mac

## Numbers you can quote

Quote each with its source and its conditions; every number here was measured on one Apple M4 Max, so say so, and don't present it as what every Mac gets.

**The benchmark** (`tools/dictation-bench`, results in `results/en_us/report.md` and `results/nb_no/report.md`; re-read them, as a rerun replaces these). 100 clips per language from FLEURS (Wikipedia sentences read aloud, CC BY 4.0), word error rate after Whisper's normalizer, lower is better, with 95 % bootstrap intervals:

| English | Word error rate | Difference from Zpeak (Parakeet), points | Time per clip, median |
|---|---:|---:|---:|
| Zpeak with Whisper turbo | 5.8 % | 0.5 to 2.3 better | 2.0 s |
| Zpeak (Parakeet, the default) | 7.2 % | — | 0.4 s |
| Apple SpeechTranscriber (macOS 26) | 9.1 % | 0.8 to 3.0 worse | 0.16 s |
| Apple SFSpeechRecognizer (on-device) | 12.3 % | 3.7 to 6.3 worse | 0.24 s |

Norwegian: Zpeak with Whisper 13.8 %, Apple SFSpeechRecognizer 14.8 %; the difference is within the noise of 100 clips. Apple's SpeechTranscriber doesn't support Norwegian.

How to say it honestly:
- "Apple Speech" means Apple's speech frameworks (SpeechTranscriber, SFSpeechRecognizer), **not** the Dictation feature of macOS: that has not been measured. Never write "more accurate than Apple Dictation".
- Wispr Flow has **not** been measured yet. The tool has a live mode for it (and for Apple Dictation), not yet run. Make no claim about Wispr Flow's accuracy or speed.
- Apple's SpeechTranscriber decodes a whole file faster than Zpeak. Zpeak's answer is that it types while you talk, so after you stop it waits only for your last phrase (in the log of a two-minute Dictation: about 0.4 s). Say both.
- The clips are read sentences, not natural dictation with "um"s and corrections; Cleanup's work barely shows in them.
- The benchmark also found a bug: Cleanup removed a real repeated word ("who wrote it, it is known"). It was fixed, and Cleanup now adds no errors on these clips. A good small story about measuring.
- The benchmark is a separate tool anyone can rerun (`uv run bench.py run en_us`), which is itself worth saying.

**Elsewhere** (each from the ADR named):
- Parakeet transcribes 12.6 s of speech in about 0.5 s (ADR 0004).
- Kokoro's first sentence: 0.3 s with the full model, 1.1 s with the compressed one (ADR 0002).
- The spoken-Command model picks the right action 93–96 % of the time in 74 ms (ADR 0006).
- Translation: 5–60 ms per sentence or paragraph (ADR 0008).
- Turning quiet audio up didn't help recognition at any level (SPEC → Smarter Dictation, `src-tauri/examples/quiet.rs`).

## How it was built

These facts carry the "how we made it" part; check them against `git log` before writing.

- Built by one developer with Claude Code (Anthropic's coding agent), from the first commit on 2026-11-01: about 170 commits and 29 merged pull requests by 2026-12-22.
- **Design before code**: the first commit is the glossary, the spec and the first decision records. Every later choice of model or library was measured on the Mac first and written down as a decision record with the options turned down.
- **Measure, then choose**: speech models, voices, the language model runtime, the translation engine and the Command model were each benchmarked; the spikes and scripts are in `src-tauri/examples/` and `tools/`.
- **Reliability as a feature**: Dictation once ended with "Didn't catch that" after a long thought. The response, in the CHANGELOG's "Fixed" entries and SPEC's open items: Zpeak now never drops what you said without saying so, keeps the last recording in memory (never on disk) for **Transcribe Again**, warns while you talk when it hears sound but no words, and puts text it can't type on the clipboard. This is the honest centre of the story: what makes dictation trustworthy.
- **Privacy by default**: on-device first; every optional network use (model downloads, a Model Provider, the update check) is opt-in or announced, and models are checked against fixed fingerprints.
- **Open-source ready**: a signed and notarized DMG built by GitHub Actions, signed automatic updates (once the update key is made), a website with release notes, CI with lints and tests, Dependabot, CodeQL, issue templates, a security policy.

## Facts that are easy to get wrong

- Apple Silicon and macOS 13+ only; no Windows or Intel build.
- Not released yet: the repository is private until the post is ready, and the first version will be 0.1.0. Link to the website (https://devlexnet.github.io/zpeak/) and the repository (https://github.com/devlexnet/zpeak), which go live with the post.
- Read Aloud speaks English (American and British), Spanish, French, Italian and Brazilian Portuguese. Dictation understands 25 European languages with Parakeet and about 100 with the Whisper download.
- The app download is about 330 MB; Setup downloads the speech model (about 490 MB). Explain and better summaries use an optional 2.5 GB language model.
- The name is spelled **Zpeak** and pronounced "speak".
- The developer's own computer, setup and personal details are not part of the story; leave them out.

## Open questions for the author

- The post's angle: a launch announcement, a build log, or both.
- Whether to run the live benchmark against Wispr Flow and Apple Dictation first (see the benchmark README, including Wispr Flow's terms), so the post can compare with them.
- Which screenshot leads, and whether to record a short video of Dictation typing while someone talks, which shows its speed better than any number.
