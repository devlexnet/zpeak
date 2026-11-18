#!/usr/bin/env bash
# Build Zpeak and install it into /Applications, replacing the installed copy, for testing.
#
#   scripts/install.sh              fetch what the build needs, build Zpeak.app, quit the running
#                                   Zpeak, replace /Applications/Zpeak.app and open it
#   scripts/install.sh --no-build   install the last build again
#   scripts/install.sh --no-open    leave it closed afterwards
#
# Settings, permissions, downloaded models and History are kept; scripts/reset.sh clears them.
# With the "Zpeak Local" identity from scripts/signing-identity.sh, each build is signed the same
# way and macOS keeps the Accessibility grant. Without it builds are ad-hoc signed, and macOS
# forgets the grant after an update: if Read Aloud stops reading the Selection, remove Zpeak and
# add it again in System Settings → Privacy & Security → Accessibility.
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
  pnpm tauri build --bundles app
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
# Plain signing, no hardened runtime: the bundled libraries aren't signed by the same team.
if security find-certificate -c "Zpeak Local" >/dev/null 2>&1; then
  codesign --force --deep --sign "Zpeak Local" "$APP"
fi
echo "installed $APP"

if $open; then
  open "$APP"
fi
