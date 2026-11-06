#!/usr/bin/env bash
# Fetch on-device models into src-tauri/models (gitignored).
#   voice   Kokoro, the bundled Voice (ADR 0002). Release builds need only this.
#   speech  Parakeet, the Dictation model (ADR 0004). Users get it from Setup;
#           developers fetch it here and link it where the app looks.
# With no argument, fetches both.
set -euo pipefail

BASE=https://github.com/k2-fsa/sherpa-onnx/releases/download
DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/models"
PARAKEET=sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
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

voice() {
  fetch "$BASE/tts-models/kokoro-multi-lang-v1_0.tar.bz2" kokoro-multi-lang-v1_0
}

speech() {
  fetch "$BASE/asr-models/$PARAKEET.tar.bz2" "$PARAKEET"
  # Release builds look where Setup installs it; link it there.
  if [[ "$(uname)" == Darwin ]]; then
    local data="$HOME/Library/Application Support/net.devlex.zpeak/models"
    mkdir -p "$data"
    ln -sfn "$DEST/$PARAKEET" "$data/$PARAKEET"
    echo "linked Parakeet into $data (delete the link to test Setup's download)"
  fi
}

case "${1:-all}" in
  voice) voice ;;
  speech) speech ;;
  all) voice; speech ;;
  *) echo "usage: $0 [voice|speech|all]" >&2; exit 1 ;;
esac
