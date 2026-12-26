#!/bin/sh
set -eu
xtask=${1:?usage: check.sh <xtask> [ROBLOX_PACKAGES]}
packages=${2:-${ROBLOX_PACKAGES:-}}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir -p "$work/cases/hosted_access" "$work/home"
cp "$xtask" "$work/xtask"
cases="server_unavailable server_http_refused client_unavailable client_http_refused"
for name in $cases; do cp "$here/$name.luau" "$work/cases/hosted_access/"; done
bwrap --unshare-all --die-with-parent --ro-bind / / --dev /dev --tmpfs /home --tmpfs /tmp \
    --bind "$work" "$work" --clearenv --setenv PATH /usr/bin:/bin --setenv HOME "$work/home" \
    ${packages:+--setenv ROBLOX_PACKAGES "$packages"} \
    "$work/xtask" conformance run --observe --dir "$work" >"$work/run.log" 2>&1 || {
    cat "$work/run.log"
    exit 2
}
status=0
for name in $cases; do
    trace="$work/observed/hosted_access/$name.txt"
    if grep -Eq '^checked [1-9][0-9]* failed 0$' "$trace" && ! grep -Eq '^(WRONG|ERROR|ROOK FAILED)' "$trace"; then
        echo "ok   $name: $(grep '^checked' "$trace")"
    else
        echo "FAIL $name"
        grep -v '^--' "$trace" || true
        status=1
    fi
done
exit $status
