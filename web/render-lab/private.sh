#!/bin/bash
# Build patched copies, never the shared source tree or installed binaries.
set -eu
cd "$(dirname "$0")/../.."
root=$PWD
kind=$1
label=$2
case "$kind" in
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
cp web/render-lab/seal.mjs "$src/web/render-lab/"
cache="$root/out/render-lab/cargo-cache"
mkdir -p "$cache"
ln -s "$cache" "$src/web/host/target"
cd "$src"
if [ "$kind" != control ]; then
  patch -F0 -p1 <"$root/web/render-lab/experiments/$kind.patch"
fi
if [ "$kind" = failures ]; then
  EMSDK="${EMSDK:-$root/.tools/emsdk}" bash web/build.sh "$out"
else
  REPLAY=1 bash web/graphics-check.sh "$out/renderer"
  mv "$out/renderer/"* "$out/"
  rmdir "$out/renderer"
fi
