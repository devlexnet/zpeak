//! Dictation speech recognition with Parakeet TDT v3 (ADR 0004).

use std::path::Path;

use sherpa_onnx::{OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

pub const PARAKEET_DIR: &str = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8";
const THREADS: i32 = 8;

pub struct Recognizer {
    inner: OfflineRecognizer,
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
        Ok(Self { inner })
    }

    /// Transcribes mono samples in [-1, 1]; sherpa-onnx resamples to 16 kHz. Silence is added
    /// after them, so a last word that ends right at the end of the audio is still finished.
    pub fn transcribe(&self, samples: &[f32], rate: u32) -> String {
        let stream = self.inner.create_stream();
        stream.accept_waveform(rate as i32, samples);
        stream.accept_waveform(rate as i32, &vec![0.0; rate as usize * 3 / 10]);
        self.inner.decode(&stream);
        stream
            .get_result()
            .map(|r| r.text.trim().to_owned())
            .unwrap_or_default()
    }
}
