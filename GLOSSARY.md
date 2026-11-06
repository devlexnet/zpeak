# Zpeak

A desktop app living in the Tray that acts on text the user has marked in any other app (reading it aloud, explaining it, or translating it) and types what the user says into any other app.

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

**Action**:
One thing Zpeak can do with the Selection. Each Action can be enabled or disabled; a disabled Action has no Hotkey and does not appear in the Picker.
_Avoid_: Option, command, feature

**Hotkey**:
A global key combination, or an extra mouse button (middle or side, optionally with modifier keys), bound to exactly one Action or to Dictation, rebindable by the user.
_Avoid_: Shortcut, keybinding, short key

**Primary Action**:
The Action Zpeak is chiefly for; Read Aloud out of the box.
_Avoid_: Default option

**Console**:
Zpeak's one window, styled as broadcast equipment, opened from the Tray. It holds Read Aloud and Dictation controls on its main panel, and History, Pronunciations, Settings and Help as views of their own. It never opens by itself.
_Avoid_: Main window, player, mini player, dashboard, app window

### Actions

**Read Aloud**:
The Action that speaks the Selection using the matching Language Voice.
_Avoid_: Speak, TTS, read up

**Explain**:
The Action that tells the user what the Selection is or means.
_Avoid_: Define, look up, ask what it is

**Translate**:
The Action that renders the Selection in the Target Language, or the Fallback Language if it is already in the Target Language.
_Avoid_: Convert

**Pick**:
The Action that opens the Picker. It is an ordinary Action with its own Hotkey, not a mode.
_Avoid_: Ask for option, menu mode

**Picker**:
The small chooser shown by Pick, listing the other enabled Actions for the current Selection.
_Avoid_: Menu, popup, option dialog

**Result Panel**:
The floating panel near the cursor where Explain and Translate show their answer.
_Avoid_: Popup, tooltip, notification

### Languages

**Target Language**:
The language Translate renders into, and the language Explain answers in.
_Avoid_: Output language, destination language

**Fallback Language**:
The language Translate uses instead when the Selection is already in the Target Language.
_Avoid_: Secondary language

### Intelligence

**Model Provider**:
The source of answers for Explain and Translate: either Cloud (a remote service using the user's own key) or Local (a model running on the user's machine).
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
Turning what the user says into text typed at the Insertion Point. It has its own Hotkey but is not an Action: it never reads the Selection and never appears in the Picker.
_Avoid_: Transcribe, voice typing, speech-to-text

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
