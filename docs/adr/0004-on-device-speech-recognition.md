# On-device speech recognition for Dictation

Status: proposed (2026-11-05), pending the user's dictation languages.

Dictation must feel instant and type what the user meant, so recognition runs on-device and Cleanup runs mostly on-device too. We use sherpa-onnx in the Rust core: it runs on the same ONNX Runtime that ADR 0002 already brings in for Kokoro, so it adds no second inference stack. The default model is NVIDIA Parakeet TDT 0.6B v3 (CC-BY-4.0, int8, about 650 MB), which comes top of the open ASR leaderboards and transcribes a short utterance in a few hundred milliseconds on Apple Silicon. It is downloaded from Hugging Face on first Dictation rather than bundled, which keeps the app at the ADR 0002 size. Parakeet v3 covers 25 European languages; for anything else, including Norwegian if it is missing from that list, Whisper large-v3-turbo (MIT), or NB-Whisper (Apache 2.0) for Norwegian, is offered as a Downloaded alternative.

Filler words, the Vocabulary and simple punctuation are handled by deterministic on-device rules, so Dictation works with no Model Provider. The Model Provider pass for false starts and phrasing is optional, because a Cloud round trip costs about a second.

## Considered Options

- **Cloud speech-to-text (Deepgram, OpenAI gpt-4o-transcribe, Groq Whisper)**: excellent accuracy, and it is the Wispr Flow approach, but it sends the user's audio off the machine, needs a key and adds network latency to every utterance.
- **Whisper large-v3-turbo as the default**: covers 99 languages and accepts a prompt for the Vocabulary, but in published Apple Silicon tests it runs 2–5× slower than Parakeet, at slightly worse English accuracy.
- **Core ML Parakeet through FluidAudio (Swift)**: fastest on the Neural Engine, but macOS-only, which breaks ADR 0001's single Rust core. Kept as a later macOS optimisation behind the same interface.
