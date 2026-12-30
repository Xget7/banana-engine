#!/bin/bash
set -euo pipefail
stop() {
  echo "NOT PLACED: $1"; exit 1
}
place() {
  local b=$1 n=b$1 I=/data/runner/integrate T=/data/runner/evidence/tools A=/data/runner/agents free commit w; shift
  [[ "$b" =~ ^[0-9]+$ ]] || stop "invalid batch number"
  . /data/runner/env.sh
  if pgrep -f '[r]egress.py|[b]atch.sh' >/dev/null; then stop "a batch or a replay is running"; fi
  free=$(df --output=avail -BG /build | tail -n 1 | tr -dc 0-9)
  [ "$free" -ge 28 ] || stop "only $free GB free on /build, the gate needs 28"
  for w in own117 shadows solids; do
    [ -z "$(git -C "$A/$w" status --porcelain --untracked-files=no)" ] || stop "$w has changes"
  done
  cd "$A/own117"
  git fetch -q origin
  git checkout -q --detach origin/main
  for commit in "$@"; do
    commit=$(git rev-parse --verify "$commit^{commit}")
    git cherry-pick "$(git merge-base origin/main "$commit")..$commit" >/dev/null || {
      git status --short | grep -E '^(UU|AA|DU|UD)' || true
      git cherry-pick --abort
      stop "$commit does not apply"
    }
  done
  git log --oneline origin/main..HEAD
  bash $T/handoff.sh --quick "$PWD"
  commit=$(git rev-parse HEAD)
  git push -q origin "+$commit:refs/heads/studio-batch$b-wip"
  rm -f "$I/$n"-{built,gate,checked}
  touch "$I/$n-accept"
  for w in shadows solids; do
    git -C "$A/$w" fetch -q origin "studio-batch$b-wip"
    git -C "$A/$w" checkout -q --detach "$commit"
  done
  cat >"$I/$n-build.sh" <<Z
set -e
exec 9>$I/build.lock
flock 9
[ ! -e $I/$n-built ] || exit 0
. /data/runner/env.sh
export TMPDIR=/build/banana/tmp CARGO_NET_OFFLINE=true
cd $A/shadows
[ "\$(git rev-parse HEAD)" = $commit ]
npm run build:sim
npm run build:draw
echo $commit > $I/$n-built
Z
  echo "placed $commit"
}
place "$@" </dev/null
