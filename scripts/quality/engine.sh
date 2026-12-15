#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
# The CLI serves compressed WASM. The codec tests compile the raw binary.
SIM=${SIM:-"$PWD/web"}
for file in browser.js browser.wasm browser.wasm.gz; do
  if [ ! -s "$SIM/$file" ]; then
    echo "Missing $SIM/$file. Set SIM to a complete simulation build. See docs/web/setup.md." >&2
    exit 1
  fi
done
SIM=$(cd "$SIM" && pwd)
export SIM
node --test web/tests/*.test.mjs web/render-lab/*.test.mjs
