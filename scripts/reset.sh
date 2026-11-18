#!/usr/bin/env bash
# Reset or uninstall Zpeak on this Mac, for testing a fresh install.
#
#   scripts/reset.sh              quit Zpeak, reset its permissions (Accessibility, Microphone,
#                                 Automation) and delete its settings, so Setup runs again
#   scripts/reset.sh --uninstall  also delete /Applications/Zpeak.app, its login item and its logs
#   scripts/reset.sh --data       also delete downloaded models (~1.1 GB, ~3.6 GB with the Language Model) and Dictation History
#
# --uninstall and --data can be combined. Models and History are kept unless --data is given,
# since the models take a while to download again.
set -euo pipefail

ID=net.devlex.zpeak
SUPPORT="$HOME/Library/Application Support/$ID"
APP=/Applications/Zpeak.app
AGENT="$HOME/Library/LaunchAgents/Zpeak.plist"
LOGS="$HOME/Library/Logs/$ID"

uninstall=false
data=false
for arg in "$@"; do
  case $arg in
    --uninstall) uninstall=true ;;
    --data) data=true ;;
    -h | --help) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg (try --help)" >&2; exit 1 ;;
  esac
done

# The installed app and `pnpm tauri dev` both run a process called zpeak.
if pgrep -x zpeak >/dev/null; then
  echo "quitting Zpeak"
  pkill -x zpeak || true
  for _ in {1..20}; do pgrep -x zpeak >/dev/null || break; sleep 0.25; done
  pkill -9 -x zpeak 2>/dev/null || true
fi

for service in Accessibility Microphone AppleEvents; do
  tccutil reset "$service" "$ID" >/dev/null && echo "reset $service permission"
done

if [[ -f "$SUPPORT/settings.json" ]]; then
  rm "$SUPPORT/settings.json"
  echo "deleted settings"
fi

if $uninstall; then
  if [[ -f "$AGENT" ]]; then
    launchctl unload "$AGENT" 2>/dev/null || true
    rm "$AGENT"
    echo "deleted login item"
  fi
  [[ -d "$LOGS" ]] && rm -rf "$LOGS" && echo "deleted logs"
  [[ -d "$APP" ]] && rm -rf "$APP" && echo "deleted $APP"
fi

if $data && [[ -d "$SUPPORT" ]]; then
  rm -rf "$SUPPORT"
  echo "deleted models and History ($SUPPORT)"
fi

echo "done"
