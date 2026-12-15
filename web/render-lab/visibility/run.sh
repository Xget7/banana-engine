#!/bin/bash
# Usage: bash web/render-lab/visibility/run.sh [occlusion|occlusion-player|lod-map|all|build|proxy|fast|native|quality|temporal|temporal-detail|detail-reference|edge-rest|spatial-control|images|speed|diff|report|play|play-distance] [label] [tape]
set -euo pipefail
cd "$(dirname "$0")/../../.."
mode=${1:-all}
label=${2:-visibility-$(date +%Y%m%d-%H%M%S)}
tape=${3:-bananaengine-raw}
report=${4:-$label}
for name in "$label" "$tape" "$report"; do
  [[ "$name" =~ ^[a-z0-9_-]+$ ]] || {
    echo "Invalid label or tape name" >&2; exit 2
  }
done
lab=web/render-lab
out="$PWD/out/render-lab"
base="$label-base"
cpu="$label-cpu"
demo="$label-demo"
small="$label-distance"
echo "Run $label"
unset REFERENCE_DISTANCE REFINE_DISTANCE EDGE_REST REST_MODE TEMPORAL HALF_REPLAY FULL_RESOLUTION DISTANT_MATERIALS FAST_LIGHT DISTANCE_PROXY PREPARED_PLAYER PREPARED_VISIBILITY PROJECTED_SIZE CHUNKS HIERARCHY TILED TRIM_UPLOADS
unset ROOK_BAKED_LODS ROOK_WELDED_MESHES REPLAY FIXED_DETAIL VISIBILITY SHADOW_CACHE
unset GPU_DRIVEN HLOD CLUSTERS BUNDLES COMPACT_TRANSPARENCY MAPLESS MESH_UV

unset IMAGES THROUGHPUT SCREEN REJECT_EARLY PASS_PROBE

geometry_cache() {
  local recording="$out/$tape" key
  test -f "$recording/manifest.json" || {
    echo "Missing recording $recording" >&2; exit 1
  }
  key=$(cat "$recording/manifest.json" web/lod-bake/{Cargo.lock,*.rs} web/mesh_lod/*.rs | shasum -a 256 | cut -d' ' -f1)
  echo "$out/geometry-$key"
}

bake() {
  local cache=$1 recording="$out/$tape"
  mkdir -p "$cache"
  local baker=(cargo run --offline --locked --release --manifest-path web/lod-bake/Cargo.toml --)
  if [ ! -f "$cache/vertices" ]; then
    "${baker[@]}" --weld "$recording" "$cache/vertices-$$"
    mv "$cache/vertices-$$" "$cache/vertices"
  fi
  if [ ! -f "$cache/levels" ]; then
    "${baker[@]}" --two-levels "$recording" "$cache/levels-$$"
    mv "$cache/levels-$$" "$cache/levels"
  fi
}

build_variants() {
  local ROOK_WELDED_MESHES ROOK_BAKED_LODS TILED TRIM_UPLOADS PREPARED_VISIBILITY PROJECTED_SIZE CHUNKS HIERARCHY DISTANCE_PROXY
  local cache
  cache=$(geometry_cache)
  bake "$cache"
  if [[ "$mode" =~ ^(proxy|fast|native|quality|temporal|temporal-detail|edge-rest|spatial-control)$ ]]; then
    if [ "$mode" = native ] || [ "$mode" = quality ]; then export FULL_RESOLUTION=1; fi
    if [ "$mode" = quality ]; then export DISTANT_MATERIALS=1; fi
    if [[ "$mode" =~ ^(fast|temporal|temporal-detail|edge-rest|spatial-control)$ ]]; then export FAST_LIGHT=1; fi
    if [[ "$mode" =~ ^(temporal|temporal-detail)$ ]]; then export REST_MODE=1 TEMPORAL=1; fi
    if [ "$mode" = temporal-detail ]; then export REFINE_DISTANCE=1; fi
    if [ "$mode" = edge-rest ]; then export REST_MODE=1 EDGE_REST=1; fi
    export ROOK_WELDED_MESHES="$cache/vertices" ROOK_BAKED_LODS="$cache/levels"
    export DISTANCE_PROXY=1 TILED=1 TRIM_UPLOADS=1
    PREPARED_PLAYER=1 bash "$lab/private.sh" control "$label-player"
    if [ "$mode" = spatial-control ]; then
      bash "$lab/private.sh" settled "$label-full" "$label-player"
    fi
    if [[ "$mode" =~ ^(temporal|edge-rest|spatial-control)$ ]]; then export HALF_REPLAY=1; fi
    bash "$lab/private.sh" settled "$label-img" "$label-player"
    return
  fi
  bash "$lab/private.sh" settled "$base"
  PREPARED_VISIBILITY=1 bash "$lab/private.sh" control "$cpu" "$base"
  export ROOK_WELDED_MESHES="$cache/vertices"
  PREPARED_PLAYER=1 bash "$lab/private.sh" control "$label-player"
  export TILED=1 TRIM_UPLOADS=1 PREPARED_VISIBILITY=1
  bash "$lab/private.sh" settled "$demo" "$label-player"
  export ROOK_BAKED_LODS="$cache/levels" PROJECTED_SIZE=1 CHUNKS=1 HIERARCHY=1
  bash "$lab/private.sh" control "$small" "$demo"
  bash "$out/$label-player/source/web/graphics-check.sh" "$out/$label-player/distance"
}

main() {
  case "$mode" in
  all | build | proxy | fast | native | quality | temporal | temporal-detail | edge-rest | spatial-control) build_variants ;;
  occlusion-player)
    cache=$(geometry_cache)
    bake "$cache"
    HIERARCHY=1 ROOK_BAKED_LODS="$cache/levels" bash web/graphics-check.sh "$out/$label-player/player"
    ;;
  occlusion)
    cache=$(geometry_cache)
    bake "$cache"
    export ROOK_BAKED_LODS="$cache/levels"
    HIERARCHY=1 bash "$lab/private.sh" settled "$label-cull"
    bash "$lab/private.sh" frustum "$label-frustum" "$label-cull"
    IMAGES=1 node "$lab/bench.mjs" "$tape" "$report-images" "$label-frustum" "$label-cull"
    node "$lab/visibility/occlusion.mjs" "$out/$report-images.json"
    ;;
  lod-map)
    cache=$(geometry_cache)
    bake "$cache"
    export ROOK_BAKED_LODS="$cache/levels"
    bash "$lab/private.sh" settled "$label-normal"
    bash "$lab/private.sh" lod-full "$label-full" "$label-normal"
    bash "$lab/private.sh" lod-low "$label-low" "$label-normal"
    SCREEN=1 SAVE_SHOTS=1 node "$lab/bench.mjs" "$tape" "$report" "$label-full" "$label-normal" "$label-low" "$label-full"
    node "$lab/visibility/map.mjs" "$report"
    ;;
  detail-reference)
    cache=$(geometry_cache)
    bake "$cache"
    export ROOK_WELDED_MESHES="$cache/vertices" ROOK_BAKED_LODS="$cache/levels"
    export REST_MODE=1 DISTANCE_PROXY=1 TILED=1 TRIM_UPLOADS=1
    REFERENCE_DISTANCE=1 bash "$lab/private.sh" settled "$label-reference" "$label-player"
    ;;
  diff)
    local cache
    cache=$(geometry_cache)
    export ROOK_WELDED_MESHES="$cache/vertices" ROOK_BAKED_LODS="$cache/levels"
    export TILED=1 TRIM_UPLOADS=1 PROJECTED_SIZE=1 CHUNKS=1 HIERARCHY=1
    if [ ! -f "$out/$label-two/replay.sha256" ]; then
      bash "$lab/private.sh" two-pixels "$label-two" "$small"
    fi
    SCREEN=1 node "$lab/bench.mjs" "$tape" "$report-diff" "$base" "$small" "$label-two"
    node "$lab/visibility/report.mjs" "$out/$report-diff.json"
    ;;
  play | play-distance)
    arm=player
    if [ "$mode" = play-distance ]; then arm=distance; fi
    export DRAW="$out/$label-player/$arm" PORT="${PORT:-4180}"
    test -f "$DRAW/draw_bg.wasm" || {
      echo "Missing build $DRAW" >&2; exit 1
    }
    exec sh player/start-city.sh
    ;;
  report | images | speed) ;;
  *)
    echo "Unknown command $mode" >&2; exit 2
    ;;
  esac
  if [ "$mode" = images ] || [ "$mode" = all ]; then
    IMAGES=1 node "$lab/bench.mjs" "$tape" "$report-images" "$base" "$cpu" "$demo" "$small"
  fi
  if [ "$mode" = speed ] || [ "$mode" = all ]; then
    THROUGHPUT=1 node "$lab/bench.mjs" "$tape" "$report-speed" "$base" "$cpu" "$demo" "$small" "$small" "$demo" "$cpu" "$base"
  fi
  if [ "$mode" = report ] || [ "$mode" = all ]; then
    node "$lab/visibility/report.mjs" "$out/$report-images.json" "$out/$report-speed.json"
  fi
}

main
