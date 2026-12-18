# Zpeak

A desktop app living in the Tray that reads text the user has marked in any other app aloud, types what the user says into any other app, and carries out what the user tells it to do, all on the user's own machine.

## Language

### Triggering

**Setup**:
The guided steps that get Zpeak ready on first launch: permissions, the speech model, and a check that each Hotkey works.
_Avoid_: Wizard, onboarding, installer

**Tray**:
Zpeak's home: the menu bar icon on macOS, the system tray icon on Windows and Linux. The Console, Settings and Help are opened from here.
_Avoid_: Toolbar, taskbar

**Selection**:
The text the user has marked in another app at the moment a Hotkey is pressed.
_Avoid_: Highlight, marked text, clipboard

**Mode**:
One of the two directions Zpeak works in: Read Aloud (text becomes speech) or Dictation (speech becomes text).
_Avoid_: Action, function, feature

**Skill**:
One thing a Mode can do beyond its plain job, turned on or off by the user. Read Aloud's Skills are Translate, Summarize and Explain; Dictation's are Translate and Command. A Skill that is off has no Hotkey and is never chosen.
_Avoid_: Tool, plugin, add-on, Action

**Hotkey**:
A global key combination, or an extra mouse button (middle or side, optionally with modifier keys), bound to exactly one Mode, Skill or Pick, or to turning Zpeak off and on, rebindable by the user.
_Avoid_: Shortcut, keybinding, short key

**Console**:
Zpeak's one window, styled as broadcast equipment, opened from the Tray. It holds Read Aloud and Dictation controls on its main panel, and History, Pronunciations, Settings and Help as views of their own. It never opens by itself.
_Avoid_: Main window, player, mini player, dashboard, app window

### Read Aloud

**Read Aloud**:
The Mode that speaks the Selection using the matching Language Voice, as written or through one of its Skills.
_Avoid_: Speak, TTS, read up

**Summarize**:
The Read Aloud Skill that speaks a short summary of the Selection instead of all of it.
_Avoid_: Shorten, TL;DR, digest

**Explain**:
The Read Aloud Skill that tells the user, aloud, what the Selection is or means.
_Avoid_: Define, look up, ask what it is

**Pick**:
Opening the Picker from its own Hotkey.
_Avoid_: Ask for option, menu mode

**Picker**:
The small numbered chooser at the mouse cursor. Pick shows the Read Aloud Skills that are on; an unclear Instruction shows its closest matches.
_Avoid_: Menu, popup, option dialog

**Result Panel**:
A floating panel near the cursor for answers shown as text rather than spoken.
_Avoid_: Popup, tooltip, notification

### Languages

**Translate**:
The Skill, in both Modes, that renders text in the Target Language, or the Fallback Language if it is already in the Target Language. In Read Aloud it speaks the translated Selection; in Dictation it types the translation of what the user said.
_Avoid_: Convert

**Target Language**:
The language Translate renders into, and the language Explain and Summarize answer in.
_Avoid_: Output language, destination language

**Fallback Language**:
The language Translate uses instead when the Selection is already in the Target Language.
_Avoid_: Secondary language

### Intelligence

**Decision Model**:
The model on the user's machine that reads an Instruction and chooses what to do with it: the Skill, the operation and its target.
_Avoid_: Router, classifier, AI, LLM

**Language Model**:
The one small model Zpeak runs itself, downloaded when the user turns it on, that writes Better summaries, Explains and does Cleanup's model pass.
_Avoid_: LLM, AI, Quality mode

**Model Provider**:
An optional outside source of answers for Skills, for users who want a bigger model than the ones Zpeak runs itself: Cloud (a remote service using the user's own key) or an existing local server such as Ollama.
_Avoid_: AI backend, LLM, engine

### Speech

**Voice**:
One specific speaking voice the user can choose for Read Aloud.
_Avoid_: Speaker, TTS model

**Voice Provider**:
A source of Voices: Bundled (shipped with Zpeak, English), Downloaded (fetched on demand from within Zpeak), or System (the operating system's own voices).
_Avoid_: Engine, TTS backend

**Pronunciation**:
A word or phrase and how Read Aloud should say it, written as a sounds-like spelling ("Zpeak" said as "speak"). Pronunciations change only what is heard, never what is typed.
_Avoid_: Dictionary, lexicon, Vocabulary

**Language Voice**:
The Voice the user has chosen for one language; Read Aloud picks the Language Voice matching the Selection's detected language.
_Avoid_: Default voice

### Dictation

**Dictation**:
The Mode that turns what the user says into text typed at the Insertion Point, or into an Instruction when it begins with the Wake Word. It never reads the Selection.
_Avoid_: Transcribe, voice typing, speech-to-text

**Wake Word**:
"Zpeak" said as the first word of a Dictation, marking it as an Instruction rather than text to type.
_Avoid_: Hotword, trigger word, keyword

**Instruction**:
A Dictation that begins with the Wake Word. Zpeak carries it out instead of typing it, for example "Zpeak open Safari" or "Zpeak translate to Spanish: see you on Friday".
_Avoid_: Voice command, intent, prompt, request

**Command**:
The Dictation Skill that carries out Instructions on the user's machine: opening apps, files, websites and searches, running the user's Shortcuts, changing system settings such as volume, and controlling other apps.
_Avoid_: Operation, macro, automation, action

**Insertion Point**:
The place in the focused app where typed text would appear when Dictation finishes.
_Avoid_: Cursor, caret, text field

**Listening Indicator**:
The small animated overlay that shows Dictation is hearing the user, moving with their voice.
_Avoid_: Recorder, popup, waveform window

**Cleanup**:
The step that turns raw dictated speech into the text the user meant: dropping filler words such as "uh" and "um", false starts and repeats, and fixing punctuation.
_Avoid_: Post-processing, formatting, polish

**Vocabulary**:
The user's own list of words and names that Dictation must spell exactly as written. Vocabulary is about spelling for Dictation; Pronunciation is about sound for Read Aloud.
_Avoid_: Glossary, dictionary, custom words

**History**:
The user's opt-in, searchable record of past Dictations: the typed text, when and where it was typed, and what Cleanup changed. It never holds audio, and Read Aloud is never recorded in it.
_Avoid_: Log, transcript archive, recordings
