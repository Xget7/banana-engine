#!/bin/sh
set -eu
xtask=${1:?usage: check.sh <xtask> [ROBLOX_PACKAGES]}
packages=${2:-${ROBLOX_PACKAGES:-}}
here=$(cd "$(dirname "$0")" && pwd)
command -v bwrap >/dev/null || {
    echo "FAIL bwrap is required; nothing was run"
    exit 2
}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir -p "$work/cases/hosted_access" "$work/home"
cp "$xtask" "$work/xtask"
cases="server_unavailable:6 server_http_refused:3 client_unavailable:5 client_http_refused:3"
for case in $cases; do cp "$here/${case%:*}.luau" "$work/cases/hosted_access/"; done
bwrap --unshare-all --die-with-parent --ro-bind / / --dev /dev --tmpfs /home --tmpfs /tmp \
    --bind "$work" "$work" --clearenv --setenv PATH /usr/bin:/bin --setenv HOME "$work/home" \
    ${packages:+--setenv ROBLOX_PACKAGES "$packages"} \
    "$work/xtask" conformance run --observe --dir "$work" >"$work/run.log" 2>&1 || {
    cat "$work/run.log"
    echo "FAIL the sandboxed run did not finish"
    exit 2
}
status=0
for file in "$here"/*.luau; do
    name=$(basename "$file" .luau)
    case " $cases " in *" $name:"*) continue ;; esac
    [ -s "$here/../../expected/hosted_access/$name.txt" ] || {
        echo "FAIL $name: no expectation and not listed in check.sh"
        status=1
    }
done
for case in $cases; do
    name=${case%:*}
    trace="$work/observed/hosted_access/$name.txt"
    if grep -qx "checked ${case#*:} failed 0" "$trace" && ! grep -Eq '^(WRONG|ERROR|ROOK FAILED)' "$trace"; then
        echo "ok   $name"
    else
        echo "FAIL $name"
        status=1
    fi
    grep -v '^--' "$trace" | sed 's/^/     /' || true
done
exit $status
