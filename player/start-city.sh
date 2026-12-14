#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./world.sh
export PORT="${PORT:-4174}" RELAY_CACHE="$PWD/../out/relay-cache" PERF="$PWD/../out/clearview/chrome.jsonl"
test -f "$WORLD"
cargo build --locked --manifest-path model-inspect/Cargo.toml
exec node run.mjs play --serve
