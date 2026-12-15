#!/bin/bash
# Build patched copies, never the shared source tree or installed binaries.
set -eu
cd "$(dirname "$0")/../.."
root=$PWD
kind=$1
label=$2
case "$kind" in
two-pixels | lod-full | lod-low) ;;
failures | direct | control | alpha | decal | frustum | angular | coarsest | settled | census | footprint | shorter | primitives | taps | early | faded | packed | sky | organic | uv | opaque | zero) ;;
*)
  echo "unknown experiment" >&2; exit 2
  ;;
esac
[[ "$label" =~ ^[a-z0-9_-]+$ ]]
out="$root/out/render-lab/$label"
mkdir -p "$root/out/render-lab"
mkdir -m 700 "$out"
src="$out/source"
mkdir -p "$src/web/host" "$src/web/render-lab"
# A second experiment can reuse the exact control checkout despite shared edits.
if [ -n "${3:-}" ]; then
  [[ "$3" =~ ^[a-z0-9_-]+$ ]]
  cd "$root/out/render-lab/$3/source"
fi
(
  set -o pipefail
  tar --exclude=engine/rook/target -cf - engine | tar -xf - -C "$src"
)
cp -R web/host/{.cargo,Cargo.*,shims,src} "$src/web/host/"
cp -R web/{*.rs,*.toml,host.js,link.py,*.sh,draw,mesh_lod,vendor,controls.luau,sample.*} "$src/web/"
if [ -d web/decoder ]; then cp -R web/decoder "$src/web/"; fi
cp web/render-lab/seal.mjs "$src/web/render-lab/"
cache="$root/out/render-lab/cargo-cache"
mkdir -p "$cache"
ln -s "$cache" "$src/web/host/target"
cd "$src"
if [ "${PREPARED_PLAYER:-0}" = 1 ]; then
  # Compose the browser player once in a fresh copy. Use this copy as
  # the parent of a separate settled replay to check rendered images.
  [[ "$kind" = control && "$#" = 2 ]] || {
    echo "Use PREPARED_PLAYER=1 with control and a fresh label" >&2
    exit 2
  }
  if [ "${FAST_LIGHT:-0}" = 1 ]; then
    patch -F0 -p1 <"$root/web/render-lab/visibility/diffuse.patch"
    patch -F0 -p1 <"$root/web/render-lab/visibility/two-pixels.patch"
  fi
  if [ "${DISTANT_MATERIALS:-0}" = 1 ]; then
    patch -F0 -p1 <"$root/web/render-lab/visibility/horizon.patch"
    patch -F0 -p1 <"$root/web/render-lab/experiments/zero.patch"
  fi
  if [ "${TEMPORAL:-0}" = 1 ]; then
    patch -F0 -p1 <"$root/web/render-lab/visibility/temporal.patch"
  fi
  if [ "${REFINE_DISTANCE:-0}" = 1 ]; then
    test "${REST_MODE:-0}" = 1
    patch -F0 -p1 <"$root/web/render-lab/visibility/refine.patch"
  fi
  for shader in sky organic uv opaque; do
    patch -F0 -p1 <"$root/web/render-lab/experiments/$shader.patch"
  done
  if [ "${EDGE_REST:-0}" = 1 ]; then
    patch -F0 -p1 <"$root/web/render-lab/spatial/edge.patch"
  fi
  export PREPARED_VISIBILITY=1 TILED=1 TRIM_UPLOADS=1
  REPLAY=0 bash web/graphics-check.sh "$out/player"
  exit 0
fi
if [[ "$kind" = lod-full || "$kind" = lod-low ]]; then
  patch -F0 -p1 <"$root/web/render-lab/visibility/$kind.patch"
elif [ "$kind" = two-pixels ]; then
  patch -F0 -p1 <"$root/web/render-lab/visibility/two-pixels.patch"
elif [ "$kind" != control ]; then
  patch -F0 -p1 <"$root/web/render-lab/experiments/$kind.patch"
fi
if [ "${REFERENCE_DISTANCE:-0}" = 1 ]; then
  test "$kind" = settled
  patch -F0 -p1 <"$root/web/render-lab/visibility/reference.patch"
fi
if [ "${HALF_REPLAY:-0}" = 1 ]; then
  test "$kind" = settled
  patch -F0 -p1 <"$root/web/render-lab/visibility/half.patch"
fi
if [ "$kind" = failures ]; then
  EMSDK="${EMSDK:-$root/.tools/emsdk}" bash web/build.sh "$out"
else
  REPLAY=1 bash web/graphics-check.sh "$out/renderer"
  mv "$out/renderer/"* "$out/"
  rmdir "$out/renderer"
fi
