#!/usr/bin/env bash
# Checks that native and `wasm32` builds live the same week bit for bit: runs household-sim's
# `state_hashes` example (four homes left alone for seven days) natively and as wasm32-wasip1 under
# Node's WASI (scripts/wasi-run.mjs) and fails at the first half day whose state differs.
#
# Needs Node 20+ and the wasm32-wasip1 target (added here when rustup is there).
set -euo pipefail
cd "$(dirname "$0")/.."

out="target/cross-build-hashes"
mkdir -p "$out"
if command -v rustup >/dev/null && ! rustup target list --installed | grep -qx wasm32-wasip1; then
  rustup target add wasm32-wasip1
fi
cargo build -p household-sim --example state_hashes --release --locked
cargo build -p household-sim --example state_hashes --release --locked --target wasm32-wasip1

target/release/examples/state_hashes >"$out/native.txt"
node --no-warnings scripts/wasi-run.mjs \
  target/wasm32-wasip1/release/examples/state_hashes.wasm >"$out/wasm32.txt"

if cmp -s "$out/native.txt" "$out/wasm32.txt"; then
  echo "native and wasm32 agree: $(wc -l <"$out/native.txt") states hashed"
  exit 0
fi
echo "native and wasm32 differ, first at:"
diff "$out/native.txt" "$out/wasm32.txt" | head -4
exit 1
