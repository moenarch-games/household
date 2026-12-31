#!/usr/bin/env bash
# Packs the kit the page fetches, assets/kits/household-kit, into <out>/household-kit.kit.tar (default target/kits):
# one request for all the models. scripts/build-web.sh puts it beside the page.
#
#   scripts/pack-kits.sh [OUT]
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-target/kits}"
mkdir -p "$out"
# The same bytes from the same files: sorted, without the time, the owner or what the page does not read.
(cd assets/kits/household-kit && tar --format=ustar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
  --exclude=lineage.json -cf - -- *) >"$out/household-kit.kit.tar"
