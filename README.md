# Zpeak

A menu-bar app that acts on the text you mark in any other app: reads it aloud with natural neural voices, explains it, or translates it. Everything is triggered by a global Hotkey.

> Early days. Working so far: **Read Aloud** (⌃⌥Space speaks the Selection with the on-device Kokoro Voice) and **Dictation** (⌃⌥D: talk, then the cleaned-up text is typed where your cursor is). Hotkeys and the Vocabulary live in Settings… in the Tray menu.

- Vocabulary: [GLOSSARY.md](GLOSSARY.md)
- Product spec: [docs/SPEC.md](docs/SPEC.md)
- Architecture decisions: [docs/adr/](docs/adr/)

## Install

1. Download `Zpeak_<version>_aarch64.dmg` from [Releases](https://github.com/devlexnet/zpeak/releases) (Apple Silicon).
2. Open it and drag **Zpeak** into **Applications**. Open it from Applications, not from the disk image.
3. Zpeak isn't signed by Apple yet, so macOS blocks the first open. Open **System Settings → Privacy & Security**, scroll down to "Zpeak was blocked", and click **Open Anyway**.
4. Setup opens and walks you through Accessibility, the microphone, the speech model download (about 490 MB) and a Hotkey check.

After an update, macOS may forget Zpeak's Accessibility permission. Setup (in the menu bar menu) explains how to re-add it.

## Stack

Tauri 2: a Rust core (`src-tauri/`) owns hotkeys, Selection capture and speech; a thin Vite + TypeScript web UI (`src/`) renders the windows. macOS first, then Windows and Linux.

## Develop

Requires Rust (stable), Node 20+ and pnpm. On macOS, Xcode command line tools.

```sh
pnpm install
scripts/fetch-models.sh   # Kokoro Voice (~330 MB) and Parakeet speech model (~640 MB); `voice` or `speech` for one
pnpm tauri dev     # run with hot reload; logs go to the terminal
pnpm tauri build --bundles dmg   # DMG in src-tauri/target/release/bundle/dmg (needs `fetch-models.sh voice`)
```

Zpeak has no Dock icon and no window at launch: look for the waveform icon in the menu bar. macOS asks for Accessibility (to read the Selection and to type) and, on first Dictation, the microphone. Under `pnpm tauri dev` these permissions belong to your terminal app.

- **Read Aloud**: mark text in any app and press ⌃⌥Space. Press again to stop.
- **Dictation**: tap ⌃⌥D, talk, tap again; or hold ⌃⌥D while talking. Esc cancels.

Timing lines such as `Read Aloud: first audio 320 ms after Hotkey` and `Dictation: typed 84 chars 410 ms after finishing` appear in the terminal. `cargo run --release --example bench -- <wav>` times the models headless.

If a Hotkey logs nothing (run with debug logging: every press logs `Hotkey Pressed`), another app or macOS owns it; rebind it in Settings. For ⌃⌥Space, check launchers such as Raycast as well as macOS itself: ⌃⌥Space is "Select next source in Input menu" when more than one input source is enabled (System Settings → Keyboard → Keyboard Shortcuts → Input Sources).

Icons are drawn by `scripts/make-icons.py`; regenerate the bundle set with `pnpm tauri icon src-tauri/icons/app-icon.png`.


## Testing Setup from scratch

```sh
tccutil reset Accessibility net.devlex.zpeak
tccutil reset Microphone net.devlex.zpeak
rm "$HOME/Library/Application Support/net.devlex.zpeak/settings.json"
rm "$HOME/Library/Application Support/net.devlex.zpeak/models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"  # dev link, so Setup downloads
```

## License

[MIT](LICENSE)
