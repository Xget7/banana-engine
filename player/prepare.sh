#!/bin/sh
# Install the outputs of the web build together. No private place data is required.
set -eu
cd "$(dirname "$0")"
web=${WEB_DIR:-../web}
mkdir -p ../out/clearview ../out/tab
for name in browser.js browser.wasm browser.wasm.gz draw.js draw_bg.wasm; do
  if [ ! -s "$web/$name" ]; then
    echo "Missing $web/$name. Build the simulation and renderer in web/ first." >&2
    exit 1
  fi
done
gzip -dc "$web/browser.wasm.gz" | cmp - "$web/browser.wasm"
for name in browser.js browser.wasm browser.wasm.gz draw.js draw_bg.wasm; do
  cmp -s "$web/$name" "$name" || cp "$web/$name" "$name"
done
