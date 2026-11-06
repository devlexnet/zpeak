# Bundled open-source neural voices over OS voices

OS speech voices sound robotic on most systems, and "not robot sounding" is a core requirement, so Zpeak ships its own English neural Voices (Kokoro, Apache 2.0) inside the app and runs them on-device. Other languages are Downloaded Voices fetched on demand straight from their upstream public hosts (e.g. Hugging Face), so we host nothing ourselves. System voices remain an optional Voice Provider. This costs roughly 100 MB of app size and ties the Rust core to an ONNX runtime.

Only permissively licensed Voices (MIT, Apache 2.0, CC-BY or similar) are offered for download, so no Voice ever blocks Zpeak from becoming a commercial product.

## Amendment (2026-11-06): fp32 Kokoro, about 325 MB

Measured on an M4 Max, the int8 Kokoro model took 1.1 s to the first sentence; the fp32 model takes about 0.3 s, so only fp32 can meet the ADR 0003 budget. We bundle Kokoro v1.0 fp32 (English lexicon only), which makes the app about 330 MB rather than 100 MB. A working fp16 conversion (about 165 MB) is a possible later saving.

sherpa-onnx 2 no longer uses espeak-ng (GPL), which keeps Zpeak's licence clean, but it silently skips any word missing from Kokoro's lexicon. Zpeak therefore rewrites text before speaking it: numbers become words, unknown words are split into known pieces ("GitHub" → "Git Hub"), and anything left is spelled letter by letter.
