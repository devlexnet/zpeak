#!/usr/bin/env bash
# Fetch the on-device models into src-tauri/models (gitignored).
# Kokoro is the bundled Voice (ADR 0002); Parakeet is the Dictation model (ADR 0004).
set -euo pipefail

BASE=https://github.com/k2-fsa/sherpa-onnx/releases/download
DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/models"
mkdir -p "$DEST"

fetch() {
  local url=$1 dir=$2
  if [[ -d "$DEST/$dir" ]]; then
    echo "have $dir"
    return
  fi
  echo "fetching $dir"
  curl -fL --progress-bar "$url" | tar -xj -C "$DEST"
}

fetch "$BASE/tts-models/kokoro-multi-lang-v1_0.tar.bz2" kokoro-multi-lang-v1_0
fetch "$BASE/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2" sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
