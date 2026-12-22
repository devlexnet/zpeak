#!/usr/bin/env bash
# The GitHub settings that only work on a public repository on GitHub's free plan
# (docs/RELEASING.md). Run it once, right after making the repository public, from the zpeak folder:
#
#   scripts/after-public.sh
#
# It is safe to run again: each step checks or overwrites its own setting.
set -euo pipefail

REPO=devlexnet/zpeak
R=repos/$REPO
cd "$(dirname "$0")/.."

ok() { printf '  \033[32m✓\033[0m %s\n' "$1"; }
step() { printf '\n\033[1m%s\033[0m\n' "$1"; }

if [[ "$(gh repo view "$REPO" --json visibility --jq .visibility)" != PUBLIC ]]; then
  echo "$REPO is still private. Make it public first (Settings → General → Danger Zone), then run this again."
  exit 1
fi

step "1. The release environment, waiting for your approval"
me="$(gh api user --jq .id)"
gh api -X PUT "$R/environments/release" --input - > /dev/null <<EOF
{"reviewers": [{"type": "User", "id": $me}], "can_admins_bypass": false, "prevent_self_review": false}
EOF
ok "every Release run now waits for you to press Approve"

step "2. The signing secrets, moved into that environment"
echo "  Each one is copied into the environment, then removed from the repository's secrets."
echo "  Press Enter at a question to skip that secret and leave it where it is."
moved=()
put() { # put NAME < value; never in a pipe, which would lose `moved`
  gh secret set "$1" --env release --repo "$REPO" && moved+=("$1") && ok "$1"
}
if [[ -f "$HOME/.tauri/zpeak-updater.key" ]]; then
  put TAURI_SIGNING_PRIVATE_KEY < "$HOME/.tauri/zpeak-updater.key"
fi
read -rsp "  The updater key's password: " value; echo
[[ -n "$value" ]] && put TAURI_SIGNING_PRIVATE_KEY_PASSWORD < <(printf '%s' "$value")
read -rp "  Path to your Developer ID certificate (.p12): " path
if [[ -n "$path" ]]; then
  put APPLE_CERTIFICATE < <(base64 -i "${path/#\~/$HOME}" | tr -d '\n')
  read -rsp "  The certificate's password: " value; echo
  [[ -n "$value" ]] && put APPLE_CERTIFICATE_PASSWORD < <(printf '%s' "$value")
fi
read -rp "  Path to the App Store Connect API key (AuthKey_….p8): " path
[[ -n "$path" ]] && put APPLE_API_KEY_P8 < "${path/#\~/$HOME}"
unset value
for name in "${moved[@]}"; do
  gh secret delete "$name" --repo "$REPO" 2>/dev/null && ok "removed the repository copy of $name" || true
done

step "3. Protect main: pull requests with passing checks, no force pushes"
if gh api "$R/rulesets" --jq '.[].name' | grep -qx main; then
  ok "a ruleset named main already exists; left as it is"
else
  gh api -X POST "$R/rulesets" --input - > /dev/null <<'EOF'
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "conditions": {"ref_name": {"include": ["~DEFAULT_BRANCH"], "exclude": []}},
  "rules": [
    {"type": "deletion"},
    {"type": "non_fast_forward"},
    {"type": "pull_request", "parameters": {
      "required_approving_review_count": 0, "dismiss_stale_reviews_on_push": false,
      "require_code_owner_review": false, "require_last_push_approval": false,
      "required_review_thread_resolution": false}},
    {"type": "required_status_checks", "parameters": {
      "strict_required_status_checks_policy": false,
      "required_status_checks": [
        {"context": "check"}, {"context": "lint workflows"},
        {"context": "cargo-deny"}, {"context": "pnpm audit"}]}}
  ]
}
EOF
  ok "main takes changes only through pull requests whose checks pass"
fi

step "4. Private vulnerability reporting (SECURITY.md relies on it)"
gh api -X PUT "$R/private-vulnerability-reporting" > /dev/null
ok "on"

step "5. GitHub Pages, published by the Website workflow"
if gh api "$R/pages" > /dev/null 2>&1; then
  gh api -X PUT "$R/pages" -f build_type=workflow > /dev/null
else
  gh api -X POST "$R/pages" -f build_type=workflow > /dev/null
fi
gh workflow run pages.yml --repo "$REPO" --ref main
ok "on; the website is being published to https://devlexnet.github.io/zpeak/ (a minute or two)"

step "6. One thing by hand: the social preview image"
echo "  Settings → General → Social preview → Edit → upload site/images/console-read.png"
open "https://github.com/$REPO/settings" 2>/dev/null || true

printf '\n\033[32mDone.\033[0m CI now runs for free. Check it in the Actions tab.\n'
