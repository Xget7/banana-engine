#!/bin/bash
# Cover opt-in paths without reading private recordings or publishing a player.
set -eu
cd "$(dirname "$0")/../../.."
# Each experiment must still apply to a fresh copy of this checkout.
for experiment in web/render-lab/experiments/*.patch web/render-lab/visibility/*.patch; do
  git apply --check "$experiment"
done
cargo test --locked --manifest-path engine/rook/Cargo.toml \
  -p rook-render -p rook-scene --lib --all-features --quiet

# Both bank types serialize as a MessagePack map. An empty bank has no matches.
cd web/host
bank=$(mktemp)
trap 'rm -f "$bank"' EXIT
printf '\200' >"$bank"
export ROOK_BUILD_CONFIG="$PWD/../rook-offline.toml"
export ROOK_BAKED_LODS="$bank" ROOK_WELDED_MESHES="$bank"
cargo check --locked --manifest-path ../draw/Cargo.toml --target-dir "$PWD/target" \
  --target wasm32-unknown-unknown --all-features --quiet
