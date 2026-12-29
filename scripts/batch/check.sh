#!/bin/bash
set -u
mode=${1:?merge, landed or release}
base=${2:-origin/main}
tree=${3:-/data/runner/agents/solids}
case $mode in merge | landed | release) ;; *)
  echo "merge, landed or release"; exit 2
  ;;
esac
if [ $# -gt 3 ]; then shift 3; else set --; fi
cd "$tree" || exit 2
. /data/runner/env.sh
export TMPDIR=/build/banana/tmp
exec 8>/data/runner/integrate/check.lock || exit 2
flock -n 8 || {
  echo "another check owns the integration output"; exit 2
}
[ -e node_modules ] || {
  ln -s /data/runner/agents/solids/node_modules node_modules
  trap 'rm -f "$tree/node_modules"' EXIT
}
if [ "$mode" = landed ]; then
  set -e
  M=/data/runner/integrate/merge
  built=$(cat "$M/checked.commit") || exit 2
  git fetch -q origin
  git diff --quiet "$built" origin/main -- engine/rook ':!engine/rook/docs' || {
    echo "main does not hold the engine checked at $built"; exit 1
  }
  read -r -a sets <"$M/checked.sets"
  [ "${#sets[@]}" -gt 0 ] || {
    echo "missing merge filters"; exit 1
  }
  python3 /data/runner/evidence/tools/replay.py --record "$M/checked" "$M/landed" "${sets[@]}" || exit 1
  Q=/data/runner/studio
  cp "$M/checked" "$M/xtask.new"
  git rev-parse origin/main >"$M/xtask.commit"
  mv "$M/xtask.new" "$M/xtask"
  cp "$M/xtask" "$Q/xtask.new"
  mv "$Q/xtask.new" "$Q/xtask"
  cp "$M/xtask.commit" "$Q/xtask.commit"
  tools=$(git ls-tree --name-only origin/main:scripts/batch)
  for f in $tools; do
    dest=/data/runner/evidence/tools/$f
    git show "origin/main:scripts/batch/$f" >"$dest.new"
    chmod +x "$dest.new"
    mv "$dest.new" "$dest"
  done
  echo "landed $(cat "$M/xtask.commit")"
  exit 0
fi
O=/data/runner/integrate/$mode
mkdir -p "$O"
rm -f "$O"/*.exit "$O"/*.log "$O"/*.stacks "$O/done" "$O/checked.commit" "$O/checked.sets"
T=/data/runner/evidence/tools
export CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=line-tables-only
export CARGO_TARGET_DIR=${CHECK_TARGET:-/build/banana/check}
mkdir -p "$CARGO_TARGET_DIR"
room() { df --output=avail -BG "$CARGO_TARGET_DIR" | tail -1 | tr -dc 0-9; }
trim() {
  local units="$CARGO_TARGET_DIR/debug/build" unit
  [ -d "$units" ] || return 0
  (
    flock -n 9 || exit 0
    for unit in "$units"/rook-*/*/ "$units"/xtask/*/; do
      [ -d "$unit" ] && [ -z "$(find "$unit" -type f -mmin -360 -print -quit)" ] && rm -rf -- "$unit"
    done
    python3 /data/runner/studio/unused.py "$units" delete
  ) 9>"$CARGO_TARGET_DIR/debug/.cargo-build-lock"
}
[ "$(room)" -ge 32 ] || trim
free=$(room)
[ "$free" -ge 27 ] || {
  echo "only $free GB free on the build disk"; exit 2
}
C=(--locked --offline -j 5)
start=$SECONDS
run() {
  local n=$1 s=$2 m=$3 t=$SECONDS e; shift 3
  python3 $T/guard.py "$s" "$m" "$O/$n.log" "$@"
  e=$?
  echo $e >"$O/$n.exit"
  echo "$n exit $e $((SECONDS - t))s"; return $e
}
calm() {
  for _ in $(seq 1 120); do
    [ "$(cut -d' ' -f4 /proc/loadavg | cut -d/ -f1)" -le 8 ] && return
    sleep 5
  done
  echo "still busy after 10 minutes, timing under load"
}
crates=$(git diff --name-only "$base" HEAD | sed -n 's#^engine/rook/\(crates\|apps\)/\([^/]*\)/.*#\2#p' | sort -u)
if [ "$mode" = release ]; then packages=--workspace; else packages=$(sed '/^$/d;s/^/-p /' <<<"$crates" | tr '\n' ' '); fi
simulation=$(grep -vE '^(rook-render|rook-scene|xtask|)$' <<<"$crates")
if [ "$mode" = merge ] && [ -n "$simulation" ] && [ $# = 0 ]; then
  echo "name the Studio set of the area that changed: $simulation"; exit 2
fi
if [ "$mode" = merge ] && [ -n "$simulation" ] && ! grep -qx rook-scene <<<"$crates"; then packages="$packages -p rook-scene"; fi
if [ "$mode" = merge ] && grep -qE '^rook-(lua|physics|navigation|net)' <<<"$crates"; then
  areas=rook-engine
  ! grep -qx rook-lua <<<"$crates" || areas="$areas $(cd engine/rook/crates && echo rook-lua-*)"
  for c in $areas; do grep -qx "$c" <<<"$crates" || packages="$packages -p $c"; done
fi
echo "$mode: ${packages:-no crate}; Studio: ${*:-none}"
run docs 60 180 npm run check:docs
read -ra selected <<<"$packages"
if [ -n "$packages" ]; then
  cd engine/rook
  run fmt 120 120 cargo fmt --all -- --check
  if run compile 600 1500 cargo test "${selected[@]}" --tests --no-run "${C[@]}"; then
    if [ "$mode" = release ] || [ $# -gt 0 ]; then
      run build 600 900 cargo build -p xtask "${C[@]}" && cp "$CARGO_TARGET_DIR/debug/xtask" "$O/checked" && git rev-parse HEAD >"$O/checked.commit" && echo "$@" >"$O/checked.sets" &&
        {
          run studio 600 600 python3 $T/replay.py "$O/checked" "$O/rp" "$@"
          tail -12 "$O/studio.log"
        }
      hosted=conformance/cases/hosted_access/check.sh
      [ -f $hosted ] && [ "$(cat "$O/build.exit" 2>/dev/null)" = 0 ] && run hosted 60 60 sh $hosted "$O/checked" /data/runner/packages
    fi
    run test 150 900 cargo test "${selected[@]}" --tests --no-fail-fast "${C[@]}" -- --test-threads 6 --skip hosting::scale
    if [ "$mode" = release ] || { grep -qx rook-engine <<<"$crates" && git diff --name-only "$base" HEAD | grep -qE 'hosting|rook-net|replicat'; }; then
      calm
      run timing 300 600 cargo test "${selected[@]}" --tests "${C[@]}" -- --test-threads 1 --nocapture hosting::scale
    fi
    run lint 600 1200 cargo clippy "${selected[@]}" --all-targets "${C[@]}" -- -D warnings
    [ "$mode" = release ] && run doctest 600 900 cargo test --workspace --doc "${C[@]}"
  fi
  cd "$tree"
fi
[ "$mode" = release ] && run quality 120 300 npm run test:quality
echo "total $((SECONDS - start))s"
touch "$O/done"
bad=$(grep -Lx 0 "$O"/*.exit)
[ -z "$bad" ] || {
  echo "FAILED $bad"; exit 1
}
