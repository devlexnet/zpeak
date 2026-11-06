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

# Release builds bundle only Kokoro; they find Parakeet where the in-app
# download will put it. Link it there until that download exists.
if [[ "$(uname)" == Darwin ]]; then
  DATA="$HOME/Library/Application Support/net.devlex.zpeak/models"
  mkdir -p "$DATA"
  ln -sfn "$DEST/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8" "$DATA/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
  echo "linked Parakeet into $DATA"
fi
