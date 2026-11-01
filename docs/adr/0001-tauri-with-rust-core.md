# Tauri 2 with a Rust core, macOS first

Zpeak must be cross-platform yet feel instant, grab the Selection from other apps via OS accessibility APIs, and run bundled neural voices locally. We chose Tauri 2: a Rust core owns hotkeys, Selection capture, speech synthesis (ONNX Runtime) and Model Provider calls, while a thin web UI renders the Tray menu, Picker, Result Panel and settings. Platforms ship in order macOS, Windows, Linux.

## Considered Options

- **Native per OS (Swift, C#/WinUI)**: snappiest, but every feature written twice or three times.
- **Electron**: easiest UI, but its memory footprint and startup time contradict the "snappy" requirement.
