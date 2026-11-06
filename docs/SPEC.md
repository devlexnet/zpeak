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

## Dictation

- **Hotkey**: ⌃⌥D by default, rebindable in the same Settings and under the same clash rules as the Action Hotkeys. Tap to start and tap again to finish; or hold while talking and release to finish. Esc cancels and types nothing.
- **Listening Indicator**: a small pill at the bottom centre of the screen whose bars follow the voice level. It appears within 50 ms of the Hotkey and never takes focus, so the Insertion Point stays in the user's app.
- **Typing the result**: Zpeak pastes the finished text at the Insertion Point and then puts the user's clipboard back as it was. This is the only time Zpeak touches the clipboard; Selection capture still never uses it.
- **Cleanup**: on-device rules always drop filler words and apply the Vocabulary. When a Model Provider is set, it also fixes false starts, repeats and punctuation, unless the user turns that off.
- **Vocabulary**: a list in Settings, enforced in Cleanup. Cleanup fixes the casing ("github" → "GitHub"), joins split words ("z peak" → "Zpeak") and corrects one-letter slips in long words. A word recognised as a different real word ("Zpeak" heard as "steak") needs the Model Provider pass, because biasing recognition had no effect on Parakeet (ADR 0004).
- **Languages**: English first; other languages come later as Downloaded speech models.
- **Speech model**: on-device (see [ADR 0004](adr/0004-on-device-speech-recognition.md)). The first slice fetches it with a developer script; an in-app download on first use comes after. Microphone permission is requested on first Dictation, not at onboarding.
- **History**: none, as for the Actions. Audio is discarded after it is turned into text.
- **Budget**: Hotkey release → text typed < 500 ms for 15 s of speech with on-device Cleanup only; < 1.5 s with a Cloud Model Provider.

## Distribution

- MIT license, GitHub Releases, Tauri auto-updater.
- macOS builds are unsigned at first; sign and notarize when Zpeak becomes a product.

## Open items

- [x] Scaffold the Tauri 2 project (Rust core + thin web UI) with a Tray icon and a global Hotkey.
- [ ] First vertical slice: Read Aloud (Hotkey → Selection capture → bundled Kokoro Voice → audio) meeting the ADR 0003 budget. Built and awaiting an end-to-end check. Measured on an M4 Max: first audio about 320 ms once Kokoro is loaded (about 20 ms over budget); the first press after launch or after 10 idle minutes adds about 0.6 s to load it. Idle memory is about 48 MB including WebKit.
- [ ] Picker, Result Panel, Explain, Translate, Model Provider settings.
- [ ] Voices tab with downloads from upstream hosts.
- [ ] Dictation slice: Hotkey → Listening Indicator → speech model → Cleanup → typed at the Insertion Point, meeting its budget. Built and awaiting an end-to-end check.
- [ ] Dictation: in-app download of the speech model on first use (the slice uses `scripts/fetch-models.sh`).
- [ ] Dictation: Model Provider Cleanup pass (false starts, phrasing, Vocabulary in context), once Model Providers exist.
- [ ] Dictation: guard the Vocabulary's one-letter fuzzy match with an English word list, so real words are never rewritten ("locker" → "Docker").
- [ ] Tray icon states (speaking, working) and onboarding screen.
- [ ] Windows default Hotkey scheme (Ctrl+Alt acts as AltGr on European layouts, e.g. Ctrl+Alt+E types €). Decide in the Windows phase.
