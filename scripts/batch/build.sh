#!/bin/bash
set -e
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_PREFIX
command=${1:?cargo command}
shift
case "$command" in
build | test | check | clippy | run | bench) ;;
*) echo "unsupported Studio build command: $command"; exit 2 ;;
esac
export TMPDIR=/build/banana/tmp
export ROBLOX_PACKAGES=/data/runner/packages
unset ROBLOX_OPEN_CLOUD_API_KEY
slots=()
for d in /build/banana/studio[2-4]; do
  if [ -n "$FIRST" ] && [ "$FIRST" != "$d" ]; then continue; fi
  if [ -d "$d" ] && [ ! -L "$d" ]; then slots+=("$d"); fi
done
[ "${#slots[@]}" -gt 0 ] || { echo "no valid Studio build slot"; exit 2; }
for arg in "$@"; do
  case "$arg" in
  --) break ;;
  --target-dir | --target-dir=* | --config | --config=*)
    echo "build.sh owns the target directory"; exit 2
    ;;
  esac
done
export CARGO_PROFILE_DEV_LTO=off
unset CARGO_PROFILE_DEV_DEBUG CARGO_INCREMENTAL CARGO_BUILD_BUILD_DIR
export PATH=$HOME/.cargo/bin:$PATH
root=$(git rev-parse --show-toplevel)
lock=$(git rev-parse --absolute-git-dir)/studio-build.lock
exec 7>>"$lock"
flock 7
: > "$lock"
queued=$AHEAD
if [ -n "$AHEAD" ]; then
  exec 6>/data/runner/studio/ahead.lock
  flock 6
fi
while :; do
  if [ -z "$AHEAD" ]; then
    exec 6>/data/runner/studio/ahead.lock
    flock 6
    exec 6>&-
  fi
  own=() rest=()
  for d in "${slots[@]}"; do
    if [ "$(cat "$d/.checkout" 2>/dev/null)" = "$root" ]; then own+=("$d"); else rest+=("$d"); fi
  done
  for d in "${own[@]}" "${rest[@]}"; do
    exec 9>"/data/runner/studio/$(basename "$d").lock"
    flock -n 9 || continue
    export CARGO_TARGET_DIR=$d
    break 2
  done
  [ -n "$queued" ] || {
    exec 8>/data/runner/studio/queue.lock
    flock 8
    queued=1; continue
  }
  sleep 1
done
exec 8>&- 6>&-
free() { df --output=avail -BG /build | tail -1 | tr -dc 0-9; }
clean() {
  if [ "$(free)" -lt 32 ] && [ -d "$1/debug/build" ]; then python3 /data/runner/studio/unused.py "$1/debug/build" delete; fi
  if [ "$(free)" -lt 30 ]; then
    for extra in release wasm32-unknown-emscripten; do
      dir=$1/$extra
      if [ -d "$dir" ] && [ -z "$(find "$dir" -type f -mmin -10 -print -quit)" ]; then rm -rf "$dir"; fi
    done
  fi
  if [ "$(free)" -lt 32 ]; then
    find "$1"/debug/build/{rook-*,xtask} "$1"/debug/incremental -mindepth 1 -maxdepth 1 -mmin +60 -exec rm -rf {} + 2>/dev/null || true
  fi
}
clean "$CARGO_TARGET_DIR"
for d in "${slots[@]}"; do
  if [ "$d" = "$CARGO_TARGET_DIR" ] || [ "$(free)" -ge 30 ]; then continue; fi
  ( flock -n 5 || exit 0; clean "$d" ) 5>"/data/runner/studio/$(basename "$d").lock" 9>&-
done
[ "$(free)" -ge 28 ] || rm -rf "$CARGO_TARGET_DIR/debug/incremental"
[ "$(free)" -ge 27 ] || {
  echo "only $(free) GB free on /build"; exit 1
}
python3 /data/runner/studio/sources.py before "$root" "$CARGO_TARGET_DIR"
echo "$root" >"$CARGO_TARGET_DIR/.checkout"
status=0
(
  echo "$BASHPID" > "$lock" || exit 1
  exec timeout -k 30 1500 nice -n 10 cargo "$command" -j 4 "$@"
) || status=$?
: > "$lock"
if [ "$status" -eq 124 ] || [ "$status" -ge 128 ]; then
  echo "build interrupted, the next build will recheck the checkout" >&2
  exit "$status"
fi
python3 /data/runner/studio/sources.py after "$root" "$CARGO_TARGET_DIR"
exit $status
