#!/bin/bash
set -euo pipefail
n=$1 branch=$2 H=${BANANA_RUNNER:?} W=${CHECKOUT:?} S=${WORK:?} M=${BANANA_ENGINE:?} new=$WORK/$1
[[ "$n" =~ ^[A-Za-z0-9][A-Za-z0-9_-]*$ ]] || { echo "invalid batch name"; exit 2; }
rm -f "$S/$n-page.ok"
export ROBLOX_PACKAGES=$M/out/asset-verification/complete
[ -d "$ROBLOX_PACKAGES/ExtraContent/LuaPackages" ] && [ -d "$ROBLOX_PACKAGES/textures" ] || { echo "missing Roblox packages"; exit 2; }
ssh -n "$H" "for i in \$(seq 1 200); do [ -e /data/runner/integrate/$n-built ] && break; sleep 8; done; [ -e /data/runner/integrate/$n-built ]" || { echo "red no build"; exit 1; }
mkdir -p "$new"; files="browser.js browser.wasm browser.wasm.gz"
for f in draw.js draw_bg.wasm; do [ -e "$new/$f" ] || cp -p "$M/web/$f" "$new/"; done
for f in $files; do scp -q "$H:/data/runner/agents/shadows/web/$f" "$new/$f"; done
[ "$(cd "$new" && shasum -a 256 $files)" = "$(ssh -n "$H" "cd /data/runner/agents/shadows/web && sha256sum $files")" ] || { echo "red copied files differ from the build"; exit 1; }
cd "$W" && git fetch -q "ssh://$H/data/runner/banana-engine.git" "$branch" && git checkout -q --detach FETCH_HEAD && cd web || exit 1
SIM=$new DRAW=$new JOBS=3 perl -e 'alarm 240; exec @ARGV' node check.mjs --tier correct > "$S/$n-page.log" 2>&1 || true
tail -n 1 "$S/$n-page.log"
grep -qE '^([1-9][0-9]*) of \1 PASS' "$S/$n-page.log" || { grep FAIL "$S/$n-page.log" || true; exit 1; }
rate(){ SIM=$1 DRAW=$1 SCALE=1 WORLD=${FPS_WORLD:-$M/web/baseplate.rbxlx} perl -e 'alarm 40; exec @ARGV' node run.mjs "play-paced-look-fill&steps=600" > "$S/fps.log" 2>&1
  node -e 'const t=require("fs").readFileSync(process.argv[1],"utf8"),a=t.indexOf("\n{")+1;try{const f=JSON.parse(t.slice(a,t.indexOf("\n}",a)+2)).perf.frame;if(!Number.isFinite(f.mean)||f.mean<=0||!Number.isFinite(f.p95))throw Error("invalid frame timing");console.log(process.argv[2],(1000/f.mean).toFixed(1),"fps, p95",f.p95.toFixed(0),"ms")}catch(e){console.log(process.argv[2],"no result",e.message);process.exitCode=1}' "$S/fps.log" "$2"; }
for pair in 1 2 3; do if [ $((pair % 2)) = 0 ]; then rate "$M/web" old; rate "$new" new; else rate "$new" new; rate "$M/web" old; fi; done | tee "$S/$n-fps.log"
shasum -a 256 "$new/browser.wasm" | cut -d' ' -f1 > "$S/$n-page.ok"; echo "ok page"
