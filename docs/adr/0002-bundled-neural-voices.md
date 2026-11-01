# Bundled open-source neural voices over OS voices

OS speech voices sound robotic on most systems, and "not robot sounding" is a core requirement, so Zpeak ships its own English neural Voices (Kokoro, Apache 2.0) inside the app and runs them on-device. Other languages are Downloaded Voices fetched on demand straight from their upstream public hosts (e.g. Hugging Face), so we host nothing ourselves. System voices remain an optional Voice Provider. This costs roughly 100 MB of app size and ties the Rust core to an ONNX runtime.

Only permissively licensed Voices (MIT, Apache 2.0, CC-BY or similar) are offered for download, so no Voice ever blocks Zpeak from becoming a commercial product.
