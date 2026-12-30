#!/bin/bash
. /data/runner/env.sh
F=/data/runner/integrate/full
mkdir -p $F
exec 9>$F/lock
flock -n 9 || {
  echo "already playing"; exit 0
}
cp /data/runner/studio/xtask $F/new || exit 2
c=$(cat /data/runner/studio/xtask.commit) || exit 2
cmp -s $F/new $F/last && {
  echo "nothing new since $(cat $F/last.commit)"; exit 0
}
[ -e $F/last ] || {
  echo "no $F/last to compare with"; exit 2
}
cat /data/runner/integrate/b*-accept >$F/accept 2>/dev/null
nice -n 19 env -u ONLY -u AHEAD ACCEPT=$F/accept timeout 5400 python3 /data/runner/studio/regress.py --full $F/new $F/last >"$F/$c.log" 2>&1
e=$?
grep -vE 'not played|^noisy' "$F/$c.log" | tail -n 20 | cut -c1-200
read -r before now < <(sed -n 's/.*runners \([0-9a-f]*\) -> \([0-9a-f]*\)$/\1 \2/p' "$F/$c.log")
timeout 300 python3 -B /data/runner/evidence/tools/drift.py "$before" "$now" | tee -a "$F/$c.log" | grep -iE '^further' | cut -c1-200
[ $e = 0 ] && {
  mv $F/new $F/last
  echo "$c" >$F/last.commit
}; exit $e
