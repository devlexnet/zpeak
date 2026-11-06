# Zpeak

A menu-bar app that acts on the text you mark in any other app: reads it aloud with natural neural voices, explains it, or translates it. Everything is triggered by a global Hotkey.

> Early days. Working so far: **Read Aloud** (⌃⌥Space speaks the Selection with the on-device Kokoro Voice) and **Dictation** (⌃⌥D: talk, then the cleaned-up text is typed where your cursor is). Hotkeys and the Vocabulary live in Settings… in the Tray menu.

- Vocabulary: [GLOSSARY.md](GLOSSARY.md)
- Product spec: [docs/SPEC.md](docs/SPEC.md)
- Architecture decisions: [docs/adr/](docs/adr/)

## Stack

Tauri 2: a Rust core (`src-tauri/`) owns hotkeys, Selection capture and speech; a thin Vite + TypeScript web UI (`src/`) renders the windows. macOS first, then Windows and Linux.

## Develop

Requires Rust (stable), Node 20+ and pnpm. On macOS, Xcode command line tools.

```sh
pnpm install
scripts/fetch-models.sh   # Kokoro Voice (~330 MB) and Parakeet speech model (~640 MB) into src-tauri/models
pnpm tauri dev     # run with hot reload; logs go to the terminal
pnpm tauri build   # produce an app bundle in src-tauri/target/release/bundle
```

Zpeak has no Dock icon and no window at launch: look for the waveform icon in the menu bar. macOS asks for Accessibility (to read the Selection and to type) and, on first Dictation, the microphone. Under `pnpm tauri dev` these permissions belong to your terminal app.

- **Read Aloud**: mark text in any app and press ⌃⌥Space. Press again to stop.
- **Dictation**: tap ⌃⌥D, talk, tap again; or hold ⌃⌥D while talking. Esc cancels.

Timing lines such as `Read Aloud: first audio 320 ms after Hotkey` and `Dictation: typed 84 chars 410 ms after finishing` appear in the terminal. `cargo run --release --example bench -- <wav>` times the models headless.

If a Hotkey logs nothing (run with debug logging: every press logs `Hotkey Pressed`), another app or macOS owns it; rebind it in Settings. For ⌃⌥Space, check launchers such as Raycast as well as macOS itself: ⌃⌥Space is "Select next source in Input menu" when more than one input source is enabled (System Settings → Keyboard → Keyboard Shortcuts → Input Sources).

Icons are drawn by `scripts/make-icons.py`; regenerate the bundle set with `pnpm tauri icon src-tauri/icons/app-icon.png`.

## License

[MIT](LICENSE)
