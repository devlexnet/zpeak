# Zpeak

A desktop app living in the Tray that acts on text the user has marked in any other app: reading it aloud, explaining it, or translating it.

## Language

### Triggering

**Tray**:
Zpeak's home: the menu bar icon on macOS, the system tray icon on Windows and Linux. Settings are reached from here.
_Avoid_: Toolbar, taskbar

**Selection**:
The text the user has marked in another app at the moment a Hotkey is pressed.
_Avoid_: Highlight, marked text, clipboard

**Action**:
One thing Zpeak can do with the Selection. Each Action can be enabled or disabled; a disabled Action has no Hotkey and does not appear in the Picker.
_Avoid_: Option, command, feature

**Hotkey**:
A global key combination bound to exactly one Action, rebindable by the user.
_Avoid_: Shortcut, keybinding, short key

**Primary Action**:
The Action bound to the simplest default Hotkey; Read Aloud out of the box.
_Avoid_: Default option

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

**Language Voice**:
The Voice the user has chosen for one language; Read Aloud picks the Language Voice matching the Selection's detected language.
_Avoid_: Default voice
