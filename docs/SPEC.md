# Zpeak v1 spec

Product decisions settled in the design grilling (2026-10-30 → 2026-11-01). Vocabulary lives in [GLOSSARY.md](../GLOSSARY.md); architectural decisions in [docs/adr/](adr/). This file holds only what neither covers.

## Behaviour

- **Trigger**: Actions run only from a Hotkey. Selecting text alone never does anything.
- **No Selection**: show a small "no text selected" hint and do nothing. Never fall back to the clipboard.
- **Selection in Zpeak's own windows**: read by the window itself rather than through Accessibility, so Setup's practice text works.
- **Selection in terminals**: Ghostty and iTerm2 offer no Selection through Accessibility. In Ghostty, Zpeak reads Ghostty's own selection pasteboard (its copy-on-select, separate from the clipboard), which keeps the last selection even after it is cleared. Terminal apps that draw their own selection, such as herdr or tmux in mouse mode, need Shift+drag for a native Ghostty selection.
- **Default Hotkeys (macOS)**: Read Aloud ⌃⌥R, Explain ⌃⌥X, Translate ⌃⌥L, Pick ⌃⌥P, Dictation ⌃⌥S. All four Actions are enabled on first launch. The letters avoid the ⌃⌥ shortcuts of Rectangle, a common window manager, whose recommended set takes D, E, T, F, G, U, I, J, K, C, N, B, the arrows, Enter and ⌫ (decided 2026-11-06, after ⌃⌥D moved windows on the first test Mac). ⌃⌥Space was dropped because launchers and macOS's input-source switching commonly take it, and on the first test Mac it never reached Zpeak.
- **Picker**: opens at the mouse cursor. Choose with number keys 1–9, arrow keys + Enter, or a click; Esc cancels. Pressing Pick again closes it; pressing another Action's Hotkey runs that Action straight away.
- **Rebinding**: refuse clashes between Zpeak's own Actions; warn but allow when the clash is with the OS or another app. The recorder shows the keys as they are held. A Hotkey can also be a mouse button beyond the main two (middle or side buttons), with or without modifier keys; Zpeak swallows a bound button so it no longer does its usual job, such as Back in a browser. Holding a mouse button works for Dictation's hold-to-talk like holding keys.
- **Read Aloud playback**: pressing the Hotkey again stops playback; a new Selection replaces what is playing; speed and volume (0–150 %, Zpeak's own, not the system's) are settings. The Console's Pause and Stop act on whatever is playing, including a read started by the Hotkey in another app; the Hotkey itself has no pause. No mini player: the Console is a window the user opens, never one that appears by itself.
- **Result Panel**: one-shot (no follow-up chat), streams the answer, closes on Esc or click-away, has Read Aloud and Copy buttons.
- **Model Provider**: one shared provider and model for all Actions. Cloud = any OpenAI-compatible endpoint or Anthropic, with the user's own key stored in the OS keychain. Local = an existing Ollama install in v1; an embedded on-demand model download comes later.
- **Without a Model Provider**: Explain and Translate stay in the Picker; using them opens settings with "Add a Model Provider to use this".
- **Setup**: opens on first launch and can be reopened from the Tray. Its steps:
  1. Welcome. If Zpeak is not running from /Applications, it asks the user to move it there first, because permissions and launch at login attach to the app's location.
  2. Accessibility, granted in System Settings. Setup notices the grant itself, so there's no "I did it" button, and it explains how to re-add Zpeak when an update makes macOS forget it.
  3. Microphone, with a live level meter.
  4. Speech model download, in the background with progress.
  5. Try it: Zpeak reads a sample aloud, the user dictates into a test box, and each Hotkey is checked to see that it really reaches Zpeak. A Hotkey that doesn't arrive can be rebound right there.
  6. Done: launch at login is turned on.

  Adding a Model Provider joins Setup once Model Providers exist. Read Aloud works without finishing Setup.
- **Voices tab**: lists downloadable languages and Voices with a sample, a size, a license and a download button.
- **Tray icon**: idle, speaking (click to stop) and working (waiting on the Model Provider). Launch at login is on by default.
- **Tray menu**: Open Console… · Settings… · Help… · Set Up Zpeak… · Quit Zpeak. Settings… and Help… open the Console on that view.
- **Nothing about Selections or results is stored**, with or without History; History records Dictation only.

## Console

Decided 2026-11-06. Zpeak's one window, after the user's reference image of 1980s broadcast equipment (brushed metal, a green-phosphor screen, chunky transport keys).

- **Opening**: only from the Tray; never at launch, no Hotkey. While it is open Zpeak shows a Dock icon and appears in ⌘Tab; closing it returns Zpeak to the Tray alone and frees the window, as the 80 MB idle budget (ADR 0003) needs.
- **Size**: fixed, about 840×470, not resizable.
- **Modes**: two keys, READ ALOUD and DICTATION, pick what the panel controls. Read Aloud lights Play, Pause and Stop and shows the Voice choice; Dictation lights Record and Stop and shows the Microphone choice in the same place. Keys with a Hotkey show it on hover (including mouse buttons).
- **Text box**: Play reads the Console's text box aloud (its selected part, if any); Record dictates into it. Its contents are never saved and are gone when the Console closes.
- **Screen**: a live waveform and one level meter (Zpeak's audio is mono, so no left/right pair): the microphone during Dictation, Read Aloud's output while it speaks. Hotkey-started reads and Dictations show here too when the Console happens to be open.
- **Volume knob**: Read Aloud's volume setting.
- **Views**: History, Pronunciations, Settings and Help open in the screen area, off the main panel. Settings is the former Settings window, moved here unchanged.
- **Status line**: what Zpeak is doing (ready, speaking, listening, working) and "local · offline" while no Model Provider is set.

## Voices

- **Choices**: only Voices Kokoro really has. The Console offers English (American) Female, af_heart and the default, and English (American) Male, am_michael. Settings lists every American Voice by Kokoro's own grade as "English (American) Female 1…11" and "Male 1…9" (Kokoro's Santa Voice is left out). Kokoro's own names are never shown. A ▶ next to each Voice menu plays a short sample in the chosen Voice.
- **Default**: af_heart. The brief asked for a male default, but after hearing every male Voice the user kept af_heart, which Kokoro grades well above them (2026-11-06).
- **British Voices** need Kokoro's British lexicon, which is not yet bundled; they come later with the Voices tab. There is no Norwegian Kokoro Voice.
- The chosen Voice is stored by name, so a model update that reorders speakers keeps the user's choice.

## Pronunciations

- A list in the Console's Pronunciations view: add, edit, remove, and ▶ to hear an entry before saving it. Each entry shows how often it was used and when last.
- An entry is a word or phrase and a sounds-like spelling; phoneme entries may come later. The word holds letters, digits, spaces and apostrophes only; an entry with symbols ("C#") is refused, because it would match every "C".
- Matching: whole words only, case-insensitive unless the entry asks to match case; phrases of several words work; when entries overlap, the longest wins. Applied to the text before anything else Read Aloud does to it.
- Pronunciations never touch Dictation, the clipboard or anything typed.

## Help

- Opened from the Tray (Help…) as a Console view. Pages: Getting started; FAQ; Troubleshooting (Accessibility lost after an update, a closed laptop's mic, terminals and Shift+drag, Rectangle clashes); Voices and models; Pronunciations; Privacy and data, listing every real path Zpeak writes (settings, models, History, log) with Reveal in Finder; About, with the version.
- Bundled and written by hand from this spec. It describes only what Zpeak really does; a change to a feature updates its Help page in the same commit, and a test checks that every path Help names is the one the code uses.

## Dictation

- **Hotkey**: ⌃⌥S by default, rebindable in the same Settings and under the same clash rules as the Action Hotkeys. Tap to start and tap again to finish; or hold while talking and release to finish. Esc cancels and types nothing.
- **Microphone**: Automatic by default, or one the user picks in Settings or in Setup's microphone step. Automatic uses the system's default input, except that a closed laptop's built-in mic records only silence, so with the lid shut it takes a headset (USB or Bluetooth) instead. A chosen microphone that is unplugged falls back to Automatic.
- **Listening Indicator**: a small pill at the bottom centre of the screen whose bars follow the voice level. It appears within 50 ms of the Hotkey and never takes focus, so the Insertion Point stays in the user's app.
- **Typing the result**: Zpeak pastes the finished text at the Insertion Point and then puts the user's clipboard back as it was. Besides the Copy button in History, which the user presses, this is the only time Zpeak touches the clipboard; Selection capture still never uses it.
- **Cleanup**: on-device rules always drop filler words and apply the Vocabulary. When a Model Provider is set, it also fixes false starts, repeats and punctuation, unless the user turns that off.
- **Vocabulary**: a list in Settings, enforced in Cleanup. Cleanup fixes the casing ("github" → "GitHub"), joins split words ("z peak" → "Zpeak") and corrects one-letter slips in long words. A word recognised as a different real word ("Zpeak" heard as "steak") needs the Model Provider pass, because biasing recognition had no effect on Parakeet (ADR 0004).
- **Languages**: English first; other languages come later as Downloaded speech models.
- **Speech model**: on-device (see [ADR 0004](adr/0004-on-device-speech-recognition.md)). Setup downloads it (about 490 MB) from its upstream release and checks it against a pinned SHA-256. Microphone permission is requested during Setup.
- **History**: off by default; the user turns it on in Settings → Dictation ("Keep Dictation history"), with a retention of 7 days, 30 days (default), 1 year or until deleted. Expired entries are pruned at launch and daily. Each entry holds the typed text, the time, the app it was typed into, the speech length, the processing time (finishing → typed) and Cleanup's changes (Vocabulary fixes such as "github → GitHub", filler words dropped). The History view searches the text, groups by day and pages through results without loading them all, with Copy, Read Aloud, Delete, Clear all and Export (a text file). Turning History off asks "Also delete the N saved Dictations?" with Delete, Export and delete, and Keep. Audio is always discarded after it is turned into text, History text never goes into the log, and deleted entries leave no text behind in the file. Storage: [ADR 0005](adr/0005-history-in-sqlite.md).
- **Budget**: Hotkey release → text typed < 500 ms for 15 s of speech with on-device Cleanup only; < 1.5 s with a Cloud Model Provider.

## Distribution

- MIT license. A DMG on GitHub Releases is the only install channel for now; the Tauri auto-updater comes later.
- macOS builds are unsigned at first (decided 2026-11-06), so a first open needs System Settings → Privacy & Security → Open Anyway, and an update can make macOS forget the Accessibility grant. Sign and notarize when Zpeak becomes a product.

## Open items

- [x] Scaffold the Tauri 2 project (Rust core + thin web UI) with a Tray icon and a global Hotkey.
- [ ] First vertical slice: Read Aloud (Hotkey → Selection capture → bundled Kokoro Voice → audio) meeting the ADR 0003 budget. The user confirmed it works from the installed DMG (2026-11-06) in ordinary apps and Setup's practice text. Open: the budget (see the decision below; the installed app logged 653–1099 ms on cold presses) and a check of the latest build in Ghostty (its selection pasteboard; iTerm2 still offers nothing).
- [ ] Decide: in terminals that draw their own selection (herdr, tmux mouse mode), read the general clipboard when it changed in the last few seconds, or keep "never the clipboard" and ask for Shift+drag. Recommended: keep the rule. Awaiting the user.
- [ ] Picker, Result Panel, Explain, Translate, Model Provider settings.
- [ ] Voices tab with downloads from upstream hosts.
- [x] Dictation slice: Hotkey → Listening Indicator → speech model → Cleanup → typed at the Insertion Point, meeting its budget. The user confirmed typing from the installed DMG (2026-11-06); typed 153–307 ms after finishing. The microphone choice (Automatic skips a closed laptop's built-in mic) came out of this check.
- [ ] Dictation: Model Provider Cleanup pass (false starts, phrasing, Vocabulary in context), once Model Providers exist.
- [ ] Dictation: guard the Vocabulary's one-letter fuzzy match with an English word list, so real words are never rewritten ("locker" → "Docker").
- [ ] Setup (first-run steps above) and the release workflow for the DMG. The user clicked through it from an installed DMG (2026-11-06): download, microphone meter (after the microphone choice fix), Hotkey check and the Try it step work. Open: a check of the latest DMG (live Hotkey recorder, mouse-button Hotkeys, transparent Listening Indicator with its idle wave, Z-with-waves icon); the release workflow has never run.
- [ ] Decide: sign every build with one stable self-signed certificate so macOS keeps permission grants across updates. This needs a keychain certificate and a CI secret. Awaiting the user.
- [ ] Decide: accept the measured budget breaks: app about 330 MB (fp32 Kokoro, ADR 0002), first audio about 320 ms, and about 0.6 s more on the first press after an idle unload. Awaiting the user.
- [ ] Tray icon states (speaking, working).
- [ ] Console (see Console, Voices, Pronunciations, Help and Dictation → History above). Grilled and decided 2026-11-06 and built on the `console` branch; awaiting the user's check of the DMG.
- [ ] Later: British Voices (bundle Kokoro's British lexicon), phoneme Pronunciations, and a better male Voice from another permissively licensed model if one is found.
- [ ] Later: History search folds only accents ("é" → "e"); letters such as "ø" and "æ" must be typed as written.
- [ ] Open-source release: README, website (`site/`, GitHub Pages), CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, CHANGELOG, THIRD_PARTY_NOTICES, issue templates and CI are in place (2026-11-06). Open: the owner steps in [RELEASING.md](RELEASING.md).
- [ ] Windows default Hotkey scheme (Ctrl+Alt acts as AltGr on European layouts, e.g. Ctrl+Alt+E types €). Decide in the Windows phase.
