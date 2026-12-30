#!/bin/bash
. /data/runner/env.sh
export TMPDIR=/build/banana/tmp
I=/data/runner/integrate T=/data/runner/evidence/tools n=${1:?name}; shift
[[ "$n" =~ ^[A-Za-z0-9][A-Za-z0-9_-]*$ ]] || {
  echo "invalid batch name"; exit 2
}
exec 9>"$I/batch.lock" || exit 2
flock -n 9 || {
  echo "another batch owns the integration checkout"; exit 2
}
cd /data/runner/agents/solids || exit 2
start=$SECONDS
rm -f "$I/$n"-{gate,checked,handoff.log,check.log,regress.log,window.log,net.log}
end() {
  echo "$1" >"$I/$n-gate"
  printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%FT%H:%M)" "$n" "$((SECONDS - start))" "$(grep -oE '^[a-z]+ exit [0-9]+ [0-9]+s' "$I/$n-check.log" 2>/dev/null | awk '{printf "%s=%s ",$1,$4}')" "$1" >>"$I/times.tsv"
  [ "${1%% *}" = ok ]; exit
}
bash $T/handoff.sh --quick "$PWD" >"$I/$n-handoff.log" 2>&1 || end "red handoff"
head=$(git rev-parse HEAD) || end "red no commit"
tickets=$(git log --format=%B origin/main..HEAD | grep -oE 'BE-[0-9]+' | sort -u | xargs)
[ $# -gt 0 ] || end "red no filter"
for filter in "$@"; do
  [[ "$filter" =~ ^[A-Za-z0-9_./-]+$ ]] && [[ "$filter" != -* ]] || end "red invalid set filter"
done
python3 "$T/replay.py" --select "$@" || end "red no set in relay-coverage matches: $*"
bash $T/check.sh merge origin/main "$PWD" "$@" >"$I/$n-check.log" 2>&1 || end "red check"
[ "$(cat $I/merge/checked.commit)" = "$head" ] || end "red another commit was checked"
cp $I/merge/checked "$I/$n-checked" || end "red copy failed"
touched=$(
  set -o pipefail
  git diff --name-only origin/main HEAD | python3 "$T/touched.py"
) || end "red touched"
ACCEPT="$I/$n-accept" ONLY="$tickets $* $touched" AHEAD=1 timeout 2400 python3 /data/runner/studio/regress.py "$I/$n-checked" >"$I/$n-regress.log" 2>&1 || end "red studio"
read -r before now < <(sed -n 's/.*runners \([0-9a-f]*\) -> \([0-9a-f]*\)$/\1 \2/p' "$I/$n-regress.log")
timeout 300 python3 -B "$T/drift.py" "$before" "$now" "$I/$n-away" >"$I/$n-further.log" 2>&1 || end "red further"
changed=$(git diff --name-only origin/main HEAD) || end "red diff"
export CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_TARGET_DIR=/build/banana/check
if grep -qE 'rook-client|window' <<<"$changed"; then
  (cd engine/rook && timeout 900 cargo clippy --locked -j 5 -p rook-client --features window --all-targets -- -D warnings) >"$I/$n-window.log" 2>&1 || end "red window"
fi
if grep -qE 'rook-net|replicat|remote|ownership|humanoid|characters' <<<"$changed"; then
  if ! grep -q '/rook-net/' <<<"$changed"; then
    (cd engine/rook && timeout 900 cargo test --locked -j 5 -p rook-net --tests) >"$I/$n-net.log" 2>&1 || end "red net"
  fi
  spawned() { (cd "$1" && find . -type f | sort | xargs -r grep -H '' | sed -E 's/(P1 at=)-(2[4-9]|3[0-6]),-([4-9]|1[0-6]) /\1spawn /'); }
  for k in n s; do
    d=$(mktemp -d "$I/two37/$n-$k.XXXXXX") || end "red two clients folder"
    cp -r "$I/two37/${k}38/cases" "$d/" || end "red two clients inputs"
    { ROBLOX_PACKAGES=/data/runner/packages timeout 200 "$I/$n-checked" conformance run --observe --dir "$d" >"$d.log" 2>&1 &&
      diff <(spawned "$I/two37/${k}38/observed") <(spawned "$d/observed") >>"$d.log"; } || end "red two clients, see $d.log"
  done
fi
{ [ "$(git rev-parse HEAD)" = "$head" ] && git diff --quiet HEAD; } || end "red checkout changed"
end "ok $head"
