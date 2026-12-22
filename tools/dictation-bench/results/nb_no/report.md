# Dictation benchmark: FLEURS nb_no test

| System | Word error rate (95 % interval) | Against Zpeak Whisper turbo + Cleanup | Substitutions / deletions / insertions | Empty | Speed (× real time) | Per clip, median / 95th percentile |
|---|---:|---:|---:|---:|---:|---:|
| Zpeak Whisper turbo, as heard | 13.8 % (10.7–17.4) | +0.0 to +0.0 | 182 / 16 / 95 | 0 | 5× | 2738 / 4106 ms |
| Zpeak Whisper turbo + Cleanup | 13.8 % (10.7–17.4) | — | 181 / 17 / 95 | 0 | 5× | 2738 / 4106 ms |
| Apple Speech (SFSpeechRecognizer) | 14.8 % (12.6–17.2) | -2.9 to +4.3 | 214 / 21 / 79 | 0 | 55× | 213 / 432 ms |

100 clips, one per sentence, the same for every system. Lower word error rate is better. Text is normalized with Whisper's basic normalizer (whisper-normalizer 1.1.1) before scoring with jiwer 4.0.0, so punctuation and capitals don't count. Speed is seconds of audio per second of work, each file decoded whole after loading and warming the model; Zpeak decodes while you talk, so in use it waits only for the last phrase.

The interval is a 95 % bootstrap over the clips (1,000 resamples). "Against" is the 95 % interval of the difference in word error rate from that Zpeak row on the same clips, in percentage points: when it includes 0, these clips don't show a difference. File mode decodes each clip whole, while Zpeak decodes phrase by phrase as you talk, so its accuracy in use can differ a little too; live mode measures that. Every system decodes one clip unscored first, to load its model. SFSpeechRecognizer starts over after a pause in longer clips and then reports only the last stretch; the runner keeps the earlier text (apple/main.swift). SpeechTranscriber has no Norwegian.

Apple M4 Max, 36 GB, macOS 26.6.2. Zpeak 0f12f6c. FLEURS at 70bb2e84b976.
