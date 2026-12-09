#!/usr/bin/env bash
# Writes the licence list of every Rust crate Zpeak links, with the licence texts, for a release
# (docs/RELEASING.md). Needs cargo-about: `cargo install cargo-about` or `brew install cargo-about`.
#
#   scripts/licenses.sh [output]   default: THIRD_PARTY_LICENSES.md in the current directory
set -euo pipefail

out="$(cd "$(dirname "${1:-.}")" && pwd)/$(basename "${1:-THIRD_PARTY_LICENSES.md}")"
cd "$(dirname "$0")/../src-tauri"
cargo about generate --fail about.hbs -o "$out"
echo "wrote $out"
