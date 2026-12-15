#!/bin/bash
# Sample the browser player with the installed simulation.
set -euo pipefail
cd "$(dirname "$0")/../../.."
label=${1:?Pass the build label}
arm=${2:-player}
[[ "$label" =~ ^[a-z0-9_-]+$ && "$arm" =~ ^(player|distance)$ ]]
export DRAW="$PWD/out/render-lab/$label-player/$arm"
test -f "$DRAW/draw_bg.wasm"
trial="$label-$arm-$(date +%Y%m%d-%H%M%S)"
unset REST_CHECK SIM VIDEO WALK QUERY ROBLOX_OPEN_CLOUD_API_KEY
case "${3:-spawn}" in
full)
  export WALK=1
  trial="$trial-full"
  ;;
rest | detail)
  export WALK=adaptive REST_CHECK="$3"
  trial="$trial-$3"
  ;;
walk)
  export WALK=adaptive
  trial="$trial-walk"
  ;;
spawn) ;;
*)
  echo "Expected spawn, walk, rest, detail or full" >&2; exit 2
  ;;
esac
export STABLE_CONTENT=1 RENDER_PROBE=1
node --input-type=module - clearview "$trial" 1 <<'JS'
import { quiet } from './web/render-lab/host.mjs';
await quiet();
await import('./web/checks/loading/bench.mjs');
JS
echo "out/load-lab/clearview-$trial-1.json"
