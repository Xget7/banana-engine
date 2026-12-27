#!/bin/bash
quick=; [ "$1" = --quick ] && { quick=1; shift; }
. /data/runner/env.sh
cd "${1:?checkout}" && root=$(git rev-parse --show-toplevel) && cd "$root" || exit 2
git fetch -q origin main || exit 2
base=$(git merge-base origin/main HEAD); bad=0
red(){ echo "RED $1"; [ -z "$2" ] || head -n 5 <<<"$2" | cut -c1-160 | sed 's/^/    /'; bad=1; }
echo "commits not on main:"; git log --format='  %h %s' "$base..HEAD"
[ -n "$(git log -1 --format=%h "$base..HEAD")" ] || red "nothing to hand over"
[ -z "$(git status --porcelain --untracked-files=no)" ] || red "uncommitted changes" "$(git status --short --untracked-files=no)"
words=$(git log --format=%B "$base..HEAD" | grep -iE '^(co-authored-by|signed-off-by|claude-session):|generated with|not (yet )?(built|compiled|tested)')
[ -z "$words" ] || red "trailer or stale status in a commit message" "$words"
git log --format=%B "$base..HEAD" | grep -qE 'BE-[0-9]+' || red "no commit names its ticket"
logs=$(git diff --name-only "$base" HEAD -- '*CHANGELOG.md'); [ -z "$logs" ] || red "CHANGELOG changes only through its tool" "$logs"
added=$(git diff -U0 "$base" HEAD | grep '^+' | grep -v '^+++')
marks=$(grep -P '\x{00B7}|\x{2014}' <<<"$added"); [ -z "$marks" ] || red "middle dot or em dash" "$marks"
notes=$(git diff -U0 "$base" HEAD -- 'engine/rook/*.rs' | grep -E '^\+[[:space:]]*//' ); [ -z "$notes" ] || red "new code comments" "$notes"
if [ -z "$quick" ] && [ $bad = 0 ]; then
  crates=$(git diff --name-only "$base" HEAD | sed -n 's#^engine/rook/\(crates\|apps\)/\([^/]*\)/.*#\2#p' | sort -u | xargs)
  if [ -n "$crates" ]; then
    said=$(/data/runner/studio/lint.sh "$root" "handoff-$(basename "$root")" "$crates"); echo "$said"
    grep -qE '^(fmt|clippy) [1-9]' <<<"$said" && red "format or clippy"
    said=$(/data/runner/studio/wasm.sh "$root" 2>&1) && echo "browser 0" || red "does not compile for the browser" "$(grep -A6 '^error' <<<"$said")"
  fi
fi
[ $bad = 0 ] && echo "ready $(git rev-parse HEAD)"; exit $bad
