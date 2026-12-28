#!/bin/bash
set -eo pipefail
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_PREFIX
quick=
if [ "${1:-}" = --quick ]; then
  quick=1
  shift
fi
cd "${1:?checkout}"
root=$(git rev-parse --show-toplevel)
cd "$root"
red() {
  echo "RED $*" >&2
  exit 1
}
if [ -n "$quick" ] && [ -n "${2:-}" ]; then
  base=$(git rev-parse --verify "$2^{commit}")
else
  git fetch -q origin main
  base=$(git rev-parse FETCH_HEAD)
fi
head=$(git rev-parse HEAD)
git merge-base --is-ancestor "$base" HEAD || red "branch does not contain current main $base"
[ "$head" != "$base" ] || red "nothing to hand over"
echo "commits not on main:"
git log --format='  %h %s' "$base..HEAD"
git diff --quiet HEAD || red "uncommitted changes"
files=$(git diff --name-only --no-renames "$base" HEAD)
[ -n "$files" ] || red "no changes"
if grep -qvE '^(AGENTS\.md$|docs/contributing/|docs/README\.md$|scripts/(batch/|hooks/|quality/|fast(\.test)?\.mjs$|checkout(\.test)?\.mjs$)|\.github/workflows/)' <<<"$files"; then
  messages=$(git log --format=%B "$base..HEAD")
  grep -qE 'BE-[0-9]+|#[0-9]+' <<<"$messages" || red "no commit names its ticket"
fi
if grep -qE '(^|/)CHANGELOG\.md$' <<<"$files"; then
  red "CHANGELOG changes only through its tool"
fi
node scripts/hooks/rules.mjs range "$base"
if grep -qE '(^|/)Cargo\.(toml|lock)$' <<<"$files"; then
  for workspace in engine/rook web/host; do
    (cd "$workspace" && cargo metadata --locked --offline --format-version 1 >/dev/null) || red "$workspace/Cargo.lock is out of date"
  done
fi
mapfile -t crates < <(sed -n 's#^engine/rook/\(crates\|apps\)/\([^/]*\)/.*#\2#p' <<<"$files" | sort -u)
packages=()
for crate in "${crates[@]}"; do packages+=(-p "$crate"); done
if (("${#crates[@]}")); then
  (cd engine/rook && cargo fmt "${packages[@]}" -- --check) || red "format"
fi
if [ -z "$quick" ]; then
  if (("${#crates[@]}")); then
    (
      cd engine/rook || exit 1
      /data/runner/studio/build.sh clippy "${packages[@]}" --all-targets --locked --offline -- -D warnings
    ) || red "clippy"
  fi
  if grep -qE '^(engine/rook/(apps/|crates/|Cargo\.)|web/(host/|[^/]+\.rs$|rook-web\.toml$|build\.sh$))' <<<"$files"; then
    /data/runner/studio/wasm.sh "$root" || red "does not compile for the browser"
  fi
fi
[ "$(git rev-parse HEAD)" = "$head" ] && git diff --quiet HEAD || red "checkout changed during handoff"
echo "ready $head"
