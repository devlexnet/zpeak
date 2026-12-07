# How Zpeak works

Zpeak is a Tauri 2 app: a Rust core does the work, and thin web pages draw the windows ([ADR 0001](adr/0001-tauri-with-rust-core.md)). Both speech models run on the Mac through sherpa-onnx and ONNX Runtime, and so do the Skills' models: the Decision Model through ONNX Runtime, the Language Model through llama.cpp and translation through fxtranslate. Words in **bold** are terms from the [glossary](../GLOSSARY.md).

## The parts

```mermaid
flowchart LR
    subgraph mac["macOS"]
        apps["Any other app"]
        ax["Accessibility API"]
        pb["Pasteboard"]
        audio["Mic and speakers"]
    end

    subgraph core["Rust core (src-tauri/src)"]
        hotkey["hotkey.rs, mouse.rs<br/>Hotkeys"]
        sel["selection.rs<br/>Selection capture"]
        ra["read_aloud.rs<br/>Read Aloud"]
        pron["pronounce.rs<br/>Pronunciations and respelling"]
        voice["voice.rs, voices.rs<br/>Kokoro Voice"]
        player["player.rs<br/>playback, pause, volume"]
        dict["dictation.rs<br/>Dictation"]
        mic["mic.rs<br/>microphone"]
        rec["recognizer.rs<br/>Parakeet"]
        clean["cleanup.rs<br/>Cleanup and Vocabulary"]
        paste["paste.rs<br/>typing the result"]
        store["settings.rs<br/>settings.json"]
        hist["history.rs<br/>history.sqlite"]
    end

    subgraph ui["Web views (src, *.html)"]
        console["Console"]
        setup["Setup"]
        ind["Listening Indicator"]
    end

    apps -.->|Hotkey| hotkey
    hotkey --> ra
    hotkey --> dict
    ra --> sel --> ax --> apps
    ra --> pron --> voice --> player --> audio
    dict --> mic --> audio
    dict --> rec --> clean --> paste --> pb --> apps
    dict --> hist
    ra --> hist
    console <--> core
    setup <--> core
    dict --> ind
    store --- ra
    store --- dict
```

The core owns everything that must be fast or touches the system. The web views only show state and send commands (`invoke`); the core pushes events back (levels, status, which view to show).

## Read Aloud

```mermaid
sequenceDiagram
    actor User
    participant HK as Hotkey
    participant RA as read_aloud.rs
    participant Sel as selection.rs
    participant Pr as pronounce.rs
    participant K as Kokoro (voice.rs)
    participant P as player.rs

    User->>HK: presses ⌃⌥R with text marked
    HK->>RA: trigger
    RA->>Sel: capture the Selection
    Sel-->>RA: text (Accessibility, or Ghostty's selection)
    RA->>Pr: apply Pronunciations
    loop each sentence
        RA->>K: respell unknown words, synthesise
        K-->>P: samples
        P-->>User: audio (first sound ≈ 300 ms)
    end
    User->>HK: presses again
    HK->>RA: stop
```

- **No Selection** shows a hint and does nothing; the clipboard is never read unless the user turned on Read what I just copied (a copy from the last 10 seconds).
- The first sentence is cut short so the first audio comes sooner ([ADR 0003](adr/0003-performance-budget.md)).
- Kokoro skips words missing from its lexicon, so `pronounce::respell` spells out numbers, splits "GitHub" into "Git Hub" and spells what is left ([ADR 0002](adr/0002-bundled-neural-voices.md)). The user's Pronunciations run before that, on the text as written.

## Dictation

```mermaid
sequenceDiagram
    actor User
    participant HK as Hotkey
    participant D as dictation.rs
    participant M as mic.rs
    participant R as Parakeet (recognizer.rs)
    participant C as cleanup.rs
    participant T as paste.rs
    participant H as history.rs

    User->>HK: taps ⌃⌥S (or holds it)
    HK->>D: press
    D->>M: start recording
    D-->>User: Listening Indicator within 50 ms
    loop while talking
        D->>R: decode at long pauses
    end
    User->>HK: taps again (or lets go)
    D->>R: decode the last stretch
    R-->>D: raw text
    D->>C: drop fillers and repeats, apply the Vocabulary
    C-->>D: clean text and the list of changes
    D->>T: paste at the Insertion Point, restore the clipboard
    D->>H: save the entry, only if History is on
```

- Audio is never saved; the recording is dropped once it is text.
- Typing takes about 150–300 ms after the user finishes ([ADR 0004](adr/0004-on-device-speech-recognition.md)).

## Skills

Skills are extra things the two Modes can do, each switched in Settings → Skills (`skills.rs`). A Skill that is off has no Hotkey, and one whose model is missing offers the download.

```mermaid
flowchart LR
    sel["Selection"] --> sum["summarize.rs<br/>Quick Summarize (TextRank)"] --> voice["Kokoro Voice"]
    sel --> lm["language_model.rs<br/>Qwen3 4B via llama.cpp"]
    lm -->|"Better summary, Explain"| voice
    sel --> tr["translate.rs<br/>fxtranslate, Firefox models"]
    tr -->|"into English"| voice
    tr -->|"other languages"| con["Console screen"]
    dict["Dictation text"] -->|"'Zpeak, …'"| ins["instruction.rs<br/>Decision Model"] --> cmd["command.rs<br/>Open, Run, System, Apps"]
    dict -->|"'translate to …', Type in"| tr2["translate.rs"] --> typed["typed at the cursor"]
```

- **Summarize** picks key sentences with no model; with the Language Model on it writes the summary instead, spoken sentence by sentence as it is written ([ADR 0007](adr/0007-language-model-runtime.md)).
- **Explain** asks the Language Model for two or three sentences.
- **Translate** detects the language (whatlang) and translates with Firefox's models, through English when neither side is English ([ADR 0008](adr/0008-translation-engine.md)).
- **Commands**: the Decision Model picks the operation and rules find the target; every Command asks first ([ADR 0006](adr/0006-laya-decision-model.md)). Instructions are never logged or kept in History.

## Vocabulary and Pronunciations

The two lists work at opposite ends, so they never affect each other:

```mermaid
flowchart LR
    subgraph D["Dictation: you speak, Zpeak types"]
        speech["'zee peak'"] --> parakeet["Parakeet hears<br/>'z peak'"] --> vocab["Vocabulary<br/>fixes spelling"] --> typed["types 'Zpeak'"]
    end
    subgraph R["Read Aloud: Zpeak reads, you hear"]
        text["'Zpeak'"] --> pron["Pronunciations<br/>fix sound"] --> kokoro["Kokoro says<br/>'speak'"]
    end
```

## Where data lives

| What | Where | When |
|---|---|---|
| Settings | `~/Library/Application Support/net.devlex.zpeak/settings.json` | Always |
| History and Pronunciation use counts | `~/Library/Application Support/net.devlex.zpeak/history.sqlite` | History when turned on; counts once a Pronunciation is used ([ADR 0005](adr/0005-history-in-sqlite.md)) |
| Speech model | `~/Library/Application Support/net.devlex.zpeak/models/` | Downloaded in Setup |
| Skill models (Language Model, Decision Model, translation) | `~/Library/Application Support/net.devlex.zpeak/models/` | Downloaded from Settings → Skills, or when a language is first used |
| Kokoro Voice | Inside the app, `Contents/Resources/models/` | Bundled |
| Log | `~/Library/Logs/net.devlex.zpeak/Zpeak.log` | Timings and errors, never text |

## Memory and speed

Every model loads on first use and unloads after ten idle minutes (`cache.rs`; the translation worker keeps its own timer), and the Console's web view is created when opened and freed when closed, so an idle Zpeak stays small. The budgets are in [ADR 0003](adr/0003-performance-budget.md); the core logs a timing line for every Read Aloud and Dictation.
