#!/bin/bash
set -e
O1=${1:+$(mkdir -p "$1" && cd "$1" && pwd)}
cd "$(dirname "$0")"
L=$PWD
cd host
[ ! -r "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
. "${EMSDK:-$L/../.tools/emsdk}/emsdk_env.sh" >/dev/null 2>&1
export ROOK_BUILD_CONFIG="$L/rook-web.toml"
# LINKER names another linker wrapper than link.py, for a build that exports more.
features=engine,platform,scene,content,render,types,audio,dom
if [ "${SPATIAL_LOADING:-0}" = 1 ]; then features+=,rook-scene/spatial-loading-lab; fi
if [ "${OFFLINE_GEOMETRY:-0}" = 1 ]; then features+=,offline-geometry; fi
if [ "${O1:-$L}" = "$L" ] && [[ "${SPATIAL_LOADING:-0}" = 1 || "${OFFLINE_GEOMETRY:-0}" = 1 ]]; then
  echo "Use a private output directory for experimental simulation builds" >&2
  exit 1
fi
profile=release
level=9
if [ "${FAST:-0}" = 1 ]; then
  if [ "${O1:-$L}" = "$L" ]; then
    echo "Use a private output directory for fast simulation builds" >&2
    exit 1
  fi
  profile=fast
  level=1
fi
cargo rustc --offline --profile "$profile" --target wasm32-unknown-emscripten --features "$features" --bin browser -- -C linker="${LINKER:-$L/link.py}"
# The build lands in the folder named as the first argument (run.mjs serves it with SIM=<folder>), or here.
O=${O1:-$L}
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-emscripten/$profile"/browser.{js,wasm} "$O"
gzip "-${level}cn" "$O/browser.wasm" >"$O/browser.wasm.gz"
wc -c "$O"/browser.*
