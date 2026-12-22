#!/bin/sh
set -eu
cd "$(dirname "$0")"
saved() { node --env-file-if-exists=../.env -p "process.env.$1 || ''"; }
WORLD="$(saved WORLD)"
. ./world.sh
PORT="$(saved PORT)"
export PORT="${PORT:-4173}" RELAY_CACHE="$PWD/../out/relay-cache" PERF="$PWD/../out/clearview/chrome.jsonl"
test -f "$WORLD"
if ! command -v cargo >/dev/null 2>&1 && [ -r "$HOME/.cargo/env" ]; then
  . "$HOME/.cargo/env"
fi
cargo build --locked --manifest-path model-inspect/Cargo.toml
cd ../web
node --env-file-if-exists=../.env server/packages.mjs
export ADDON=../player
exec node --env-file-if-exists=../.env run.mjs play --serve
