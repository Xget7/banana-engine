#!/bin/bash
set -e
cd "$(dirname "$0")"
L=$PWD
cd host
[ ! -r "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
export ROOK_BUILD_CONFIG="$L/rook-offline.toml"
cargo build --offline --manifest-path "$L/draw/Cargo.toml" --release --target-dir "$PWD/target" --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir "$L" target/wasm32-unknown-unknown/release/draw.wasm
wc -c "$L"/draw{.js,_bg.wasm}
