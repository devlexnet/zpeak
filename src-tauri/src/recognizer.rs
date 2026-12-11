//! Dictation speech recognition: Parakeet TDT v3 (ADR 0004) for English and the 24 other
//! languages it knows, Whisper large-v3-turbo for the rest (SPEC → Languages).

use std::path::Path;
use std::time::Duration;

use std::sync::Mutex;

use sherpa_onnx::{
    OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig,
    OfflineWhisperModelConfig, SpokenLanguageIdentification, SpokenLanguageIdentificationConfig,
    SpokenLanguageIdentificationWhisperConfig,
};

pub const PARAKEET_DIR: &str = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8";
pub const WHISPER_DIR: &str = "sherpa-onnx-whisper-turbo";
pub const LANGUAGE_ID_DIR: &str = "sherpa-onnx-whisper-base";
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

/// Spoken language ID for auto-detect: Whisper base names the language of some seconds of
/// speech in about 0.1 s. Measured on 8 English and 6 Norwegian clips (`examples/language_id.rs`):
/// every English one English from 1.5 s on, no Norwegian one English from 3 s on, though which
/// Nordic language it names varies. So it decides Parakeet or Whisper, and Whisper's own
/// detection, stronger, names the language.
pub struct Detector {
    // Behind a Mutex as sherpa-onnx doesn't mark it Sync.
    inner: Mutex<Lid>,
}

struct Lid(SpokenLanguageIdentification);

// SAFETY: a handle to sherpa-onnx's C++ object, used by one thread at a time (the Mutex),
// as OfflineRecognizer, from the same library, is marked Send by its bindings.
unsafe impl Send for Lid {}

impl Detector {
    pub fn load(models: &Path) -> Result<Self, String> {
        let dir = models.join(LANGUAGE_ID_DIR);
        let file = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
        let lid = SpokenLanguageIdentification::create(&SpokenLanguageIdentificationConfig {
            whisper: SpokenLanguageIdentificationWhisperConfig {
                encoder: file("base-encoder.int8.onnx"),
                decoder: file("base-decoder.int8.onnx"),
                tail_paddings: -1,
            },
            num_threads: 4,
            ..Default::default()
        })
        .ok_or_else(|| format!("could not load language ID from {}", dir.display()))?;
        Ok(Self {
            inner: Mutex::new(Lid(lid)),
        })
    }

    /// The language code Whisper hears in `samples` ("en", "no", …), or None.
    pub fn language(&self, samples: &[f32], rate: u32) -> Option<String> {
        let lid = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let stream = lid.0.create_stream();
        stream.accept_waveform(rate as i32, samples);
        lid.0.compute(&stream).map(|r| r.lang).filter(|l| !l.is_empty())
    }
}

/// Auto-detect decides once this much of the recording is speech (loud 20 ms frames, about
/// 3 s of talking), at the first pause, or at the end, whichever comes first. Whisper base took
/// one Norwegian clip for English at 1.5 s, none from 2.4 s; deciding later costs English
/// nothing, as Parakeet previews meanwhile and nothing is typed before the first pause.
pub const DETECT_AFTER: Duration = Duration::from_millis(2500);

/// Whether `audio`, the recording so far, holds enough speech for language ID.
pub fn ready_to_detect(audio: &[f32], rate: usize) -> bool {
    loud_frames(audio, rate) * 20 >= DETECT_AFTER.as_millis() as usize
}

/// A frame this loud (RMS) is someone talking into the microphone, whatever the rest sounds
/// like. Room noise is far below it (0.001–0.005 on the test Mac's microphones).
const SURELY_LOUD: f32 = 0.02;

/// How many 20 ms frames of `audio` are well above its quietest ones, or loud outright: speech,
/// not room noise. Loud outright matters for a phrase of steady talking, whose quietest frames are
/// speech too, as with steady background sound: measured only against those, talking is no speech.
pub fn loud_frames(audio: &[f32], rate: usize) -> usize {
    let frame = (rate / 50).max(1);
    let rms: Vec<f32> = audio
        .chunks(frame)
        .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
        .collect();
    if rms.len() < 12 {
        return 0;
    }
    let mut sorted = rms.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = (sorted[sorted.len() / 10] * 4.0).clamp(0.003, SURELY_LOUD);
    rms.iter().filter(|&&r| r > loud).count()
}
