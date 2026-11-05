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

## Dictation (proposed 2026-11-05, awaiting sign-off)

- **Hotkey**: ⌃⌥D by default. Tap to start and tap again to finish; or hold while talking and release to finish. Esc cancels and types nothing.
- **Listening Indicator**: a small pill at the bottom centre of the screen whose bars follow the voice level. It appears within 50 ms of the Hotkey and never takes focus, so the Insertion Point stays in the user's app.
- **Typing the result**: Zpeak pastes the finished text at the Insertion Point and then puts the user's clipboard back as it was. This is the only time Zpeak touches the clipboard; Selection capture still never uses it.
- **Cleanup**: on-device rules always drop filler words and apply the Vocabulary. When a Model Provider is set, it also fixes false starts, repeats and punctuation, unless the user turns that off.
- **Vocabulary**: a list in Settings. Each entry biases recognition and is enforced in Cleanup.
- **Speech model**: on-device, downloaded on first use (see [ADR 0004](adr/0004-on-device-speech-recognition.md)). Microphone permission is requested on first Dictation, not at onboarding.
- **History**: none, as for the Actions. Audio is discarded after it is turned into text.
- **Budget**: Hotkey release → text typed < 500 ms for 15 s of speech with on-device Cleanup only; < 1.5 s with a Cloud Model Provider.

## Distribution

- MIT license, GitHub Releases, Tauri auto-updater.
- macOS builds are unsigned at first; sign and notarize when Zpeak becomes a product.

## Open items

- [x] Scaffold the Tauri 2 project (Rust core + thin web UI) with a Tray icon and a global Hotkey.
- [ ] First vertical slice: Read Aloud (Hotkey → Selection capture → bundled Kokoro Voice → audio) meeting the ADR 0003 budget.
- [ ] Picker, Result Panel, Explain, Translate, Model Provider settings.
- [ ] Voices tab with downloads from upstream hosts.
- [ ] Dictation slice: Hotkey → Listening Indicator → speech model → Cleanup → typed at the Insertion Point, meeting its budget. Needs the language decision in ADR 0004.
- [ ] Windows default Hotkey scheme (Ctrl+Alt acts as AltGr on European layouts, e.g. Ctrl+Alt+E types €). Decide in the Windows phase.
