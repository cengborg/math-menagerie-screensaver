#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="$DIR/bin"
BIN="$BIN_DIR/creatures-screensaver"

if [[ -x "$BIN" ]]; then
  exit 0
fi

ARCH="$(uname -m)"
if [[ "$ARCH" != "x86_64" ]]; then
  echo "No prebuilt binary for architecture '$ARCH'. Run $DIR/build.sh to compile from source." >&2
  exit 1
fi

ASSET="creatures-screensaver-x86_64-linux"
BASE_URL="https://github.com/cengborg/math-menagerie-screensaver/releases/latest/download"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

curl -fsSL "$BASE_URL/$ASSET" -o "$TMP/$ASSET"
curl -fsSL "$BASE_URL/SHA256SUMS" -o "$TMP/SHA256SUMS"

(cd "$TMP" && grep -F "  $ASSET" SHA256SUMS | sha256sum -c -)

mkdir -p "$BIN_DIR"
chmod +x "$TMP/$ASSET"
mv "$TMP/$ASSET" "$BIN"
