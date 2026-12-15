#!/bin/bash
# Check the production batching code and build the browser renderer without
# replacing the files in use by a live session. Pass an empty output folder.
set -eu
cd "$(dirname "$0")"
out=${1:-$(mktemp -d)}
mkdir -p "$out"
out=$(cd "$out" && pwd)
if [ -n "$(ls -A "$out")" ]; then
  echo "Expected an empty output folder" >&2; exit 1
fi
echo "Graphics check output: $out"
lab=$PWD
rustc --edition 2024 --test --crate-name graphics_checks -o "$out/checks" - <<RUST
#[path="$lab/../engine/rook/crates/rook-render/src/renderer/effects/particles/batch.rs"]
mod batch;
#[path="$lab/draw/src/rest.rs"]
mod rest;
RUST
"$out/checks"
cd host
export ROOK_BUILD_CONFIG="$lab/rook-offline.toml"
build_args=()
if [ "${REPLAY:-0}" = 1 ]; then build_args+=(--features replay); fi
if [ "${REST_MODE:-0}" = 1 ]; then build_args+=(--features rest-lab); fi
if [ "${WEB_DETAIL:-0}" = 1 ]; then build_args+=(--features web-detail); fi
if [ "${FIXED_DETAIL:-0}" = 1 ]; then build_args+=(--features fixed-detail-lab); fi
if [ "${MAPLESS:-0}" = 1 ]; then build_args+=(--features mapless-lab); fi
if [ "${FULL_RESOLUTION:-0}" = 1 ]; then build_args+=(--features full-resolution-lab); fi
if [ "${DISTANCE_PROXY:-0}" = 1 ]; then build_args+=(--features distance-proxy-lab); fi
if [ "${PROJECTED_SIZE:-0}" = 1 ]; then build_args+=(--features rook-render/projected-size-lab); fi
if [ "${PREPARED_VISIBILITY:-0}" = 1 ]; then build_args+=(--features rook-render/prepared-visibility-lab); fi
if [ "${VISIBILITY:-0}" = 1 ]; then build_args+=(--features rook-render/visibility-lab); fi
if [ "${HIERARCHY:-0}" = 1 ]; then build_args+=(--features rook-render/hierarchy-lab); fi
if [ "${GPU_DRIVEN:-0}" = 1 ]; then build_args+=(--features rook-render/gpu-driven-lab); fi
if [ "${HLOD:-0}" = 1 ]; then build_args+=(--features rook-render/hlod-lab); fi
if [ "${CLUSTERS:-0}" = 1 ]; then build_args+=(--features rook-render/clusters-lab); fi
if [ "${SHADOW_CACHE:-0}" = 1 ]; then build_args+=(--features rook-render/shadow-cache-lab); fi
if [ "${SKY_SAMPLING:-0}" = 1 ]; then build_args+=(--features rook-render/sky-sampling-lab); fi
if [ "${CHUNKS:-0}" = 1 ]; then build_args+=(--features rook-render/spatial-chunks-lab); fi
if [ "${COMPACT_TRANSPARENCY:-0}" = 1 ]; then build_args+=(--features rook-render/compact-transparency-lab); fi
if [ "${TILED:-0}" = 1 ]; then build_args+=(--features rook-render/tiled-transparency-lab); fi
if [ "${ORGANIC_PROJECTION:-0}" = 1 ]; then build_args+=(--features rook-render/organic-projection-lab); fi
if [ "${MESH_UV:-0}" = 1 ]; then build_args+=(--features rook-render/mesh-uv-lab); fi
if [ "${TRIM_UPLOADS:-0}" = 1 ]; then build_args+=(--features rook-render/transparent-upload-lab); fi
if [ "${BUNDLES:-0}" = 1 ]; then build_args+=(--features rook-render/bundles-lab); fi
if [ "${OPAQUE_PART:-0}" = 1 ]; then build_args+=(--features rook-render/opaque-part-lab); fi
if [ -n "${ROOK_BAKED_LODS:-}" ]; then
  [[ "$ROOK_BAKED_LODS" = /* && -f "$ROOK_BAKED_LODS" ]] || {
    echo "Expected an absolute mesh sidecar path" >&2; exit 1
  }
  build_args+=(--features baked-lod)
fi
if [ -n "${ROOK_WELDED_MESHES:-}" ]; then
  [[ "$ROOK_WELDED_MESHES" = /* && -f "$ROOK_WELDED_MESHES" ]] || {
    echo "Expected an absolute weld sidecar path" >&2; exit 1
  }
  build_args+=(--features welded-mesh)
fi
# With no variant flags this must match draw.sh. A replay control or a
# single-feature experiment must not silently inherit the player switches.
if [ "${#build_args[@]}" -gt 0 ]; then build_args+=(--no-default-features); fi
# Cargo drops its lock before bindgen reads draw.wasm. Hold the same
# open descriptor through packaging, including builds sharing a symlinked target.
mkdir -p target
exec 9>target/.draw-package.lock
python3 -c 'import fcntl; fcntl.flock(9, fcntl.LOCK_EX)'
cargo build ${build_args[@]+"${build_args[@]}"} --offline --locked --manifest-path "$lab/draw/Cargo.toml" --release --target-dir "$PWD/target" --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir "$out" target/wasm32-unknown-unknown/release/draw.wasm
exec 9>&-
cd "$out"
node --input-type=module <<'JS'
import {initSync} from './draw.js';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const wasm = initSync({module:readFileSync('draw_bg.wasm')});
for (const method of ['camera','frame','resize','stats','stage','enable_interactive','backlogged']) assert.equal(typeof wasm['view_'+method], 'function');
console.log('Renderer instantiated and View exports verified');
JS
if [ "${REPLAY:-0}" = 1 ]; then node "$lab/render-lab/seal.mjs"; fi
