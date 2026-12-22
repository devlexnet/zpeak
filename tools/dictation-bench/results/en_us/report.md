# Dictation benchmark: FLEURS en_us test

| System | Word error rate (95 % interval) | Against Zpeak Parakeet + Cleanup | Substitutions / deletions / insertions | Empty | Speed (× real time) | Per clip, median / 95th percentile |
|---|---:|---:|---:|---:|---:|---:|
| Zpeak Whisper turbo, as heard | 5.8 % (4.3–7.7) | -2.3 to -0.5 | 74 / 15 / 45 | 0 | 5× | 1874 / 2871 ms |
| Zpeak Whisper turbo + Cleanup | 5.9 % (4.3–7.8) | -2.3 to -0.5 | 74 / 16 / 45 | 0 | 5× | 1874 / 2871 ms |
| Zpeak Parakeet, as heard | 7.2 % (5.8–9.0) | -0.1 to +0.0 | 96 / 17 / 53 | 0 | 24× | 421 / 816 ms |
| Zpeak Parakeet + Cleanup | 7.3 % (5.8–9.1) | — | 96 / 18 / 53 | 0 | 24× | 421 / 816 ms |
| Apple Speech (SpeechTranscriber) | 9.1 % (7.2–11.3) | +0.8 to +3.0 | 124 / 20 / 65 | 0 | 61× | 159 / 286 ms |
| Apple Speech (SFSpeechRecognizer) | 12.3 % (10.3–14.6) | +3.6 to +6.3 | 187 / 31 / 64 | 0 | 38× | 235 / 561 ms |

100 clips, one per sentence, the same for every system. Lower word error rate is better. Text is normalized with Whisper's English normalizer (whisper-normalizer 1.1.1) before scoring with jiwer 4.0.0, so punctuation and capitals don't count. Speed is seconds of audio per second of work, each file decoded whole after loading and warming the model; Zpeak decodes while you talk, so in use it waits only for the last phrase.

The interval is a 95 % bootstrap over the clips (1,000 resamples). "Against" is the 95 % interval of the difference in word error rate from that Zpeak row on the same clips, in percentage points: when it includes 0, these clips don't show a difference. File mode decodes each clip whole, while Zpeak decodes phrase by phrase as you talk, so its accuracy in use can differ a little too; live mode measures that. Every system decodes one clip unscored first, to load its model. SFSpeechRecognizer starts over after a pause in longer clips and then reports only the last stretch; the runner keeps the earlier text (apple/main.swift). SpeechTranscriber has no Norwegian.

Apple M4 Max, 36 GB, macOS 26.6.2. Zpeak 0f12f6c. FLEURS at 70bb2e84b976.
