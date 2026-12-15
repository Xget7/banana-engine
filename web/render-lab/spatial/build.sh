#!/bin/bash
# Only patch archived sources. One isolated, immutable output per build.
set -euo pipefail
cd "$(dirname "$0")/../../.."
root=$PWD
lab=$root/web/render-lab/spatial
name=${1:?pass a fresh label}
arm=${2:?native, control, edge or coverage}
mode=${3:?replay or play}
[[ "$name" =~ ^[a-z0-9_-]+$ && "$arm" =~ ^(native|control|edge|coverage)$ && "$mode" =~ ^(replay|play)$ ]]
out=$root/out/render-lab/spatial-$name
tape=$root/out/render-lab/bananaengine-raw
test -s "$tape/manifest.json"
mkdir -m 700 "$out"
mkdir "$out/src"
revision=${SPATIAL_REVISION:-HEAD}
[[ "$revision" == HEAD || "$revision" =~ ^[0-9a-f]{7,40}$ ]]
git rev-parse --verify "$revision^{commit}" >"$out/revision"
git archive "$(cat "$out/revision")" engine web | tar -xf - -C "$out/src"
cd "$out/src"
key=$(cat "$tape/manifest.json" web/lod-bake/{Cargo.lock,*.rs} web/mesh_lod/*.rs | shasum -a 256 | cut -d' ' -f1)
cache=$root/out/render-lab/geometry-$key
export ROOK_WELDED_MESHES=$cache/vertices ROOK_BAKED_LODS=$cache/levels
test -s "$cache/vertices" && test -s "$cache/levels" || {
  echo "Build the visibility lab fast player first to populate $cache" >&2
  exit 1
}
for change in visibility/diffuse visibility/two-pixels experiments/{sky,organic,uv,opaque}; do
  patch -F0 -p1 <"web/render-lab/$change.patch"
done
if [[ "$arm" != native ]]; then patch -F0 -p1 <"$lab/half.patch"; fi
if [[ "$arm" == edge || "$arm" == coverage ]]; then patch -F0 -p1 <"$lab/edge.patch"; fi
if [[ "$arm" == coverage ]]; then patch -F0 -p1 <"$lab/coverage.patch"; fi
unset MAPLESS PROJECTED_SIZE VISIBILITY HIERARCHY GPU_DRIVEN HLOD CLUSTERS SHADOW_CACHE CHUNKS COMPACT_TRANSPARENCY BUNDLES REST_MODE
export REPLAY=0
if [[ "$mode" == replay ]]; then
  patch -F0 -p1 <web/render-lab/experiments/settled.patch
  export REPLAY=1
fi
export DISTANCE_PROXY=1 PREPARED_VISIBILITY=1 TILED=1 TRIM_UPLOADS=1 FIXED_DETAIL=1 FULL_RESOLUTION=1
mkdir -p "$root/out/render-lab/cargo-cache"
ln -s "$root/out/render-lab/cargo-cache" web/host/target
echo "$arm $mode" >"$out/mode"
bash web/graphics-check.sh "$out/draw"
if [[ "$mode" == replay ]]; then
  ln -s "spatial-$name/draw" "$root/out/render-lab/spatial-$name-img"
fi
