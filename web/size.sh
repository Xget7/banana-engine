#!/bin/bash
set -e
cd "$(dirname "$0")"
"${EMSDK:-../.tools/emsdk}"/upstream/bin/wasm-opt browser.wasm --enable-exception-handling --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue --enable-mutable-globals -Oz -o small.wasm
node sizes.mjs host/target/wasm32-unknown-emscripten/release/headless.wasm browser.wasm small.wasm draw_bg.wasm
gzip -9cn small.wasm > small.wasm.gz
