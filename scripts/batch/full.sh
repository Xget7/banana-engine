#!/bin/bash
. /data/runner/env.sh; F=/data/runner/integrate/full; mkdir -p $F
exec 9>$F/lock; flock -n 9 || { echo "already playing"; exit 0; }
cp /data/runner/studio/xtask $F/new; c=$(cat /data/runner/studio/xtask.commit)
cmp -s $F/new $F/last && { echo "nothing new since $(cat $F/last.commit)"; exit 0; }
[ -e $F/last ] || { echo "no $F/last to compare with"; exit 2; }
AHEAD=1 timeout 5400 python3 /data/runner/studio/regress.py $F/new $F/last > $F/$c.log 2>&1; e=$?
grep -vE 'not played|^noisy' $F/$c.log | tail -n 20 | cut -c1-200
[ $e = 0 ] && { mv $F/new $F/last; echo "$c" > $F/last.commit; }; exit $e
