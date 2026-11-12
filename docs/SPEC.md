# Zpeak v1 spec

Product decisions settled in the design grilling (2026-10-30 → 2026-11-01). Vocabulary lives in [GLOSSARY.md](../GLOSSARY.md); architectural decisions in [docs/adr/](adr/). This file holds only what neither covers.

## Behaviour

- **Trigger**: Modes and Skills run only from a Hotkey or the Console. Selecting text alone never does anything.
- **No Selection**: show a small "no text selected" hint and do nothing. Never fall back to the clipboard.
- **Selection in Zpeak's own windows**: read by the window itself rather than through Accessibility, so Setup's practice text works.
- **Selection in terminals**: Ghostty and iTerm2 offer no Selection through Accessibility. In Ghostty, Zpeak reads Ghostty's own selection pasteboard (its copy-on-select, separate from the clipboard), which keeps the last selection even after it is cleared. Terminal apps that draw their own selection, such as herdr or tmux in mouse mode, need Shift+drag for a native Ghostty selection.
- **Default Hotkeys (macOS)**: Read Aloud ⌃⌥R, Read Aloud translated ⌃⌥L, summarized ⌃⌥M, explained ⌃⌥X, Pick ⌃⌥P, Dictation ⌃⌥S (decided 2026-11-07, see Skills). The letters avoid the ⌃⌥ shortcuts of Rectangle, a common window manager, whose recommended set takes D, E, T, F, G, U, I, J, K, C, N, B, the arrows, Enter and ⌫ (decided 2026-11-06, after ⌃⌥D moved windows on the first test Mac). ⌃⌥Space was dropped because launchers and macOS's input-source switching commonly take it, and on the first test Mac it never reached Zpeak.
- **Picker**: opens at the mouse cursor. Choose with number keys 1–9, arrow keys + Enter, or a click; Esc cancels. Pressing Pick again closes it; pressing another Read Aloud Hotkey runs that straight away.
- **Rebinding**: refuse clashes between Zpeak's own Hotkeys; warn but allow when the clash is with the OS or another app. The recorder shows the keys as they are held. A Hotkey can also be a mouse button beyond the main two (middle or side buttons), with or without modifier keys; Zpeak swallows a bound button so it no longer does its usual job, such as Back in a browser. Holding a mouse button works for Dictation's hold-to-talk like holding keys.
- **Read Aloud playback**: pressing the Hotkey again stops playback; a new Selection replaces what is playing; speed and volume (0–150 %, Zpeak's own, not the system's) are settings. The Console's Pause and Stop act on whatever is playing, including a read started by the Hotkey in another app; the Hotkey itself has no pause. No mini player: the Console is a window the user opens, never one that appears by itself.
- **Setup**: opens on first launch and can be reopened from the Tray. Its steps:
  1. Welcome. If Zpeak is not running from /Applications, it asks the user to move it there first, because permissions and launch at login attach to the app's location.
  2. Accessibility, granted in System Settings. Setup notices the grant itself, so there's no "I did it" button, and it explains how to re-add Zpeak when an update makes macOS forget it.
  3. Microphone, with a live level meter.
  4. Speech model download, in the background with progress.
  5. Try it: Zpeak reads a sample aloud, the user dictates into a test box, and each Hotkey is checked to see that it really reaches Zpeak. A Hotkey that doesn't arrive can be rebound right there.
  6. Done: launch at login is turned on.

  Read Aloud works without finishing Setup. Skills download their models when first turned on, not in Setup.
- **Voices tab**: lists downloadable languages and Voices with a sample, a size, a license and a download button.
- **Tray icon**: idle, speaking (click to stop) and working (a Skill is thinking). Launch at login is on by default.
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

## Skills

Grilled and decided 2026-11-07. Everything runs on the user's Mac; v1 has no Model Provider.

- **Per Mode**: Read Aloud has Translate, Summarize and Explain; Dictation has Translate and Command. Each Skill is turned on or off in Settings. A Skill's model downloads the first time it is turned on, with its size shown first and a pinned SHA-256, like the speech model; nothing new is bundled.
- **Read Aloud Skills** are chosen by Hotkey (translated ⌃⌥L, summarized ⌃⌥M, explained ⌃⌥X), by Pick, or by the Console's "Read: As written / Translated / Summary / Explained" switch. All three speak their result with the matching Language Voice and show it on the Console screen while it is open.
  - **Translate**: detects the Selection's language on the Mac (`whatlang`), translates into the Target Language, or the Fallback Language when it is already in the Target Language.
  - **Summarize**: Short is about three sentences, Longer about a fifth of the Selection (4 to 20); a switch in Settings sets which, Short by default. A Selection already about as short as its summary is read in full, and the Listening Indicator says so. Without the Language Model it is Quick: Rust picks the key sentences (sentence scoring, the first sentence under each heading, boilerplate and repeats dropped) and speaks them, with nothing to download. With the Language Model it is Better: the same Rust step first trims the Selection to its relevant sentences, the Language Model writes the summary from them, and Rust checks and tidies the result before it is spoken, one sentence at a time as each is written. Settings names the two "Quick" and "Better", never the methods. Quick speaks in the Selection's own language, as it cannot translate; Better answers in the Target Language. Summarize is on by default, as Quick needs no download. Decided 2026-11-12.
  - **Explain**: briefly what the Selection is or means, in the Target Language. It needs the Language Model, so it can only be turned on once that is installed.
- **Instructions**: a Dictation whose first word is the Wake Word is carried out instead of typed. "Zpeak", "Z peak" and "Zee peak" match; "speak" does not, so "Speak to Anna…" still types. The check runs on the raw transcript before Cleanup, works from the Console's Record key too, and the Wake Word can be changed in Settings. Without the Wake Word, Dictation types as always.
- **Decision Model**: reads the Instruction and chooses the Skill, then the operation, then its target from a list (installed apps, Shortcuts, languages). At confidence 0.9 or above Zpeak acts; between 0.6 and 0.9 the Picker shows the top three; below 0.6 the Listening Indicator shows "Didn't understand: …" and nothing is typed or run. The thresholds are tuned after the spike ([ADR 0006](adr/0006-laya-decision-model.md)).
- **Command** operations. Nothing deletes, sends or types. Until the Decision Model passes its held-out test with no false actions above 0.9 (ADR 0006), every Command asks first: the Listening Indicator shows what will happen ("Open Safari?") and waits for Enter; Esc cancels. After that they run straight away with no confirmation.
  - **Open**: an app, a file or folder (found with Spotlight), a website, or a web search in the default browser.
  - **Run**: one of the user's Shortcuts, read with `shortcuts list` at launch and when Settings opens; Settings can hide some.
  - **System**: volume up, down and mute, dark mode on and off, lock screen, sleep display. Do Not Disturb has no public API and goes through a Shortcut.
  - **Apps**, each asking for macOS Automation once (a refusal says where to allow it): Music and Spotify (play, pause, next), Safari and Chrome (new tab, open a URL), Finder (new window, show a file), Mail (new message, left open for the user). More apps are added one at a time.
  - **Several matches** ("Zpeak open notes"): an exact app name wins, then the user's Shortcuts, then recently opened files; a close call shows the Picker.
- **Dictation Translate**: once ("Zpeak translate to Spanish: see you on Friday" types "nos vemos el viernes"), or always, with the Console and Settings switch "Type in: Spanish". Only the translation is typed; History, when on, keeps both the spoken and the typed text.
- **Feedback**: the Listening Indicator shows what it heard, then what it is doing ("Opening Safari…"). A miss says what to try ("No app or file called 'Figmo'. Try 'open Figma'."). No spoken replies.
- **Privacy**: Instructions are never logged or kept in History; the log records only timings and which kind of operation ran.
- **Models**: the Decision Model is Laya's decision head on ModernBERT-base, run from Rust through ONNX Runtime and trained on Zpeak's own examples ([ADR 0006](adr/0006-laya-decision-model.md)). Translate uses Mozilla's Firefox translation models (Bergamot), one small model per language pair; it has no Language Model option. Each is checked for licence, quality and speed before it is adopted.
- **Language Model**: one shared setting, "Local language model: off / on", showing its download size (about 2.5 GB) before it downloads with a pinned SHA-256. Turning it on makes Summarize Better, lets Explain be turned on, and adds the model pass to Dictation Cleanup. It is Qwen3-4B-Instruct-2507, Q4_K_M (Apache 2.0, 2.5 GB, no thinking mode), run in process through llama.cpp (MIT, Metal) with the `llama-cpp-2` binding ([ADR 0007](adr/0007-language-model-runtime.md)). mistral.rs, chosen first, was slower, used more memory and could not build beside `laya-onnx`. One model ships, not a choice of sizes: 8B (about 5 GB, about 6 GB of memory) is too heavy for 8 and 16 GB Macs and gains little on three-sentence summaries. Decided 2026-11-12, replacing Qwen2.5 1.5B.
- **Languages**: English with Spanish, French, Italian and Portuguese, the languages both Parakeet and Kokoro cover. Norwegian Dictation needs Whisper (MIT, about 1.5 GB) and comes next; Norwegian Read Aloud waits for a Voice with a licence Zpeak can ship (Piper relies on GPL espeak-ng).

## Dictation

- **Hotkey**: ⌃⌥S by default, rebindable in the same Settings and under the same clash rules as the other Hotkeys. Tap to start and tap again to finish; or hold while talking and release to finish. Esc cancels and types nothing.
- **Microphone**: Automatic by default, or one the user picks in Settings or in Setup's microphone step. Automatic uses the system's default input, except that a closed laptop's built-in mic records only silence, so with the lid shut it takes a headset (USB or Bluetooth) instead. A chosen microphone that is unplugged falls back to Automatic.
- **Listening Indicator**: a small pill at the bottom centre of the screen whose bars follow the voice level. It appears within 50 ms of the Hotkey and never takes focus, so the Insertion Point stays in the user's app.
- **Typing the result**: Zpeak pastes the finished text at the Insertion Point and then puts the user's clipboard back as it was. Besides the Copy button in History, which the user presses, this is the only time Zpeak touches the clipboard; Selection capture still never uses it.
- **Cleanup**: on-device rules always drop filler words and apply the Vocabulary. When the Language Model is on, or a Model Provider is set, a model pass also fixes false starts, repeats, punctuation and Vocabulary words heard as other words, unless the user turns that off. The pass must fit the Dictation budget.
- **Vocabulary**: a list in Settings, enforced in Cleanup. Cleanup fixes the casing ("github" → "GitHub"), joins split words ("z peak" → "Zpeak") and corrects one-letter slips in long words. A word recognised as a different real word ("Zpeak" heard as "steak") needs the model pass, because biasing recognition had no effect on Parakeet (ADR 0004).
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
- [ ] Skills (see Skills above), one slice per branch, each awaiting the user's sign-off:
  1. Laya spike: Rust and ONNX, trained on generated Instructions, accuracy and speed measured on the user's Mac; record in ADR 0006, then stop and report. Done 2026-11-07: the tuned multilingual checkpoint is right 95.8 % of the time when confident, at 74 ms per Instruction on the M4 Max (126 ms on 4 threads), with a 1.2 GB download and about 1 GB in memory (ADR 0006). Follow-up: a Laya head on ModernBERT-base (Apache 2.0, no Gemma tokenizer) is as fast, more accurate and half the download; it is the proposed Decision Model. Open before Commands ship: a larger training set and a held-out set with no false actions above 0.9 (4 in 35 today, all command-word idioms). Accepted by the user 2026-11-07: ModernBERT-base, Commands ask first until the target is met.
  2. Command: Open and Run, the Wake Word, the Picker for close calls, Indicator feedback. Built 2026-11-07 on `commands`, awaiting the user's check from the DMG: every Command asks first (Return or 1–3, Esc cancels); the round 2 model ships, as more generated data made it worse on the held-out set (ADR 0006). The model is hosted as the `decision-model-v1` release (290 MB archive, pinned SHA-256); downloads work once the repository is public. Open: the Command switch in Settings that downloads it (slice 6); until then Commands are on when the model is installed.
  3. Command: System and Apps (Automation). Built 2026-11-07 on `system-apps` (on top of `commands`), awaiting the user's check from the DMG: volume, mute, dark mode (the words decide on or off, as the model mixes them up), lock screen (⌃⌘Q), display sleep, Music and Spotify (both offered when both run), a new Safari or Chrome tab (the one in front), Finder (new window, show a file) and a new Mail message. Open: Mail leaves the To field empty, as finding a person's address needs Contacts access.
  4. Translate in both Modes (Bergamot).
  5. Summarize, taken before Translate because Quick needs no model:
     a. Quick Summarize. Built 2026-11-12 on `summarize` (on top of `system-apps`), awaiting the user's check from the DMG: ⌃⌥M speaks the key sentences (TextRank with lead and section weighting; headings, code, tables, HTML and boilerplate skipped; repeats dropped), and Zpeak's own windows pass the Skill through `read-selection`. Settings saved before it get ⌃⌥M unless those keys are taken. A long text ranks at most 300 sentences (the first, each section's lead and an even spread), so 7,600 sentences take about 115 ms; a Selection of short lines with no sentences is read in full with a hint saying why. `cargo run --example summarize -- file.txt [longer]` prints the result headless. Open: the Short / Longer switch and the summary on the Console screen come with slice 6; list-heavy pages such as a README summarize poorly.
     b. Better Summarize and Explain, with the shared Language Model setting and the Cleanup model pass. Decided 2026-11-12 ([ADR 0007](adr/0007-language-model-runtime.md), accepted by the user): llama.cpp with Qwen3-4B-Instruct-2507, in process through `llama-cpp-2`, which links beside ONNX Runtime and the Decision Model (`examples/llm.rs`); the first sentence comes 0.5–0.85 s after the request for a page, 2.1 s for a long article. Building needs CMake, installing does not. Built 2026-11-12 on `summarize`, awaiting the user's check from the DMG: with the Language Model installed, ⌃⌥M speaks Better's sentences one by one as they are written (one Player, so they run on), the Listening Indicator shows it working until the first audio, pressing again stops it within about 0.2 s, even while the prompt is read, and any failure before the first sentence falls back to Quick. A prompt too long for the 4,096-token context is retried with 30 sentences. Rust tidies each sentence (Markdown, line breaks, quotes, a "Here is…" preamble) and stops the model after three, or six for Longer. The model downloads from Hugging Face at a pinned revision and SHA-256 (`download::LANGUAGE`); until the slice 6 switch, `cargo run --release --example download -- <app models folder> language` installs it, and Better is on whenever it is installed. It unloads after ten idle minutes like the other models. Measured headless through the app's code (`examples/llm.rs`): sentences arrive at 0.6–1.0 s for a page and 2.5–2.8 s for a long article. Better answers in the Selection's own language until a Target Language exists. Explain built the same day on `summarize`, awaiting the same check: ⌃⌥X speaks at most three sentences on what the Selection is or means, streamed the same way; a Selection up to 6,000 characters goes to the model as written (a word, a name or code has no sentences to trim), a longer one is trimmed like Summarize's. Without the Language Model the Listening Indicator says Explain needs it; a failure says "Couldn't explain that". Headless, the first sentence comes 0.3–0.5 s after the request for a word or command. It says "I don't know" for most unknown words, but a made-up word that sounds like a drug or chemical ("Flurbizon") still gets an invented meaning. Open: the Cleanup model pass, timings on a smaller Mac before the trimming limit and budget are fixed, and a held-out set for claims the text does not make.
  6. Console: the Read switch, "Type in", Skills in Settings, Help pages.
- [ ] Later: Model Provider (Cloud key or Ollama) for users who want a bigger model, and the Result Panel for answers shown as text.
- [ ] Later: Norwegian Dictation through Whisper; Norwegian Read Aloud once a Voice with a shippable licence exists; the user's own Commands ("standup" opens a link).
- [ ] Voices tab with downloads from upstream hosts.
- [x] Dictation slice: Hotkey → Listening Indicator → speech model → Cleanup → typed at the Insertion Point, meeting its budget. The user confirmed typing from the installed DMG (2026-11-06); typed 153–307 ms after finishing. The microphone choice (Automatic skips a closed laptop's built-in mic) came out of this check.
- [ ] Dictation: the Cleanup model pass (false starts, phrasing, Vocabulary in context), through the Language Model in Skills slice 5, and later through a Model Provider.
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
