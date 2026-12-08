//! Dictation speech recognition: Parakeet TDT v3 (ADR 0004) for English and the 24 other
//! languages it knows, Whisper large-v3-turbo for the rest (SPEC → Languages).

use std::path::Path;

use sherpa_onnx::{
    OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig,
    OfflineWhisperModelConfig,
};

pub const PARAKEET_DIR: &str = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8";
pub const WHISPER_DIR: &str = "sherpa-onnx-whisper-turbo";
const THREADS: i32 = 8;

pub struct Recognizer {
    inner: OfflineRecognizer,
    /// Whisper's language ("" = it tells which); None for Parakeet.
    whisper: Option<String>,
}

impl Recognizer {
    pub fn load(models: &Path) -> Result<Self, String> {
        let dir = models.join(PARAKEET_DIR);
        let file = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
        let config = OfflineRecognizerConfig {
            model_config: OfflineModelConfig {
                transducer: OfflineTransducerModelConfig {
                    encoder: file("encoder.int8.onnx"),
                    decoder: file("decoder.int8.onnx"),
                    joiner: file("joiner.int8.onnx"),
                },
                tokens: file("tokens.txt"),
                model_type: Some("nemo_transducer".into()),
                num_threads: THREADS,
                ..Default::default()
            },
            // Hotword biasing has no effect on Parakeet in our tests, so the Vocabulary
            // is enforced in Cleanup and greedy search keeps decoding fastest.
            decoding_method: Some("greedy_search".into()),
            ..Default::default()
        };
        let inner = OfflineRecognizer::create(&config)
            .ok_or_else(|| format!("could not load Parakeet from {}", dir.display()))?;
        Ok(Self { inner, whisper: None })
    }

    /// Whisper set to `language`, or to "" to tell the language from each phrase. The language
    /// is fixed when the model loads: sherpa-onnx ignores a per-stream language and Whisper then
    /// translates into the loaded one (measured 2026-12-08).
    pub fn whisper(models: &Path, language: &str) -> Result<Self, String> {
        let dir = models.join(WHISPER_DIR);
        let file = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
        let config = OfflineRecognizerConfig {
            model_config: OfflineModelConfig {
                whisper: OfflineWhisperModelConfig {
                    encoder: file("turbo-encoder.int8.onnx"),
                    decoder: file("turbo-decoder.int8.onnx"),
                    language: Some(language.to_owned()),
                    task: Some("transcribe".into()),
                    ..Default::default()
                },
                tokens: file("turbo-tokens.txt"),
                num_threads: THREADS,
                ..Default::default()
            },
            ..Default::default()
        };
        let inner = OfflineRecognizer::create(&config)
            .ok_or_else(|| format!("could not load Whisper from {}", dir.display()))?;
        Ok(Self {
            inner,
            whisper: Some(language.to_owned()),
        })
    }

    /// The Whisper language this was loaded with; None for Parakeet.
    pub fn whisper_language(&self) -> Option<&str> {
        self.whisper.as_deref()
    }

    /// Whether decoding is quick enough to preview unsettled words while the user talks.
    /// Whisper always decodes a 30 s window, about 1.5 s on the test Mac, so it only decodes
    /// settled phrases.
    pub fn previews(&self) -> bool {
        self.whisper.is_none()
    }

    /// Transcribes mono samples in [-1, 1]; sherpa-onnx resamples to 16 kHz. Silence is added
    /// after them, so a last word that ends right at the end of the audio is still finished.
    pub fn transcribe(&self, samples: &[f32], rate: u32) -> String {
        let stream = self.inner.create_stream();
        stream.accept_waveform(rate as i32, samples);
        stream.accept_waveform(rate as i32, &vec![0.0; rate as usize * 3 / 10]);
        self.inner.decode(&stream);
        let text = stream
            .get_result()
            .map(|r| r.text.trim().to_owned())
            .unwrap_or_default();
        if self.whisper.is_some() && crate::languages::subtitle_credit(&text) {
            return String::new();
        }
        text
    }
}
