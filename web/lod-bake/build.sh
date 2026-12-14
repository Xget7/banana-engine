#!/bin/bash
# Compile both geometry tables into a private draw build. The same assets can
# be used at different frame indices and under different scene object IDs.
set -euo pipefail
if [ "$#" -ne 2 ] || [ ! -f "$1/manifest.json" ]; then
  echo 'Usage: bash web/lod-bake/build.sh <recording directory> <new output directory>' >&2
  exit 2
fi
umask 077
mkdir "$2"
output=$(cd "$2" && pwd)
web=$(cd "$(dirname "$0")/.." && pwd)
baker=(cargo run --offline --locked --release --manifest-path "$web/lod-bake/Cargo.toml" --)
export ROOK_BAKED_LODS="$output/levels.msgpack"
export ROOK_WELDED_MESHES="$output/vertices.msgpack"
"${baker[@]}" "$1" "$ROOK_BAKED_LODS"
"${baker[@]}" --weld "$1" "$ROOK_WELDED_MESHES"
bash "$web/graphics-check.sh" "$output/draw"
