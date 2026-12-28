#!/bin/bash
# Alternate build in a separate Cargo profile. Leave the playable build intact.
set -e
cd "$(dirname "$0")"
L=$PWD
cd host
[ ! -r "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
. "${EMSDK:-$L/../.tools/emsdk}/emsdk_env.sh" >/dev/null 2>&1
export ROOK_BUILD_CONFIG="$L/rook-offline.toml"
cargo --config 'profile.compact.inherits="release"' --config 'profile.compact.opt-level="s"' --config 'profile.compact.lto="thin"' rustc --offline --profile compact --target wasm32-unknown-emscripten --features engine,platform,scene,content,render --bin browser -- -C linker="$L/link.py"
cp target/wasm32-unknown-emscripten/compact/browser.js "$L/compact.js"
cp target/wasm32-unknown-emscripten/compact/browser.wasm "$L/compact.wasm"
cd "$L"
gzip -9cn compact.wasm >compact.wasm.gz
node sizes.mjs compact.wasm
