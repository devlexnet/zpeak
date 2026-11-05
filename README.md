# Zpeak

A menu-bar app that acts on the text you mark in any other app: reads it aloud with natural neural voices, explains it, or translates it. Everything is triggered by a global Hotkey.

> Early scaffold. Only the Tray icon and the Read Aloud Hotkey (⌃⌥Space, logged, no speech yet) exist so far.

- Vocabulary: [GLOSSARY.md](GLOSSARY.md)
- Product spec: [docs/SPEC.md](docs/SPEC.md)
- Architecture decisions: [docs/adr/](docs/adr/)

## Stack

Tauri 2: a Rust core (`src-tauri/`) owns hotkeys, Selection capture and speech; a thin Vite + TypeScript web UI (`src/`) renders the windows. macOS first, then Windows and Linux.

## Develop

Requires Rust (stable), Node 20+ and pnpm. On macOS, Xcode command line tools.

```sh
pnpm install
pnpm tauri dev     # run with hot reload; logs go to the terminal
pnpm tauri build   # produce an app bundle in src-tauri/target/release/bundle
```

Zpeak has no Dock icon and no window at launch: look for the waveform icon in the menu bar. Press ⌃⌥Space and the terminal logs `Hotkey pressed: control+alt+Space`.

If the Hotkey logs nothing, macOS may own it: ⌃⌥Space is "Select next source in Input menu" when more than one input source is enabled (System Settings → Keyboard → Keyboard Shortcuts → Input Sources).

Icons are drawn by `scripts/make-icons.py`; regenerate the bundle set with `pnpm tauri icon src-tauri/icons/app-icon.png`.

## License

[MIT](LICENSE)
