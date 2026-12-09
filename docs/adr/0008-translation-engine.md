# fxtranslate and Firefox's translation models for Translate

Status: accepted (2026-11-13) by the user, with option 1 then 2 under Speaking a translation; Spanish speech built 2026-11-17.

Translate turns a Selection or a Dictation into another language on the Mac (SPEC → Skills). The spec chose Mozilla's Firefox translation models (Bergamot) and asked for them to be checked for licence, quality and speed before adoption. Bergamot's own engine is C++ (marian), built with CMake, and has no maintained Rust binding; the alternatives were writing that binding, CTranslate2 through `ct2rs` with OPUS-MT models (also C++ and CMake, models 75–300 MB a pair), or running OPUS-MT through ONNX Runtime with a hand-written decoding loop.

## Decision

Use [`fxtranslate`](https://crates.io/crates/fxtranslate) (MPL-2.0), a Rust port of Firefox's translation engine by Greg Tatum of Mozilla's translations team, released 2026-07 and at 0.5.0 since 2026-10-04. It runs the same models as Firefox, checked against the C++ engine opcode by opcode, and uses the same int8 matrix kernel (gemmology). The only native code is that kernel, built by the `cc` crate with the system compiler: no CMake, no second runtime. Its own benchmark puts it at 0.96× native marian's speed with half its memory.

Use Firefox's models (MPL-2.0, `mozilla/translations`), the latest version of each pair, hosted by Zpeak: fxtranslate's README asks embedders not to rely on Firefox's CDN, which is provisioned for Firefox only. Each direction is a separate download (`en → es` and `es → en` are two models), downloaded the first time a language is used, with its size shown first and a pinned SHA-256, like the other models.

## Spike

`src-tauri/examples/translate.rs` loads the Decision Model (ONNX Runtime) and the Language Model (llama.cpp) first, then fxtranslate, in the app's own binary. Apple M4 Max, release build, single thread, models memory-mapped.

- **Links and runs beside both other runtimes**: one binary, no symbol clashes, the Decision Model and the Language Model both answer before and after.
- **Size**: 36–37 MB a direction as downloaded (model 31.6 MB, vocabulary 0.8 MB, plus a 4.2 MB word list the engine does not use). English with Spanish, French, Italian and Portuguese both ways is eight models, about 295 MB. Norwegian Bokmål has both directions too (22 MB each), for later.
- **Speed**: loading takes 7–10 ms. A 6-word Selection translates in 5–11 ms, 15–19 words in 12–21 ms, a 43-word paragraph in 43–62 ms. Translate adds nothing a user would notice to Read Aloud's budget.
- **Memory**: the first pair adds about 80 MB, a second about 2 MB.

## Quality

Fluent and mostly faithful on everyday text, with the errors expected of a 30 MB model:

- "Press the Hotkey again to stop" → "Presione la tecla de acceso rápido de nuevo para detener." · "Pressione a tecla de atalho novamente para parar." Good; French kept "le Hotkey".
- "The meeting has been moved to Thursday at 3 pm…" → correct in all four, with "15 heures" and "15 horas".
- The honey-bee paragraph: "wax combs" became hair combs in all four ("peines de cera", "peignes de cire", "pettini", "pentes"); French called nestmates "nichons", a vulgar word, and Italian has a grammar slip ("Le api vive"). Rare words and idioms are the weak spot.
- Software text: "the build keeps failing" → "la construcción sigue fallando", a literal reading; "squash commits" → "aplastar", "écraser".
- Spanish and French into English were clean: "I'd like a cup of coffee, please, and the bill."

**A decoding bug**: characters outside a model's vocabulary come back as SentencePiece byte pieces, so "HEAD~3" became "HEAD<0x7E>3". fxtranslate's `Vocab::decode` (`src/spm.rs`) skips the byte-fallback step when joining pieces. Zpeak must turn `<0xNN>` runs back into UTF-8 bytes after translating, and the bug should be reported upstream.

## Speaking a translation

The bundled Kokoro can't speak Spanish, French, Italian or Portuguese as Zpeak runs it. Kokoro has voices for them, but turning text into sounds needs a pronunciation source, and Zpeak ships only Kokoro's English and Chinese lexicons, because sherpa-onnx's other route is espeak-ng, which is GPL (ADR 0002). Dictation Translate is unaffected: it only types. The SPEC's Languages line ("the languages both Parakeet and Kokoro cover") overstated what Zpeak can speak.

Options for Read Aloud Translate:

1. **Translate in Dictation only first** and show a Read Aloud translation as text in the Console, until a pronunciation source exists.
2. **Build lexicons for Kokoro** from [ipa-dict](https://github.com/open-dict-data/ipa-dict) (MIT: Spanish, French, Brazilian Portuguese, Norwegian Bokmål; no Italian), mapped onto Kokoro's phonemes, with spelling rules for words it lacks. Spanish and Italian spelling is regular enough for rules alone; French is not. A project of its own, to be measured by ear.
3. **Generate lexicons offline with espeak-ng** for a large word list and ship only the output. The generated data is probably not GPL-covered, but that is a legal judgement the project should not make on its own.

Chosen: 1 now, 2 as its own slice, starting with Spanish.

### Spanish, measured (2026-11-13)

`src-tauri/src/spanish.rs` turns Spanish spelling into the phonemes Kokoro's Spanish Voices were trained on (Castilian, as espeak-ng writes it): stress from the written accent or the penultimate/last rule, diphthongs and hiatus, soft b, d and g between vowels, the tap and the trill, c and z as θ, ll as ʎ, n before velars and lips. Rules alone, no dictionary. `examples/spanish.rs` measures it:

- **Against ipa-dict** (es_ES, 595,896 words, sounds only, since ipa-dict marks stress only on written accents): 97.9% agree. Most of the rest is "n" before "f" or "ch", which ipa-dict writes as a lip or palatal n and espeak-ng doesn't.
- **Spoken**: seven everyday sentences with `ef_dora` and `em_alex` through a Kokoro lexicon of all 596k words (22 MB). Parakeet, which understands Spanish, transcribed them back: 86 of 87 and 87 of 87 words, the one miss being "sesenta" written as "60".
- **Gaps for the app**: Kokoro keeps "¿" and "¡" on a word and then skips it as unknown, so they are removed first; words outside the lexicon (names, foreign words) are skipped by sherpa-onnx, so the app must add the Selection's own words to the lexicon or spell them; numbers need Spanish words, not the English ones Zpeak's respelling writes.

The user listened to both files and accepted them (2026-11-17).

### Spanish in Read Aloud (2026-11-17)

No lexicon after all: sherpa-onnx 2.0 takes phonemes directly (`GenerationConfig::phoneme_codepoints`), so `Voice::speak_spanish` turns each sentence into phonemes with `spanish::sentences` and hands them to Kokoro. That closes all three gaps at once: no 22 MB word list to build or download, no word is ever unknown (names and new words go through the rules: "Jennifer" is read as a Spanish reader would), and "¿", "¡" and other marks are simply not passed on. Numbers become Spanish words ("60.000" sesenta mil, "3,5" tres coma cinco, "21 personas" veintiuno, "15 %" quince por ciento).

- **Spoken**: the seven sentences plus one with a year, numbers, a decimal, a percentage and an English name. Parakeet heard all 103 words from `em_alex`; from `ef_dora` every sentence without digits came back exact, and in the numbers sentence it wrote the numbers as words and heard "tres coma cinco euros" as "tres comos".
- **Speed**: about 0.15 s of synthesis per second of speech on the M4 Max; a sentence is synthesised whole, so the first audio of a short first sentence comes after roughly 0.4–0.6 s, more than English's 300 ms budget (ADR 0003).
- **In the app**: translations into Spanish are spoken with the Spanish Voice of the English Voice's gender (`ef_dora` or `em_alex`), and so is a Selection of four or more words that whatlang says is Spanish, read as written or as a Quick Summary. Pronunciations are English respellings and are not applied to Spanish.

### Portuguese, measured (2026-11-18)

Portuguese next, not Italian: Kokoro's Portuguese Voices (`pf_dora`, `pm_alex`, `pm_santa`) are Brazilian, its phonemes include the nasal tilde, and ipa-dict has a pt_BR list to measure against, with stress on every word. Italian has no ipa-dict list, and its spelling marks neither third-to-last stress ("musica", "telefono") nor open and closed e and o.

`src-tauri/src/portuguese.rs` turns Brazilian Portuguese spelling into phonemes the same way: stress from the written accent, then the tilde, then the ending (a, e, o, am, em, ens: next to last; otherwise last); falling diphthongs and the hiatus before a closing consonant ("ru-im", "a-in-da"); nasal vowels before m and n and the final nasal diphthongs ("falam", "bem", "não", "mãe"); "ti" and "di" as ʧi and ʤi; final e and o reduced to ɪ and ʊ; l at a syllable's end as w; the strong r; s, x, c, g and qu in context. Text splitting, numbers, pauses and dropped marks are shared with Spanish (`spoken.rs`); the number words are Portuguese ("dois mil e vinte e seis", "três vírgula cinco"). Rules alone, no dictionary.

- **Against ipa-dict** (pt_BR, 95,933 words; 2,411 refused for letters outside Portuguese): stress agrees on 97.3%, sounds on 81.2%, counting nasal ã and ɐ̃ and Rio's ʃ before a consonant as notation. Most of the rest can't come from spelling: whether a stressed e or o is open ("lobos", "janela"), and x as ks ("táxi"). Some is ipa-dict's own: "argentina" with a hard g, "afídeo" without ʤi.
- **Spoken**: seven everyday sentences and one with a year, numbers, a decimal, a percentage and an English name. Parakeet heard 97 of 99 words from `pf_dora` and 96 of 99 from `pm_alex`, writing "sessenta mil", "dois mil e vinte e seis" and "três vírgula cinco" as figures. The misses: "o" before "carteiro" and "15 %" heard as "1%" (`pf_dora`), "abelhas" heard as "abélias" (`pm_alex`).
- **Speed**: as Spanish, about 0.15 s of synthesis per second of speech.
- **In the app** (accepted by the user after listening, 2026-11-18): as Spanish, with `pf_dora` or `pm_alex` by the English Voice's gender. `pm_santa` is not used.

Italian and French followed on 2026-12-07, the same way (`italian.rs`, `french.rs`), with no word list to measure against, so measured only by Parakeet hearing the speech back (`examples/french_italian.rs`, six sentences each, one with a year, numbers and a decimal):

- **Italian**: c, g and sc soften before e and i; gn, gli, qu and z are single sounds; s between vowels or before a voiced consonant is z; doubled letters stay long. Stress falls on the second-to-last syllable unless a final accent says otherwise, so words stressed earlier ("telefono", "musica") are stressed wrong; e and o are open only when written è and ò. Parakeet heard 71 of 74 words from `if_sara` and 72 of 74 from `im_nicola`, by the English Voice's gender.
- **French**: rules for silent final letters (e, and s, x, z, t, d, p, g), vowel groups ("eau", "ou", "oi", "ai", "eu"), nasal vowels before n or m, ch, gn, ç, soft c and g, qu, ph, "tion", "ill", and "-er" as é; about 80 common short words whose spelling misleads ("les", "est", "femme", "monsieur") are listed with their sounds. Stress on the last syllable. Known misses: verb endings "-ent" said as ɑ̃ ("ils parlent"), no liaison, and loanwords. Parakeet heard 72 of 76 words from `ff_siwis`, Kokoro's only French Voice, used whatever the English Voice's gender.
- **Elisions**: "l'homme", "d'arancia" and "c'est" are joined into one word before the rules see them (`spoken.rs`).

## Consequences

- The Translate slice adds the fxtranslate dependency, a Zpeak-hosted model release (eight files, about 295 MB in all, each downloaded on first use) and the byte-piece fix.
- Each language's two models are about 74 MB; Settings shows that before a language is first used.
- THIRD_PARTY_NOTICES gains fxtranslate and the Firefox models (MPL-2.0, file-level copyleft: Zpeak's own code is unaffected, and changes to fxtranslate's files would be published).
