#!/usr/bin/env bash
# Fetches the pinned model kit (assets/household-kit.pin.json, a build of moritzbrantner/asset-tooling)
# into target/household-kit, with its archive as kit.tar for the page. While no kit is pinned the
# game shows plain shapes.
set -euo pipefail
cd "$(dirname "$0")/.."

pin=assets/household-kit.pin.json
folder=target/household-kit
field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1])).get(sys.argv[2], ""))' "$pin" "$1"; }
matches() { echo "$1  $2" | sha256sum --check --status; }

url="$(field tarUrl)"
sum="$(field tarSha256)"
if [[ -z "$url" ]]; then
  rm -rf "$folder"
  echo "no kit is pinned: plain shapes"
  exit 0
fi
if [[ -f "$folder/kit.tar" ]] && matches "$sum" "$folder/kit.tar"; then
  exit 0
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl --fail --location --silent --show-error --retry 3 --max-time 300 --max-filesize 33554432 \
  --output "$work/kit.tar" "$url"
if ! matches "$sum" "$work/kit.tar"; then
  echo "$url is not the build $pin names" >&2
  exit 1
fi
mkdir "$work/kit"
tar -xf "$work/kit.tar" -C "$work/kit" --no-same-owner --no-same-permissions
mv "$work/kit.tar" "$work/kit/"
rm -rf "$folder"
mkdir -p target
mv "$work/kit" "$folder"
echo "the model kit is in $folder"
