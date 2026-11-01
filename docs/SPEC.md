# Zpeak v1 spec

Product decisions settled in the design grilling (2026-10-30 → 2026-11-01). Vocabulary lives in [GLOSSARY.md](../GLOSSARY.md); architectural decisions in [docs/adr/](adr/). This file holds only what neither covers.

## Behaviour

- **Trigger**: Actions run only from a Hotkey. Selecting text alone never does anything.
- **No Selection**: show a small "no text selected" hint and do nothing. Never fall back to the clipboard.
- **Default Hotkeys (macOS)**: Read Aloud ⌃⌥Space, Explain ⌃⌥E, Translate ⌃⌥T, Pick ⌃⌥P. All four Actions are enabled on first launch.
- **Picker**: opens at the mouse cursor. Choose with number keys 1–9, arrow keys + Enter, or a click; Esc cancels. Pressing Pick again closes it; pressing another Action's Hotkey runs that Action straight away.
- **Rebinding**: refuse clashes between Zpeak's own Actions; warn but allow when the clash is with the OS or another app.
- **Read Aloud playback**: pressing the Hotkey again stops playback; a new Selection replaces what is playing; speed is a setting. No mini player.
- **Result Panel**: one-shot (no follow-up chat), streams the answer, closes on Esc or click-away, has Read Aloud and Copy buttons.
- **Model Provider**: one shared provider and model for all Actions. Cloud = any OpenAI-compatible endpoint or Anthropic, with the user's own key stored in the OS keychain. Local = an existing Ollama install in v1; an embedded on-demand model download comes later.
- **Without a Model Provider**: Explain and Translate stay in the Picker; using them opens settings with "Add a Model Provider to use this".
- **First run**: one onboarding screen that requests macOS Accessibility permission, shows the Hotkeys and optionally adds a Model Provider. Read Aloud works with no setup.
- **Voices tab**: lists downloadable languages and Voices with a sample, a size, a license and a download button.
- **Tray icon**: idle, speaking (click to stop) and working (waiting on the Model Provider). Launch at login is on by default.
- **History**: none. Nothing about Selections or results is stored.

## Distribution

- MIT license, GitHub Releases, Tauri auto-updater.
- macOS builds are unsigned at first; sign and notarize when Zpeak becomes a product.

## Open items

- [ ] Scaffold the Tauri 2 project (Rust core + thin web UI) with a Tray icon and a global Hotkey.
- [ ] First vertical slice: Read Aloud (Hotkey → Selection capture → bundled Kokoro Voice → audio) meeting the ADR 0003 budget.
- [ ] Picker, Result Panel, Explain, Translate, Model Provider settings.
- [ ] Voices tab with downloads from upstream hosts.
- [ ] Windows default Hotkey scheme (Ctrl+Alt acts as AltGr on European layouts, e.g. Ctrl+Alt+E types €). Decide in the Windows phase.
