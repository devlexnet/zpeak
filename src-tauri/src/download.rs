//! Installs a Downloaded model from its upstream archive, or a single model file.
//!
//! The archive is hashed, decompressed and unpacked in one stream, so
//! unpacking overlaps the download; a single file is hashed as it is written. It lands in a `.partial` folder and is
//! moved into place only after its SHA-256 matches, so a killed or tampered
//! download never looks installed.

use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

pub struct Archive {
    pub name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    /// The folder the archive unpacks to, as `models::locate` expects it.
    pub dir: &'static str,
    /// Disk space needed while unpacking.
    pub needs: u64,
    /// Set when the download is one file, saved as `<dir>/<file>`, not a tar.bz2 archive.
    pub file: Option<&'static str>,
    /// Files and folders in `dir` deleted after unpacking: parts of the archive Zpeak doesn't use.
    pub unused: &'static [&'static str],
}

pub const PARAKEET: Archive = Archive {
    name: "NVIDIA Parakeet TDT 0.6B v3",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
    sha256: "5793d0fd397c5778d2cf2126994d58e9d56b1be7c04d13c7a15bb1b4eafb16bf",
    size: 487_170_055,
    dir: crate::recognizer::PARAKEET_DIR,
    needs: 1_200_000_000,
    file: None,
    unused: &[],
};

/// Whisper large-v3-turbo (OpenAI, MIT), int8, from sherpa-onnx's releases: Dictation in the
/// languages Parakeet doesn't know, and auto-detect among them (SPEC → Languages). Its download
/// starts from Settings → Dictation → Languages.
pub const WHISPER: Archive = Archive {
    name: "OpenAI Whisper large-v3-turbo",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-whisper-turbo.tar.bz2",
    sha256: "b11acbbcd660b44a8e0df33724feb5aaa709cf65668f2823d59f656312544f22",
    size: 563_790_207,
    dir: crate::recognizer::WHISPER_DIR,
    needs: 1_800_000_000,
    file: None,
    unused: &[],
};

/// Whisper base (OpenAI, MIT), int8, from sherpa-onnx's releases: spoken language ID for
/// Dictation's auto-detect, about 0.1 s for a phrase (SPEC → Languages, `examples/language_id.rs`).
/// It downloads with Whisper turbo, which can't tell the language this way (128 mel bins).
pub const LANGUAGE_ID: Archive = Archive {
    name: "OpenAI Whisper base (language ID)",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-whisper-base.tar.bz2",
    sha256: "911b2083efd7c0dca2ac3b358b75222660dc09fb716d64fbfc417ba6c99ff3de",
    size: 207_557_382,
    dir: crate::recognizer::LANGUAGE_ID_DIR,
    needs: 700_000_000,
    file: None,
    // Only the int8 encoder and decoder are used: 160 of the 450 MB unpacked.
    unused: &["base-encoder.onnx", "base-decoder.onnx", "test_wavs"],
};

/// The Decision Model for Commands (ADR 0006), hosted on Zpeak's own releases. Its download
/// starts from the Command switch in Settings (SPEC → Skills).
pub const DECISION: Archive = Archive {
    name: "Zpeak Decision Model v1",
    url: "https://github.com/devlexnet/zpeak-models/releases/download/decision-model-v1/zpeak-decision-v1.tar.bz2",
    sha256: "2ce2d907ac821b959aeaa3bfdeb26e4bb9b30ac5338b12a974eb3c50f058bdcf",
    size: 290_422_611,
    dir: crate::decision::DECISION_DIR,
    needs: 1_000_000_000,
    file: None,
    unused: &[],
};

/// The Language Model (ADR 0007), from Unsloth's GGUF conversion of Qwen3-4B-Instruct-2507,
/// pinned to one revision. Its download starts from the Language Model switch in Settings
/// (SPEC → Skills, slice 6); until then `examples/download.rs` installs it.
pub const LANGUAGE: Archive = Archive {
    name: "Qwen3-4B-Instruct-2507 (Q4_K_M)",
    url: "https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/a06e946bb6b655725eafa393f4a9745d460374c9/Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
    sha256: "3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597",
    size: 2_497_281_120,
    dir: crate::language_model::LANGUAGE_DIR,
    needs: 2_700_000_000,
    file: Some(crate::language_model::MODEL_FILE),
    unused: &[],
};

/// The keyword spotter for Voice Phrases: a 3.3M-parameter streaming Zipformer trained on
/// GigaSpeech, from sherpa-onnx's releases. Its download starts from the Voice Phrases switch.
pub const KEYWORDS: Archive = Archive {
    name: "sherpa-onnx keyword spotter (GigaSpeech, 3.3M)",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2",
    sha256: "f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a",
    size: 17_626_723,
    dir: crate::listen::KEYWORDS_DIR,
    needs: 80_000_000,
    file: None,
    unused: &[],
};

/// Downloads and unpacks `archive` into `root/<archive.dir>`. `on_progress`
/// gets bytes downloaded so far; `cancel` stops it and cleans up.
pub fn install(
    archive: &Archive,
    root: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64),
) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let free = free_space(root)?;
    if free < archive.needs {
        return Err(format!(
            "Not enough disk space: {} needed, {} free.",
            gb(archive.needs),
            gb(free)
        ));
    }
    let partial = root.join(format!(".partial-{}", archive.dir));
    let _ = std::fs::remove_dir_all(&partial);
    let result = fetch(archive, &partial, cancel, &mut on_progress).and_then(|_| {
        let target = root.join(archive.dir);
        for unused in archive.unused {
            let path = partial.join(archive.dir).join(unused);
            let _ = std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir_all(&path));
        }
        // An old symlink or failed copy in the way is replaced.
        let _ = std::fs::remove_file(&target).or_else(|_| std::fs::remove_dir_all(&target));
        std::fs::rename(partial.join(archive.dir), &target).map_err(|e| e.to_string())
    });
    let _ = std::fs::remove_dir_all(&partial);
    result
}

fn fetch(
    archive: &Archive,
    partial: &Path,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(u64),
) -> Result<(), String> {
    let response = ureq::get(archive.url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let body = response.into_body().into_reader();
    let mut reader = Tracked {
        inner: body,
        hash: Sha256::new(),
        read: 0,
        cancel,
        on_progress,
    };
    if let Some(file) = archive.file {
        let dir = partial.join(archive.dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(dir.join(file)).map_err(|e| e.to_string())?;
        io::copy(&mut reader, &mut out).map_err(|e| {
            if cancel.load(Ordering::Relaxed) {
                "Cancelled".to_owned()
            } else {
                format!("Download failed: {e}")
            }
        })?;
        return check(archive, reader.hash.finalize_reset());
    }
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(reader));
    tar.unpack(partial).map_err(|e| {
        if cancel.load(Ordering::Relaxed) {
            "Cancelled".to_owned()
        } else {
            format!("Download failed: {e}")
        }
    })?;
    // tar stops at its end marker; hash whatever padding follows too.
    let mut reader = tar.into_inner().into_inner();
    io::copy(&mut reader, &mut io::sink()).map_err(|e| e.to_string())?;
    check(archive, reader.hash.finalize_reset())
}

fn check(archive: &Archive, digest: impl AsRef<[u8]>) -> Result<(), String> {
    let digest = hex(digest.as_ref());
    if digest != archive.sha256 {
        return Err(format!("The download was corrupted (checksum {digest}). Try again."));
    }
    Ok(())
}

/// Lower-case hex, as `sha256sum` prints it.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct Tracked<'a, R, F> {
    inner: R,
    hash: Sha256,
    read: u64,
    cancel: &'a AtomicBool,
    on_progress: &'a mut F,
}

impl<R: Read, F: FnMut(u64)> Read for Tracked<'_, R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = self.inner.read(buf)?;
        self.hash.update(&buf[..n]);
        self.read += n as u64;
        (self.on_progress)(self.read);
        Ok(n)
    }
}

fn free_space(path: &Path) -> Result<u64, String> {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_a_sha256_as_sha256sum_does() {
        // FIPS 180-2's test vector for "abc".
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
