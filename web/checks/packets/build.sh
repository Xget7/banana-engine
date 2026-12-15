#!/bin/bash
# No argument builds the CPU benchmark. A label builds an isolated browser pair.
set -eu
cd "$(dirname "$0")/../../.."
root=$PWD
lab=$root/web/checks/packets
out=$root/out/packet-lab
mkdir -p "$out"
src=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$src"' EXIT
mkdir -p "$src/web/host"
(
  set -o pipefail
  tar --exclude=engine/rook/target -cf - engine | tar -xf - -C "$src"
)
cp -R web/host/.cargo "$src/web/host/"
cp -R web/draw web/rook-offline.toml web/wire.rs "$src/web/"
cp "$lab/codec.rs" "$src/web/draw/src/"
cat "$lab/delta.rs" >>"$src/engine/rook/crates/rook-render/src/remote.rs"
if [ "$#" -gt 0 ]; then
  [[ "$1" =~ ^[a-z0-9_-]+$ ]] || exit 2
  pair=$out/$1
  mkdir "$pair"
  cp -R web/host/{Cargo.*,src,shims} "$src/web/host/"
  cp -R web/{*.rs,*.toml,host.js,link.py,*.sh,decoder,mesh_lod,vendor,controls.luau,sample.*} "$src/web/"
  cp "$lab/codec.rs" "$src/web/"
  mkdir -p "$out/target"
  ln -s "$out/target" "$src/web/host/target"
  cd "$src"
  patch -F0 -p1 <"$lab/pair.patch"
  export CARGO_BUILD_JOBS=2 BINARYEN_CORES=2
  EMSDK="${EMSDK:-$root/.tools/emsdk}" bash web/build.sh "$pair"
  REPLAY=0 bash web/graphics-check.sh "$pair/draw"
  exit 0
fi
sed -i.bak 's/^\[lib\]$/[lib]\
name="packet_bench"/' "$src/web/draw/Cargo.toml"
cp "$lab/cases.rs" "$src/web/draw/src/"
cp "$lab/bench.rs" "$src/web/draw/src/lib.rs"
cd "$src/web/host"
export ROOK_BUILD_CONFIG=$src/web/rook-offline.toml
export CARGO_TARGET_DIR=$out/target
cargo build --release --offline --locked --manifest-path ../draw/Cargo.toml --target wasm32-unknown-unknown -j 2
wasm-bindgen --target nodejs --out-name packets --out-dir "$out" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/packet_bench.wasm"
node -e "require(process.argv[1]).exercise()" "$out/packets.js"
