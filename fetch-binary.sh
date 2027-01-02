#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="$DIR/bin"
BIN="$BIN_DIR/creatures-screensaver"
STAMP="$BIN_DIR/.release-tag"

# Pin both the release tag and expected SHA-256 digests independently of the
# download host. When cutting a new release: (1) tag & push so Actions builds
# and publishes SHA256SUMS, then (2) update RELEASE_TAG and EXPECTED_SHA256 here.
RELEASE_TAG="v1.0.3"
MAX_BYTES=$((10 * 1024 * 1024)) # 10 MiB hard cap (release binaries are < 1 MiB)
CONNECT_TIMEOUT=15
MAX_TIME=60

MODE="fetch"
if [[ "${1:-}" == "--verify" ]]; then
  MODE="verify"
  shift
fi
if [[ $# -ne 0 ]]; then
  echo "Usage: $0 [--verify]" >&2
  exit 2
fi

if [[ -L "$BIN_DIR" ]]; then
  echo "Refusing to use symlinked bin directory: $BIN_DIR" >&2
  exit 1
fi

CURRENT_TAG=""
if [[ ! -L "$STAMP" && -f "$STAMP" ]]; then
  STAMP_SIZE="$(wc -c < "$STAMP")"
  if [[ "$STAMP_SIZE" -le 64 ]]; then
    CURRENT_TAG="$(<"$STAMP")"
  fi
fi

# Explicit path for user-built binaries produced by build.sh (stamped "local").
# Never verify against release hashes or overwrite them during auto-update.
if [[ "$CURRENT_TAG" == "local" && ! -L "$BIN" && -f "$BIN" && -x "$BIN" ]]; then
  exit 0
fi

resolve_release_asset() {
  case "$(uname -m)" in
    x86_64)
      ASSET="creatures-screensaver-x86_64-linux"
      EXPECTED_SHA256="58cdab3967124701273f6a1fca24997e025f8889537e5d40d459dfe38153c557"
      ;;
    aarch64 | arm64)
      ASSET="creatures-screensaver-aarch64-linux"
      EXPECTED_SHA256="5c87144e57672ed771de95b5a65eb0cc12794819d6f4a29387601c75c49902a6"
      ;;
    *)
      return 1
      ;;
  esac
}

verify_managed_binary() {
  [[ "$CURRENT_TAG" == "$RELEASE_TAG" ]] || return 1
  [[ ! -L "$BIN" && -f "$BIN" && -x "$BIN" ]] || return 1
  printf '%s  %s\n' "$EXPECTED_SHA256" "$BIN" | sha256sum -c --status -
}

if ! resolve_release_asset; then
  if [[ "$MODE" == "verify" ]]; then
    exit 1
  fi
  echo "No prebuilt binary for architecture '$(uname -m)'. Run $DIR/build.sh to compile from source." >&2
  exit 1
fi

if verify_managed_binary; then
  exit 0
fi

if [[ "$MODE" == "verify" ]]; then
  exit 1
fi

BASE_URL="https://github.com/cengborg/math-menagerie-screensaver/releases/download/${RELEASE_TAG}"
mkdir -p "$BIN_DIR"
TMP="$(mktemp -d "$BIN_DIR/.fetch.XXXXXX")"
DL_PID=""
cleanup() {
  if [[ -n "$DL_PID" ]]; then
    kill -TERM -- "-$DL_PID" 2>/dev/null || kill -TERM "$DL_PID" 2>/dev/null || true
    wait "$DL_PID" 2>/dev/null || true
    DL_PID=""
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

OUT="$TMP/$ASSET"
TMP_STAMP="$TMP/.release-tag"

# Enforce HTTPS-only (including redirects), bounded redirects, transfer deadline,
# and a hard byte cap even if the server omits Content-Length. Run in its own
# process group so INT/TERM traps cancel curl immediately instead of deferring.
set -m
(
  set -euo pipefail
  curl -fsSL \
    --proto '=https' \
    --proto-redir '=https' \
    --max-redirs 5 \
    --connect-timeout "$CONNECT_TIMEOUT" \
    --max-time "$MAX_TIME" \
    --max-filesize "$MAX_BYTES" \
    "$BASE_URL/$ASSET" \
    | head -c "$((MAX_BYTES + 1))" > "$OUT"
) &
DL_PID=$!
set +m
wait "$DL_PID"
DL_PID=""

SIZE="$(wc -c < "$OUT")"
if [[ "$SIZE" -eq 0 || "$SIZE" -gt "$MAX_BYTES" ]]; then
  echo "Downloaded binary size ($SIZE bytes) is outside allowed bounds (1..$MAX_BYTES)." >&2
  exit 1
fi

printf '%s  %s\n' "$EXPECTED_SHA256" "$OUT" | sha256sum -c -

chmod 0755 "$OUT"
printf '%s\n' "$RELEASE_TAG" > "$TMP_STAMP"
chmod 0644 "$TMP_STAMP"
mv -f "$OUT" "$BIN"
mv -f "$TMP_STAMP" "$STAMP"
