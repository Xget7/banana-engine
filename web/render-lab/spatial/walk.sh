#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
name=${1:?pass a play build label}
trial=${2:?pass a fresh trial label}
control=${3:-}
[[ "$name" =~ ^[a-z0-9_-]+$ && "$trial" =~ ^[a-z0-9_-]+$ ]]
if [[ -n "$control" ]]; then
  [[ "$control" =~ ^[a-z0-9_-]+$ && -f "out/load-lab/clearview-spatial-$control-1.json" ]]
fi
build="$PWD/out/render-lab/spatial-$name"
grep -Eq '^(control|edge|coverage) play$' "$build/mode"
export DRAW="$build/draw"
test -f "$DRAW/draw_bg.wasm"
unset SIM VIDEO QUERY WORLD_PACKS ROBLOX_OPEN_CLOUD_API_KEY REST_CHECK
report="out/load-lab/clearview-spatial-$trial-1.json"
test ! -e "$report"
# The adaptive walk accepts a sub-native scene, then we require exactly half.
WALK=adaptive node web/checks/loading/bench.mjs clearview "spatial-$trial" 1
node web/render-lab/spatial/walk-report.mjs ${control:+"$control"} "$trial"
