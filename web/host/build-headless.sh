#!/bin/bash
# Builds the headless WebAssembly runner. Run from anywhere.
set -u
H=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$H/../.." && pwd)
[ ! -r "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
. "${EMSDK:-$ROOT/.tools/emsdk}/emsdk_env.sh" >/dev/null 2>&1
export ROOK_BUILD_CONFIG="$ROOT/web/rook-offline.toml"
cd "$H" || exit 1
mkdir -p "$ROOT/out/wasm"
start=$(date +%s)
cargo build --release --target wasm32-unknown-emscripten --features engine,platform --bin headless >"$ROOT/out/wasm/headless-build.log" 2>&1
code=$?
echo "build exit=$code in $(($(date +%s) - start))s errors=$(grep -c '^error' "$ROOT/out/wasm/headless-build.log")"
if [ "$code" -ne 0 ]; then exit "$code"; fi
ls -la target/wasm32-unknown-emscripten/release/headless.{js,wasm}
