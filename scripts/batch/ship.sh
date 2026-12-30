#!/bin/bash
set -eu
S=${WORK:?} H=${BANANA_RUNNER:?} M=${BANANA_ENGINE:?} I=/data/runner/integrate
b=$1 n=$2 v=$S/$2 record=$3 B=$M/web/graphics-before-batch$1
stop() {
  echo "NOT PUBLISHED: $1"; exit 1
}
[[ "$n" =~ ^[A-Za-z0-9][A-Za-z0-9_-]*$ && "$b" =~ ^[0-9]+$ ]] || stop "invalid batch name or number"
gate=$(ssh -n "$H" "cat $I/$n-gate")
[ "${gate%% *}" = ok ] || stop "gate is $gate"
checked=${gate#ok }
[ -s "$S/$n-page.ok" ] && [ "$(cat "$S/$n-page.ok")" = "$(shasum -a 256 "$v/browser.wasm" | cut -d' ' -f1)" ] || stop "the page of these files did not pass"
[ -s "$record" ] && [ ! -e "$B" ] || stop "no record, or $B exists"
sum() { shasum -a 256 "$v/$1" | cut -c1-16; }
for named in "simulation \`$(sum browser.wasm)\`" "renderer \`$(sum draw_bg.wasm)\`"; do
  grep -qF "$named" "$record" || stop "the record does not name $named"
done
curl -sf -m 10 -o /dev/null http://127.0.0.1:4197/ || stop "the editor on 4197 does not answer"
cd "$M"
git fetch -q origin main
ours=$(git rev-parse FETCH_HEAD)
git fetch -q "ssh://$H/data/runner/banana-engine.git" main
mirror=$(git rev-parse FETCH_HEAD)
if [ "$ours" != "$mirror" ]; then
  git merge-base --is-ancestor "$mirror" "$ours" || stop "GitHub and the mirror diverged"
  git merge-base --is-ancestor "$ours" "$checked" || git diff --quiet "$mirror" "$ours" -- engine/rook web || stop "GitHub main has engine changes this batch was not checked with"
  git push -q "ssh://$H/data/runner/banana-engine.git" "${ours}:refs/heads/main"
fi
scp -q "$record" "$H:$I/$n-record.md"
{
  printf 'set -- %q %q %q\n' "$b" "$n" "$checked"
  cat
} <<'Z' | ssh "$H" bash -s
set -e
cd /data/runner/agents/solids; [ "$(git rev-parse HEAD)" = "$3" ]; [ -z "$(git status --porcelain --untracked-files=no)" ]
git fetch -q origin; git rebase -q origin/main; git diff --quiet "$3" HEAD -- engine/rook web
cat "/data/runner/integrate/$2-record.md" >> web/GRAPHICS.md
git commit -qm "Record the install of Studio batch $1" -- web/GRAPHICS.md
git push -q origin HEAD:refs/heads/main
. /data/runner/env.sh; (setsid nohup bash /data/runner/evidence/tools/check.sh landed > "/data/runner/integrate/$2-landed.log" 2>&1 < /dev/null &)
Z
git fetch -q "ssh://$H/data/runner/banana-engine.git" main
h=$(git rev-parse FETCH_HEAD)
BANANA_PUBLISH=$h git push -q origin "${h}:refs/heads/main"
[ "$(git ls-remote origin refs/heads/main | cut -c1-40)" = "$h" ] || stop "GitHub does not hold $h"
cd web
mkdir "$B"
files="browser.js browser.wasm browser.wasm.gz draw.js draw_bg.wasm"
for f in $files worker.js; do cp -p "$f" "$B/"; done
for f in $files; do
  cp "$v/$f" "$f.new"
  mv "$f.new" "$f"
done
draft=$(mktemp GRAPHICS.md.XXXXXX)
trap 'rm -f "$draft"' EXIT
git show "${h}:web/GRAPHICS.md" >"$draft"
[ -s "$draft" ] || {
  echo "empty graphics record"; exit 1
}
chmod 644 "$draft"
mv "$draft" GRAPHICS.md
trap - EXIT
for f in browser.js browser.wasm draw_bg.wasm; do cmp <(curl -s --compressed -m 20 "http://127.0.0.1:4197/$f") "$v/$f" || {
  echo "RED the editor serves another $f"; exit 1
}; done
echo "main $h installed"
ROBLOX_PACKAGES=${ROBLOX_PACKAGES:-$HOME/.local/share/rook/content/packages} JOBS=1 perl -e 'alarm 110; exec @ARGV' node check.mjs --tier timed 2>&1 | tail -n 5 | cut -c1-160
ssh -n "$H" "for i in \$(seq 1 60); do grep -qE '^landed|FAILED|does not hold' $I/$n-landed.log && break; sleep 4; done; tail -n 1 $I/$n-landed.log; sha256sum $I/$n-checked; grep -Fxq 'landed $h' $I/$n-landed.log"
ssh -n "$H" "git -C /data/runner/banana-engine.git update-ref -d refs/heads/studio-batch$b-wip"
