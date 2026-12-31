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
cargo build --release
mkdir -p "$DIR/bin"
cp target/release/creatures-screensaver "$DIR/bin/creatures-screensaver"
chmod +x "$DIR/bin/creatures-screensaver"
echo "Built $DIR/bin/creatures-screensaver"
