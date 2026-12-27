#!/bin/bash
. /data/runner/env.sh; export TMPDIR=/build/banana/tmp
I=/data/runner/integrate T=/data/runner/evidence/tools n=${1:?name}; shift
cd /data/runner/agents/solids || exit 2; start=$SECONDS; rm -f "$I/$n-gate"
end(){ echo "$1" > "$I/$n-gate"; printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%FT%H:%M)" "$n" "$((SECONDS-start))" "$(grep -oE '^[a-z]+ exit [0-9]+ [0-9]+s' "$I/$n-check.log" 2>/dev/null | awk '{printf "%s=%s ",$1,$4}')" "$1" >> "$I/times.tsv"; [ "${1%% *}" = ok ]; exit; }
bash $T/handoff.sh --quick "$PWD" > "$I/$n-handoff.log" 2>&1 || end "red handoff"
tickets=$(git log --format=%B origin/main..HEAD | grep -oE 'BE-[0-9]+' | sort -u | xargs)
[ $# -gt 0 ] || end "red no filter"
names=$(cd /data/runner/evidence/relay-coverage && find . -maxdepth 5 -name cases -type d | grep -cE "$(tr ' ' '|' <<<"$*")")
[ "$names" -gt 0 ] || end "red no set in relay-coverage matches: $*"
bash $T/check.sh merge origin/main "$PWD" "$@" > "$I/$n-check.log" 2>&1 || end "red check"
[ "$(cat $I/merge/checked.commit)" = "$(git rev-parse HEAD)" ] || end "red another commit was checked"
cp $I/merge/checked "$I/$n-checked"
ONLY="$tickets $*" AHEAD=1 timeout 2400 python3 /data/runner/studio/regress.py "$I/$n-checked" > "$I/$n-regress.log" 2>&1 || end "red studio"
export CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_TARGET_DIR=/build/banana/check
( cd engine/rook && timeout 900 cargo test --locked -j 5 -p rook-net --tests && timeout 900 cargo clippy --locked -j 5 -p rook-client --features window --all-targets -- -D warnings ) > "$I/$n-extra.log" 2>&1 || end "red net or window"
if git diff --name-only origin/main HEAD | grep -qE 'rook-net|replicat|remote|ownership'; then
  for k in n s; do
    d=$I/two37/$n-$k; rm -rf "$d"; mkdir -p "$d"; cp -r "$I/two37/${k}38/cases" "$d/"
    ROBLOX_PACKAGES=/data/runner/packages timeout 200 "$I/$n-checked" conformance run --observe --dir "$d" > "$d.log" 2>&1 && diff -r "$I/two37/${k}38/observed" "$d/observed" >> "$d.log" || end "red two clients, see $d.log"
  done
fi
end "ok $(git rev-parse HEAD)"
