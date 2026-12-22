# Dictation benchmark: FLEURS en_us test

| System | Word error rate | Substitutions / deletions / insertions | Empty | Speed (× real time) | Per clip, median / 95th percentile |
|---|---:|---:|---:|---:|---:|
| Zpeak Whisper turbo, as heard | 5.8 % | 74 / 15 / 45 | 0 | 5× | 1874 / 2871 ms |
| Zpeak Whisper turbo + Cleanup | 5.9 % | 74 / 16 / 45 | 0 | 5× | 1874 / 2871 ms |
| Zpeak Parakeet, as heard | 7.2 % | 96 / 17 / 53 | 0 | 24× | 421 / 816 ms |
| Zpeak Parakeet + Cleanup | 7.3 % | 96 / 18 / 53 | 0 | 24× | 421 / 816 ms |
| Apple Speech (SpeechTranscriber) | 9.1 % | 124 / 20 / 65 | 0 | 57× | 167 / 354 ms |
| Apple Speech (SFSpeechRecognizer) | 15.4 % | 178 / 116 / 58 | 0 | 33× | 238 / 700 ms |

100 clips, one per sentence, the same for every system. Lower word error rate is better. Text is normalized with Whisper's English normalizer (whisper-normalizer 1.1.1) before scoring with jiwer 4.0.0, so punctuation and capitals don't count. Speed is seconds of audio per second of work, each file decoded whole after loading and warming the model; Zpeak decodes while you talk, so in use it waits only for the last phrase.

Apple M4 Max, 36 GB, macOS 26.6.2. Zpeak 9337940. FLEURS at 70bb2e84b976.
