<p align="center"><img src="site/images/icon.png" width="96" alt="" /></p>

<h1 align="center">Zpeak</h1>

<p align="center">Mark text in any app and hear it read aloud. Talk, and your words are typed where your cursor is.<br/>Both run on your Mac, with natural neural voices and no account.</p>

<p align="center">
  <a href="https://github.com/devlexnet/zpeak/releases/latest">Download for macOS</a> ·
  <a href="https://devlexnet.github.io/zpeak/">Website</a> ·
  <a href="docs/architecture.md">How it works</a>
</p>

<p align="center">
  <a href="https://github.com/devlexnet/zpeak/actions/workflows/ci.yml"><img src="https://github.com/devlexnet/zpeak/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/devlexnet/zpeak/actions/workflows/dependencies.yml"><img src="https://github.com/devlexnet/zpeak/actions/workflows/dependencies.yml/badge.svg" alt="Dependencies" /></a>
  <a href="https://github.com/devlexnet/zpeak/releases/latest"><img src="https://img.shields.io/github/v/release/devlexnet/zpeak?label=release" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license" /></a>
</p>

![The Zpeak Console reading text aloud](site/images/console-read.png)

## What it does

- **Read Aloud**: mark text in any app and press <kbd>⌃⌥R</kbd>. Zpeak reads it with a bundled neural Voice. Press again to stop.
- **Dictation**: tap <kbd>⌃⌥S</kbd>, talk, and tap again (or hold it while you talk). Zpeak types what you said where your cursor is, without the "um"s. Correct yourself aloud ("at 3, no wait, 4", "scratch that"), say "new paragraph", and choose how formally it writes in each kind of app. It understands 25 European languages out of the box and about 100 with Whisper (a 770 MB download), and can detect which one you speak. Or turn on Voice Phrases and say "Zpeak start" and "Zpeak stop".
- **Skills**, each optional and switched in Settings → Skills:
  - **Summarize** (<kbd>⌃⌥M</kbd>): hear a text's key points instead of all of it.
  - **Explain** (<kbd>⌃⌥X</kbd>): hear briefly what a word, name, command or passage means. Uses a local language model (a 2.5 GB download).
  - **Translate** (<kbd>⌃⌥L</kbd>): translate the Selection between English, Spanish, French, Italian and Portuguese, or say "Zpeak, translate to Spanish:" while dictating. Translations are spoken in all five languages.
  - **Commands**: start a Dictation with "Zpeak" to open an app, change the volume or run a Shortcut. Every built-in Command asks first. Add your own in the Console: "Zpeak, standup" opens a link.
- **Model Provider** (optional): Ollama on your Mac, Anthropic, or any OpenAI-compatible service, for bigger-model Summaries and Explanations and a Cleanup pass over each Dictation. Without one, the local language model can do that pass on your Mac (Settings → Dictation, off by default).
- **The Console**: a small window in the style of 1980s broadcast gear, opened from the menu bar. Read or dictate into its text box, pick a Voice and a microphone, and reach History, Pronunciations, Settings and Help.

Every Hotkey can be changed, and a side mouse button works too. <kbd>⌃⌥Z</kbd>, the menu-bar menu or the Console's power key turns Zpeak off and on: while it is off, it never opens the microphone and leaves your keys alone. Zpeak lives in the menu bar; it has no Dock icon unless the Console is open.

## Private by design

- Speech is turned into text, and text into speech, **on your Mac**, and so is every Skill. Nothing you read or say is sent anywhere, unless you set a cloud Model Provider; then only the text it works on goes to it (and the text around your cursor, only if you also turn that on), and its key stays in the Keychain.
- To spell names right, Dictation reads the text around your cursor when it starts, and the same text box again for about a minute to learn a word you correct. That text is never saved, only the corrected word in your Vocabulary, and both can be turned off.
- Audio is never saved: the last Dictation stays in memory only, until the next one, for Transcribe Again. Dictation History is **off** unless you turn it on, and you choose how long it keeps entries.
- The only downloads are models: the speech model in Setup, and a model when you turn on a Skill or a Dictation language, or first use it. Each comes once from its public host and is checked against a pinned SHA-256.
- If you allow it in Setup, Zpeak asks GitHub once a day whether a newer version is out.

## How accurate is it

On 100 English recordings from the public FLEURS set, Zpeak's speech recognition got 7.2 % of words wrong, against 9.1 % and 12.3 % for Apple's two on-device speech frameworks, on an M4 Max. The method, the full results with their margins, and the tool to run it yourself are in [tools/dictation-bench](tools/dictation-bench/README.md).

## Install

Zpeak needs macOS 13 or later on Apple Silicon.

1. Download `Zpeak_<version>_aarch64.dmg` from the [latest release](https://github.com/devlexnet/zpeak/releases/latest). Older versions are under [all releases](https://github.com/devlexnet/zpeak/releases).
2. Open it and drag **Zpeak** into **Applications**, then open it from Applications.
3. Setup walks you through Accessibility, the microphone, the speech model (a download of about 490 MB) and a check of each Hotkey.

Zpeak lives in the menu bar. On a MacBook with a crowded menu bar, macOS hides icons behind the notch, newest first; open Zpeak again from Applications or Spotlight and the Console appears.

After an update, macOS may forget the Accessibility permission. Help → Troubleshooting in the Console explains how to add Zpeak again.

## Vocabulary and Pronunciations

Two lists, for the two directions speech goes:

| | **Vocabulary** | **Pronunciations** |
|---|---|---|
| Used by | Dictation (you speak, Zpeak types) | Read Aloud (Zpeak reads, you hear) |
| Changes | how a word is **spelled** | how a word **sounds** |
| Example | you say "zee peak", it types **Zpeak** | it reads "Zpeak", you hear **speak** |
| Where | Console → Settings | Console → Pronunciations |

A name you both dictate and listen to, such as your own, usually belongs in both.

<table>
  <tr>
    <td><img src="site/images/console-history.png" alt="History: past Dictations with what Cleanup changed" /></td>
    <td><img src="site/images/console-pronunciations.png" alt="Pronunciations: words and how Read Aloud says them" /></td>
  </tr>
</table>

## Status

Zpeak is early. Working now: Read Aloud, Dictation, the Console, History, Pronunciations, Setup and the Skills (Summarize, Explain, Translate and Commands), on macOS. Zpeak speaks American and British English, Spanish, French, Italian and Brazilian Portuguese, and understands about 100 languages. Planned: Windows and Linux. The plan is in [docs/SPEC.md](docs/SPEC.md).

## How it works

```mermaid
flowchart LR
    hk["Hotkey"] --> ra["Read Aloud"] --> sel["Selection<br/>(Accessibility)"]
    ra --> pr["Pronunciations"] --> k["Kokoro Voice"] --> spk["Speakers"]
    hk --> d["Dictation"] --> mic["Microphone"]
    d --> p["Parakeet"] --> c["Cleanup + Vocabulary"] --> t["Typed at the cursor"]
```

A Rust core (Tauri 2) owns the Hotkeys, Selection capture and the models: the Voice and speech recognition through sherpa-onnx and ONNX Runtime, the Commands model through ONNX Runtime, the language model through llama.cpp and translation through fxtranslate. Thin TypeScript pages draw the windows. More diagrams are in [docs/architecture.md](docs/architecture.md); decisions are recorded in [docs/adr/](docs/adr/), and the project's terms in [GLOSSARY.md](GLOSSARY.md).

## Build from source

You need Rust (stable), Node 20+, pnpm, CMake (`brew install cmake`, for llama.cpp) and the Xcode command line tools. People who install the DMG need none of these.

```sh
pnpm install
scripts/fetch-runtime.sh                # sherpa-onnx and ONNX Runtime libraries (~20 MB)
scripts/fetch-models.sh                 # Kokoro Voice (~330 MB) and Parakeet (~640 MB); pass `voice` or `speech` for one
pnpm tauri dev                          # run with hot reload; logs go to the terminal
pnpm tauri build --bundles dmg          # DMG in src-tauri/target/release/bundle/dmg
cd src-tauri && cargo test --lib        # unit tests
```

To test the installed app instead of the dev build:

```sh
pnpm app:install                        # build, replace /Applications/Zpeak.app and open it (--no-build, --no-open)
pnpm app:reset                          # quit Zpeak, reset its permissions and settings, so Setup runs again
pnpm app:uninstall                      # also remove the app, its login item and its logs
pnpm app:purge                          # also delete downloaded models (~3.6 GB) and Dictation History
```

`pnpm uninstall` and `pnpm install` are pnpm's own commands, hence the `app:` prefix. The scripts behind them are `scripts/install.sh` and `scripts/reset.sh` (`--help` for options).

`pnpm app:install` signs each build the same way, so macOS keeps the Accessibility and microphone permissions across rebuilds: with a Developer ID Application certificate if your keychain has one (as releases are signed), or else with "Zpeak Local", a local identity that `scripts/signing-identity.sh` makes once. The first signing asks for your login password: choose Always Allow. `scripts/signing-identity.sh --remove` deletes the local identity. Without either, builds are ad-hoc signed and macOS forgets the permissions after each rebuild.

Under `pnpm tauri dev`, macOS gives the Accessibility and microphone permissions to your terminal app. Timing lines such as `Read Aloud: first audio 320 ms after Hotkey` appear in the log, and `cargo run --release --example bench -- <wav>` times the models headless. Icons are drawn by `scripts/make-icons.py`.

To run Setup from scratch:

```sh
tccutil reset Accessibility net.devlex.zpeak
tccutil reset Microphone net.devlex.zpeak
rm "$HOME/Library/Application Support/net.devlex.zpeak/settings.json"
```

## Contributing

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems privately, as described in [SECURITY.md](SECURITY.md).

## Credits and license

Zpeak is [MIT licensed](LICENSE). It stands on [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) (Apache 2.0) for its Voice, [NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) (CC-BY-4.0) and [OpenAI Whisper](https://github.com/openai/whisper) (MIT) for Dictation, [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache 2.0) and [Tauri](https://tauri.app). Its Skills use [Qwen3-4B-Instruct-2507](https://huggingface.co/Qwen/Qwen3-4B-Instruct-2507) (Apache 2.0) through [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT), Mozilla's [Firefox translation models](https://github.com/mozilla/translations) (MPL-2.0) through [fxtranslate](https://crates.io/crates/fxtranslate) (MPL-2.0), and a Decision Model built on [ModernBERT](https://huggingface.co/answerdotai/ModernBERT-base) (Apache 2.0). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
