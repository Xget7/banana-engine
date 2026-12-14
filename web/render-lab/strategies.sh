#!/bin/bash
# Seal comparable WebGPU renderers from a single private source snapshot.
set -eu
cd "$(dirname "$0")/../.."
tag=${1:?supply a fresh build prefix}
[[ "$tag" =~ ^[a-z0-9_-]+$ ]] || exit 2
unset VISIBILITY HIERARCHY GPU_DRIVEN HLOD CLUSTERS SHADOW_CACHE MAPLESS
bash web/render-lab/private.sh control "$tag-base"
lab="$PWD/out/render-lab"
build() {
  local suffix=$1
  shift
  env REPLAY=1 "$@" bash "$lab/$tag-base/source/web/graphics-check.sh" "$lab/$tag-$suffix"
}
build clusters CLUSTERS=1
build shader MAPLESS=1
build flat VISIBILITY=1
build hierarchy HIERARCHY=1
build indirect GPU_DRIVEN=1
build hlod HLOD=1
build shadows SHADOW_CACHE=1
build combined HIERARCHY=1 GPU_DRIVEN=1 HLOD=1 CLUSTERS=1 SHADOW_CACHE=1 MAPLESS=1
build duo HIERARCHY=1 MAPLESS=1
