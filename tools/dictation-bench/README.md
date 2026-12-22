# Dictation benchmark

Compares Zpeak's Dictation with other speech recognition on the same recordings, for accuracy (word error rate) and speed. It is a separate tool: nothing here is built into or shipped with Zpeak.

## Two ways to measure

**From files** (`run`): each system transcribes the same WAV files directly, without its app. Fully automatic, and repeatable on any Apple Silicon Mac.

| System | What runs |
|---|---|
| Zpeak Parakeet, as heard | Zpeak's speech recognition (NVIDIA Parakeet TDT 0.6B v3, int8, through sherpa-onnx), from Zpeak's own code (`zpeak/`) |
| Zpeak Parakeet + Cleanup | The same, then Zpeak's Cleanup, as Dictation types it: fillers, stutters, corrections said aloud, questions, addresses. Formal style, empty Vocabulary, as a new user has it |
| Zpeak Whisper turbo | Zpeak's Whisper (large-v3-turbo, int8), which Zpeak uses for languages Parakeet doesn't know, such as Norwegian. Taken from Zpeak's models, or from `data/models/sherpa-onnx-whisper-turbo` if you download it there |
| Apple Speech (SpeechTranscriber) | macOS 26's on-device `SpeechAnalyzer` with `SpeechTranscriber` (`apple/`) |
| Apple Speech (SFSpeechRecognizer) | Apple's older on-device recognizer, with `requiresOnDeviceRecognition` |

The Apple rows are Apple's speech frameworks, not necessarily what the Dictation feature in macOS uses; live mode measures that.

**Live, through the real apps** (`live`): for apps that can't be given a file, such as Wispr Flow (which sends audio to its servers) and Apple Dictation. The tool opens its own text window, presses the app's Hotkey, plays each clip into a virtual microphone the app listens to, and records what the app types and how long it takes after the clip ends. This is also the fair speed comparison: Zpeak decodes while you talk, so it only waits for your last phrase.

## Recordings

[FLEURS](https://huggingface.co/datasets/google/fleurs) (Conneau et al., 2022, CC BY 4.0): Wikipedia sentences read aloud by many speakers, in English (`en_us`, 647 test clips) and Norwegian Bokmål (`nb_no`, 357). The download is pinned to one dataset commit and checked against SHA-256 fingerprints (`bench.py`). From the test set, the tool takes one recording per sentence (the first by file name) for the first sentences by id, so every system and every run gets the same clips.

These are read sentences, not dictated thoughts: no "um"s, false starts or "scratch that", so Cleanup changes little here.

## Scoring

Both the reference and each system's text go through Whisper's normalizer (`whisper-normalizer`; English for English, basic otherwise), so punctuation, capitals and spellings like "Mr"/"mister" don't count, then [jiwer](https://github.com/jitsi/jiwer) computes the word error rate over all clips together. "Empty" counts clips with no words at all.

The report gives each word error rate a 95 % bootstrap interval over the clips, and the interval of its difference from Zpeak's (Parakeet + Cleanup, or Whisper + Cleanup where Parakeet doesn't run) on the same clips: only a difference whose interval leaves out 0 is one these clips show.

Speed from files is seconds of audio per second of work (× real time), each file decoded whole with the model already loaded and warmed, one system at a time; the per-clip median and 95th percentile are in milliseconds.

## Known limits

- **SFSpeechRecognizer starts over** after a pause in longer clips (macOS 26.6): its results then hold only the stretch after the pause, and its final result only the last stretch, or nothing. The runner keeps the earlier text when a result is much shorter than the one before and starts with another word, and counts "no speech detected" as no words. Without this it scored about 50 % on a first trial of 10 clips, which would be unfair to it.
- **SpeechTranscriber has no Norwegian**, so the Norwegian table has no row for it.
- **File mode decodes each clip whole.** Zpeak decodes phrase by phrase while you talk, so its accuracy in use can differ a little from file mode as well as its speed.
- **Live mode hasn't been run yet**: it needs BlackHole, which wasn't installed when this was written. Check its first results by hand before trusting them.
- `zpeak/Cargo.lock` is a copy of the app's, and `sherpa-onnx` is pinned to the app's version: the runner links the app's static speech library, which only fits that version. Copy the lock file again when the app's changes.

## Running it

Needs Xcode's command-line tools, Rust, and [uv](https://docs.astral.sh/uv/). Zpeak's speech model must be downloaded (run Zpeak's Setup once), or pass `--models`.

```sh
cd tools/dictation-bench
uv run bench.py fetch en_us             # 290 MB, into data/ (not in git)
uv run bench.py run en_us --limit 100   # about 2 minutes; 6 more with Whisper
uv run bench.py score en_us             # prints results/en_us/report.md
```

The first `run` builds the Apple and Zpeak runners. Apple's speech model may download the first time, and macOS asks once to allow speech recognition.

### Live mode

1. Install the virtual microphone: `brew install blackhole-2ch` (asks for your password), then restart.
2. In the app you test, choose **BlackHole 2ch** as its microphone. In Zpeak: Console → microphone. In Wispr Flow: Settings → Microphone. Apple Dictation: System Settings → Keyboard → Dictation → Microphone source.
3. Give your terminal Accessibility (System Settings → Privacy & Security → Accessibility), so it can press the app's Hotkey.
4. Run it, with the app's Hotkey and whether you hold it or press it to start and stop:

```sh
uv run bench.py live en_us --system "Zpeak" --hotkey ctrl+alt+s --mode toggle --limit 25
uv run bench.py live en_us --system "Wispr Flow" --hotkey ctrl+alt+w --mode hold --limit 25
uv run bench.py live en_us --system "Apple Dictation" --hotkey ctrl+alt+p --mode toggle --limit 25
uv run bench.py score en_us
```

For Apple Dictation, first set its shortcut to ⌃⌥P (System Settings → Keyboard → Dictation → Shortcut → Customize), as the 🎤 key may not work when pressed from software (untested). Each clip takes about 15 seconds; leave the keyboard and mouse alone while it runs. Hotkeys are `ctrl`, `alt`, `cmd`, `shift` plus a letter, digit, `space` or `f1`–`f15`, or a modifier key alone: `fn`, `rightcmd`, `rightoption`, `rightctrl`. Synthetic Fn presses may not reach every app; if one doesn't react, give it a Hotkey like ⌃⌥W for the test. Zpeak's own clips go nowhere, but Wispr Flow sends each clip to its servers and counts it against your usage; check its terms before publishing its numbers. Wispr Flow rewrites text on purpose, which counts against it here: say so next to its numbers.

## Files

- `bench.py`: fetch, run, live and score.
- `zpeak/`: a Rust runner that links Zpeak's own code, outside Zpeak's crate like `tools/decision/rust`.
- `apple/`: the Apple Speech runner (Swift).
- `live/`: the live-mode harness (Swift).
- `results/<language>/`: each system's output per clip (`*.jsonl`), the clips used (`clips.json`), and `report.md`.
