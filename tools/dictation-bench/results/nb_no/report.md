# Dictation benchmark: FLEURS nb_no test

| System | Word error rate | Substitutions / deletions / insertions | Empty | Speed (× real time) | Per clip, median / 95th percentile |
|---|---:|---:|---:|---:|---:|
| Zpeak Whisper turbo, as heard | 13.8 % | 182 / 16 / 95 | 0 | 5× | 2738 / 4106 ms |
| Zpeak Whisper turbo + Cleanup | 13.8 % | 181 / 17 / 95 | 0 | 5× | 2738 / 4106 ms |
| Apple Speech (SFSpeechRecognizer) | 14.8 % | 214 / 21 / 79 | 0 | 50× | 212 / 572 ms |

100 clips, one per sentence, the same for every system. Lower word error rate is better. Text is normalized with Whisper's basic normalizer (whisper-normalizer 1.1.1) before scoring with jiwer 4.0.0, so punctuation and capitals don't count. Speed is seconds of audio per second of work, each file decoded whole after loading and warming the model; Zpeak decodes while you talk, so in use it waits only for the last phrase.

Apple M4 Max, 36 GB, macOS 26.6.2. Zpeak 9337940. FLEURS at 70bb2e84b976.
