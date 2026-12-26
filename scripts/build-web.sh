#!/usr/bin/env bash
# Builds the page into web/dist: the client for wasm32, bound by the wasm-bindgen CLI that matches
# Cargo.lock (installed into a cache if the global one is another version), the WebGL 2 fallback
# (scripts/fetch-webgl.sh), the model kit (scripts/fetch-kit.sh) and the HUD's font.
set -euo pipefail
cd "$(dirname "$0")/.."

# Function names stay in for local profiling and are left out of the public download.
flags=()
if [[ $# == 1 && $1 == --pages ]]; then
  flags+=(--remove-name-section)
elif [[ $# != 0 ]]; then
  echo "usage: scripts/build-web.sh [--pages]" >&2
  exit 2
fi

wanted="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print }' Cargo.lock)"
bindgen=wasm-bindgen
have="$("$bindgen" --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$have" != "$wanted" ]]; then
  root="${XDG_CACHE_HOME:-$HOME/.cache}/wasm-bindgen-cli/$wanted"
  bindgen="$root/bin/wasm-bindgen"
  if [[ ! -x "$bindgen" ]]; then
    echo "installing wasm-bindgen CLI $wanted into $root (found '${have:-none}')" >&2
    cargo install wasm-bindgen-cli --version "$wanted" --locked --root "$root"
  fi
fi

cargo build -p household-client --lib --target wasm32-unknown-unknown --release --locked
rm -rf web/dist
"$bindgen" "${flags[@]}" --target web --no-typescript --out-dir web/dist \
  target/wasm32-unknown-unknown/release/household_client.wasm
cp web/index.html web/icon.svg web/dist/
scripts/fetch-webgl.sh
scripts/fetch-kit.sh
# Without a pinned kit the page plays with plain shapes.
if [[ -f target/household-kit/kit.tar ]]; then
  cp target/household-kit/kit.tar web/dist/household-kit.kit.tar
fi
mkdir -p web/dist/fonts
cp crates/household-client/assets/fonts/* web/dist/fonts/
echo "web/dist is ready: python3 -m http.server -d web/dist"
