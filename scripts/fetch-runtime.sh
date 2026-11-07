#!/usr/bin/env bash
# Fetch sherpa-onnx's prebuilt static libraries, ONNX Runtime included, into src-tauri/vendor
# (gitignored). src-tauri/.cargo/config.toml points both sherpa-onnx and ort (the Decision Model,
# ADR 0006) at this one copy, so the app links a single ONNX Runtime whatever order crates build in.
set -euo pipefail

NAME=sherpa-onnx-v2.0.1-osx-arm64-static-lib
URL=https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.1/$NAME.tar.bz2
SHA256=d7a9b14f337958e7373c8c650f046df33d210bbaff2f33cb8322dda663ee5e1c
DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/vendor"

if [[ -f "$DEST/$NAME/lib/libonnxruntime.a" ]]; then
  echo "have $NAME"
  exit 0
fi
mkdir -p "$DEST"
archive="$DEST/$NAME.tar.bz2"
echo "fetching $NAME"
curl -fL --progress-bar -o "$archive" "$URL"
echo "$SHA256  $archive" | shasum -a 256 -c -
tar -xjf "$archive" -C "$DEST"
rm "$archive"
