# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Dictation languages**: add any of 100 languages in Settings → Dictation → Languages. Parakeet's 25 European languages, English among them, are built in; the rest (Norwegian, Japanese, Turkish and others) use OpenAI's Whisper, a 770 MB download. Choose the Dictation Hotkey's language in Settings or the menu-bar menu, or let it detect the language: it listens to your first seconds, so English stays as fast as before and Whisper takes over only for its languages. A second Hotkey (⌃⌥N) dictates in your second language.

- **Turn Zpeak off and on** with a Hotkey (⌃⌥Z), from the menu-bar menu or with the power key in the Console. Off, Zpeak never opens the microphone, Voice Phrases included, and its other Hotkeys go back to your apps; the menu-bar icon is struck through. A Dictation going on is typed first. It stays off, also after a restart, until you turn it on.
- **Corrections said aloud**: "Meet at 3, no wait, 4" types "Meet at 4" (numbers, days and months). "Scratch that" takes back the sentence before it, or erases the phrase just typed while you talk.
- **Line breaks and lists**: "new line" and "new paragraph", and three or more sentences opened by "First", "Second", "Third" (or "Number one", …) become a numbered list.
- **Writing style per app** in Settings → Dictation: Formal, Casual (no full stop at the end) or Very casual (also no capitals starting sentences), for Messages, Mail, Terminals and everything else. Messages starts as Casual, the rest as Formal.
- **Names from the screen**: Dictation spells names and terms like the text around your cursor. It is read on your Mac when Dictation starts and never saved. Not in terminals that share no text, such as Ghostty.
- **Learns words you correct**: fix a word Zpeak typed within about a minute and it joins your Vocabulary, with a hint saying so. Ordinary English words never do. English Dictations only.
- Setup asks about both, and about tidying each Dictation on this Mac: with Zpeak's own language model (a 2.5 GB download, now also in Settings → Dictation) or one in Ollama. Off by default. A Model Provider gets the text around your cursor only if you turn on "Send nearby text too".
- **Pronunciations in phonemes**: write them between slashes ("/ˈɔɪnəs/") when a sounds-like spelling doesn't get there.
- **Transcribe Again** in the menu-bar menu, and in the Console for when a notch hides the icon: the last Dictation with speech is kept in memory (never on disk, and only until the next one), so when it made no words or failed, you can transcribe it again instead of saying it all again. It tries Whisper too when it is downloaded. Failure hints point to it.

### Changed

- English questions end with a question mark even when said flat: "what is left to build" types "What is left to build?". A short sentence is also heard as a whole before typing, so a question cut by a pause keeps its sense.
- Email and web addresses said aloud are written as addresses: "anna at example dot com" types anna@example.com, "example dot com slash docs" types example.com/docs.
- While you dictate, the Listening Indicator keeps showing your last two sentences until you finish, instead of clearing at each pause as the words are typed.

### Fixed

- Dictation never ends with "Didn't catch that" while there was sound to hear without trying once more: when no words came out, all of the recording is decoded again before giving up, and if that makes no words either, the hint says so and that the recording is kept for Transcribe Again.
- While you talk, the Listening Indicator warns "Hearing sound but no words" once two phrases in a row had sound but made no words, so you can stop and check the microphone instead of losing a long thought.
- Steady talking, or talking over steady background sound, is no longer taken for silence and skipped: a phrase this loud is always decoded.
- A failed Whisper download shows its error under the Whisper row in Settings → Dictation → Languages, where you pressed Download, instead of under the Skills further down.
- History search finds "Tromsø" when you type "tromso", "Ærlend" for "aerlend" and "Straße" for "strasse", as it already found "café" for "cafe". Past entries are indexed again the first time History opens.
- Starting and stopping Dictation without saying anything, or saying only the stop phrase, ends quietly instead of saying "Didn't catch that".
- Dictation no longer refuses to type with "a key was still held down" when no key is: a modifier that macOS still reports as down but that hasn't changed for 2.5 s is taken as stuck. When a key really is held, the hint names it.
- Dictation without the Accessibility permission no longer looks typed while nothing arrives: the text goes on the clipboard and the Indicator says why.
- Cleanup no longer drops words that look like English fillers from other languages: Norwegian and Danish "er", Portuguese "um".
- The Skills section no longer stops drawing its controls when it opens before Settings has loaded.

## [0.1.0] - not yet released

First public release, for macOS on Apple Silicon. Read Aloud speaks American and British English, Spanish, French, Italian and Brazilian Portuguese; Dictation understands English.

### Added

- **Read Aloud**: mark text in any app and press a Hotkey to hear it with a bundled Kokoro neural Voice; press again to stop. Works in Ghostty through its selection.
- **Spanish and Portuguese Voices**: Read Aloud speaks Spanish and Portuguese text, and translations into them, with Kokoro's Spanish (Castilian) and Brazilian Portuguese Voices, using Zpeak's own pronunciation rules: no extra download, and names, numbers and new words are spoken too.
- **Dictation**: tap or hold a Hotkey and talk; on-device Parakeet speech recognition types the text at the cursor, after Cleanup drops filler words and repeats and applies the Vocabulary.
- **Console**: a window in the style of 1980s broadcast gear, with Read Aloud and Dictation controls, a live waveform and level meter, Voice and microphone choice, and volume. "Play reads" plays the text box as written, as a Summary, Explained or Translated, and shows the result on the screen as it is spoken.
- **Pronunciations**: tell Read Aloud how to say a word or name.
- **History** (opt-in): searchable past Dictations with what Cleanup changed, retention of 7 days to forever, export to a text file.
- **Setup**: permissions, microphone check, speech model download, and a check that each Hotkey reaches Zpeak. The Accessibility and microphone prompts open when their step does, Setup comes forward once a permission is granted, and one click on Continue is enough after coming back from System Settings, even before Setup has noticed the grant. macOS's Accessibility prompt no longer appears at launch, before the step that explains it. The Hotkey check lists only the Hotkeys that are on, and closing Setup midway gives the Hotkeys back.
- **Help** inside the Console: getting started, FAQ, troubleshooting, Voices and models, what each Skill does and needs, Pronunciations, privacy and data locations.
- Hotkeys can be any key combination or an extra mouse button.
- Opening Zpeak while it runs brings the running one forward instead of starting a second copy.
- **Type as I speak**: Dictation types each phrase when you pause, and shows the words not typed yet inside the Listening Indicator. On by default; off in Settings → Dictation.
- The Listening Indicator can sit at the bottom or top centre or in any corner of the screen (Settings → Dictation). Its bars are green while listening and blue while working.
- **Voice Phrases** (opt-in): say "Zpeak start" and "Zpeak stop" (or "end", or "done") to start and finish Dictation, "Zpeak read" to hear the marked text and "Zpeak stop" to stop it. The phrases can be changed. A small on-device keyword spotter (18 MB download) listens while it is on. Setup offers it in its own step and ticks off each phrase as it hears it, with a practice box for the dictated words.
- The menu-bar icon shows what Zpeak is doing: its speed lines pulse while it speaks, and dots fill in while a Skill thinks or Dictation finishes. Click it to stop speaking.
- The Vocabulary's fix for one-letter slips never rewrites a real English word: with "Docker" in the Vocabulary, "locker" stays "locker".
- **Updates**: Zpeak checks GitHub once a day for a newer version and offers it in the menu-bar menu; choosing it installs the signed update and restarts. Turn it off in Settings → Updates.
- **French and Italian speech**: Read Aloud reads French and Italian text, and translations into them, with Kokoro's French and Italian Voices and Zpeak's own pronunciation rules, as for Spanish and Portuguese.
- **British Voices**: four female and four male British English Voices, reading with British pronunciation from Kokoro's British lexicon, in the one bundled model.
- **Voices** in the Console lists every Voice by language with a sample, and lets you choose your English Voice.
- **Read what I just copied** (opt-in, Settings → Read Aloud): when nothing is marked, Read Aloud reads what you copied in the last 10 seconds, for terminal programs such as herdr or tmux that copy their own selection.
- **Model Provider** (Settings): Ollama on this Mac, Anthropic, or any OpenAI-compatible endpoint. It can tidy each Dictation (false starts, misheard Vocabulary words), guarded so it never types something you didn't say, and answer Summarize and Explain, with the answer also shown as text in the Result Panel next to the cursor. API keys live in the Keychain.
- **Your own Commands**: give a phrase something to do in the Console's Commands view (open a link, an app or a file, run a Shortcut, or type a piece of text), then say "Zpeak, standup". They work without the Decision Model.
- Setup's last step asks whether Zpeak may check for a new version once a day.
- Dictation waits for you to let go of ⌃, ⌥, ⇧ and ⌘ before it pastes, so the end of a held-Hotkey Dictation can't turn into another shortcut.
- Dictation never drops what you said without saying so. Text it can't type goes on the clipboard, with a hint. If the microphone stops sending sound, Dictation finishes with what it heard. **Paste Last Dictation** in the menu types the last Dictation again; it's kept in memory only, even with History off.

### Skills

Each is optional and runs on the Mac; turn them on or off, and download their models with progress and cancel, in **Settings → Skills**. A Skill that is off has no Hotkey.

- **Summarize**: mark text and press ⌃⌥M to hear its key sentences instead of all of it, with nothing to download. With the Language Model installed (2.5 GB), it speaks a written summary instead, starting about half a second after the Hotkey for a page. Short or Longer, set in Settings.
- **Explain**: with the Language Model installed, mark a word, a name, a sentence or a command and press ⌃⌥X to hear briefly what it is or means.
- **Translate**: mark text and press ⌃⌥L to translate it between English, Spanish, French, Italian and Portuguese, with Firefox's translation models (about 48 MB per language, downloaded on first use). Translations are spoken in all five languages. In Dictation, "Zpeak, translate to Spanish: …" types the rest in Spanish, and the Console's Type in switch translates every Dictation.
- **Commands**: start a Dictation with "Zpeak" and the rest is carried out instead of typed: open an app or a file, change the volume, run one of your Shortcuts, start an email to someone in your Contacts. Every built-in Command asks first (Return to go ahead, Esc to cancel) and none deletes, sends or types anything. The built-in ones use Zpeak's Decision Model (290 MB), downloaded when Commands is turned on; your own Commands need no download.

[Unreleased]: https://github.com/devlexnet/zpeak/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/devlexnet/zpeak/releases/tag/v0.1.0
