#!/usr/bin/env bash
# Build Zpeak and install it into /Applications, replacing the installed copy, for testing.
#
#   scripts/install.sh              fetch what the build needs, build Zpeak.app, quit the running
#                                   Zpeak, replace /Applications/Zpeak.app and open it
#   scripts/install.sh --no-build   install the last build again
#   scripts/install.sh --no-open    leave it closed afterwards
#
# Settings, permissions, downloaded models and History are kept; scripts/reset.sh clears them.
# Each build is signed the same way, so macOS keeps the Accessibility and microphone grants: with a
# Developer ID Application certificate from the login keychain if there is one (as releases are,
# with the hardened runtime and src-tauri/Entitlements.plist, but not notarized), or else with the
# "Zpeak Local" identity from scripts/signing-identity.sh. Without either, builds are ad-hoc signed
# and macOS forgets the grants after an update: if Read Aloud stops reading the Selection, remove
# Zpeak and add it again in System Settings → Privacy & Security → Accessibility.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUILT="$ROOT/src-tauri/target/release/bundle/macos/Zpeak.app"
APP=/Applications/Zpeak.app

build=true
open=true
for arg in "$@"; do
  case $arg in
    --no-build) build=false ;;
    --no-open) open=false ;;
    -h | --help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg (try --help)" >&2; exit 1 ;;
  esac
done

# The first Developer ID Application identity in the keychain, if any.
developer_id="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"$/\1/p' | head -n 1)"

if $build; then
  for tool in cargo pnpm cmake; do
    if ! command -v "$tool" >/dev/null; then
      echo "$tool is missing; see Build from source in README.md (CMake: brew install cmake)" >&2
      exit 1
    fi
  done
  cd "$ROOT"
  scripts/fetch-runtime.sh
  scripts/fetch-models.sh voice
  pnpm install --frozen-lockfile
  if [[ -n "$developer_id" ]]; then
    echo "signing with $developer_id"
    APPLE_SIGNING_IDENTITY="$developer_id" pnpm tauri build --bundles app
  else
    pnpm tauri build --bundles app
  fi
fi

if [[ ! -d "$BUILT" ]]; then
  echo "no build at $BUILT; run without --no-build" >&2
  exit 1
fi

# The installed app and `pnpm tauri dev` both run a process called zpeak.
if pgrep -x zpeak >/dev/null; then
  echo "quitting Zpeak"
  pkill -x zpeak || true
  for _ in {1..20}; do pgrep -x zpeak >/dev/null || break; sleep 0.25; done
  pkill -9 -x zpeak 2>/dev/null || true
fi

rm -rf "$APP"
ditto "$BUILT" "$APP"
# Without a Developer ID: the local identity, plain signing (no hardened runtime, which would need
# the entitlements and gains nothing on this Mac).
if [[ -z "$developer_id" ]] && security find-certificate -c "Zpeak Local" >/dev/null 2>&1; then
  codesign --force --deep --sign "Zpeak Local" "$APP"
fi
echo "installed $APP"

if $open; then
  open "$APP"
fi
