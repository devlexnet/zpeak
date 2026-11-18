#!/usr/bin/env bash
# Create a self-signed code-signing identity, "Zpeak Local", in the login keychain, so that
# scripts/install.sh signs each build the same way and macOS keeps Zpeak's Accessibility and
# Microphone grants across rebuilds. Ad-hoc builds change their signature with every build, so
# macOS treats each one as a new app.
#
#   scripts/signing-identity.sh            create it (does nothing if it exists)
#   scripts/signing-identity.sh --remove   delete it from the login keychain
#
# The identity is only for builds on this Mac: it is not trusted anywhere else and does not
# replace a Developer ID for releases.
set -euo pipefail

NAME="Zpeak Local"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

exists() { security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; }

if [[ "${1:-}" == "--remove" ]]; then
  if exists; then
    security delete-identity -c "$NAME" "$KEYCHAIN"
    echo "removed $NAME"
  else
    echo "no $NAME identity"
  fi
  exit 0
fi

if exists; then
  echo "$NAME already exists"
  exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cat >"$work/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
# macOS's own LibreSSL: its .p12 encryption is the kind `security import` accepts.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/cert.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
  -name "$NAME" -passout pass:zpeak -out "$work/identity.p12"
# -T lets codesign use the key without a keychain prompt.
security import "$work/identity.p12" -k "$KEYCHAIN" -P zpeak -T /usr/bin/codesign >/dev/null
echo "created $NAME; scripts/install.sh now signs with it"
