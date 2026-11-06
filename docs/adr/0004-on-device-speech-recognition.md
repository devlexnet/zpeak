# On-device speech recognition for Dictation

Status: accepted (2026-11-06). English first; other languages later.

Dictation must feel instant and type what the user meant, so recognition runs on-device and Cleanup runs mostly on-device too. We use sherpa-onnx in the Rust core: it runs on the same ONNX Runtime that ADR 0002 already brings in for Kokoro, so it adds no second inference stack. The default model is NVIDIA Parakeet TDT 0.6B v3 (CC-BY-4.0, int8, about 650 MB), which comes top of the open ASR leaderboards and transcribes a short utterance in a few hundred milliseconds on Apple Silicon. It is downloaded during Setup from its upstream sherpa-onnx release, checked against a pinned SHA-256, rather than bundled, which keeps the app at the ADR 0002 size. Parakeet v3 covers 25 European languages; for anything else, including Norwegian if it is missing from that list, Whisper large-v3-turbo (MIT), or NB-Whisper (Apache 2.0) for Norwegian, is offered as a Downloaded alternative.

Measured on an M4 Max with 8 threads, Parakeet transcribes 12.6 s of speech in about 0.5 s. Long Dictations are also decoded at pauses while the user is still talking, so finishing waits only for the last stretch. Parakeet keeps every "um" and "uh", and it accepts sherpa-onnx hotwords but they made no difference to its output, so Cleanup does that work.

Filler words, the Vocabulary and simple punctuation are handled by deterministic on-device rules, so Dictation works with no Model Provider. The Model Provider pass for false starts and phrasing is optional, because a Cloud round trip costs about a second.

## Considered Options

- **Cloud speech-to-text (Deepgram, OpenAI gpt-4o-transcribe, Groq Whisper)**: excellent accuracy, and it is the Wispr Flow approach, but it sends the user's audio off the machine, needs a key and adds network latency to every utterance.
- **Whisper large-v3-turbo as the default**: covers 99 languages and accepts a prompt for the Vocabulary, but in published Apple Silicon tests it runs 2–5× slower than Parakeet, at slightly worse English accuracy.
- **Qwen3-ASR 0.6B (840 MB) or Cohere Transcribe (1.6 GB)**: slightly lower word error rate on the Open ASR Leaderboard (about 5.4–5.8% against Parakeet's 6.0–6.3%), and Qwen3-ASR supports hotwords. But they are 2–4× larger, and their autoregressive decoders are slower on short utterances. Qwen3-ASR is the first alternative to try if the Vocabulary proves to need recognition-time biasing.
- **Core ML Parakeet through FluidAudio (Swift)**: fastest on the Neural Engine, but macOS-only, which breaks ADR 0001's single Rust core. Kept as a later macOS optimisation behind the same interface.
