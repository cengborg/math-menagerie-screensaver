#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if ! command -v cargo >/dev/null 2>&1; then
  if [[ -f "$HOME/.cargo/env" ]]; then
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
  else
    echo "cargo not found. Install Rust first (e.g. omarchy install dev-env rust or https://rustup.rs)." >&2
    exit 1
  fi
fi

cd "$DIR/rust"
cargo build --release --locked
mkdir -p "$DIR/bin"
TMP_BIN="$DIR/bin/.creatures-screensaver.tmp.$$"
TMP_STAMP="$DIR/bin/.release-tag.tmp.$$"
trap 'rm -f "$TMP_BIN" "$TMP_STAMP"' EXIT
install -m 0755 target/release/creatures-screensaver "$TMP_BIN"
printf 'local\n' > "$TMP_STAMP"
chmod 0644 "$TMP_STAMP"
mv -f "$TMP_BIN" "$DIR/bin/creatures-screensaver"
mv -f "$TMP_STAMP" "$DIR/bin/.release-tag"
echo "Built $DIR/bin/creatures-screensaver"
