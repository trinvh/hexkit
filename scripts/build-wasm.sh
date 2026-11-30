#!/usr/bin/env bash
# Build the two browser modules (core + full) into src/wasm/.
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching the
# locked wasm-bindgen crate, and wasm-opt (binaryen). `make wasm-tools` installs
# the first two; binaryen comes from your package manager.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=wasm32-unknown-unknown
PROFILE=wasm-release
OUT=src/wasm
RAW="target/$TARGET/$PROFILE/hexkit_wasm.wasm"

locked=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
installed=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
if [ "$installed" != "$locked" ]; then
  echo "error: wasm-bindgen-cli $locked is required (found: ${installed:-none}). Run: make wasm-tools" >&2
  exit 1
fi
if ! command -v wasm-opt >/dev/null; then
  echo "error: wasm-opt not found. Install binaryen (macOS: brew install binaryen)." >&2
  exit 1
fi

build() {
  local name=$1; shift
  cargo build -p hexkit-wasm --target "$TARGET" --profile "$PROFILE" "$@"
  rm -rf "$OUT/$name"
  wasm-bindgen --target web --no-typescript --out-dir "$OUT/$name" --out-name "hexkit_$name" "$RAW"
  wasm-opt -Oz --strip-debug --strip-producers \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    "$OUT/$name/hexkit_${name}_bg.wasm" -o "$OUT/$name/hexkit_${name}_bg.wasm"
  local file="$OUT/$name/hexkit_${name}_bg.wasm"
  printf '%-5s %6s KB raw, %5s KB gzip\n' "$name" \
    "$(( $(wc -c <"$file") / 1024 ))" "$(( $(gzip -9 -c "$file" | wc -c) / 1024 ))"
}

build core
build full --features full
