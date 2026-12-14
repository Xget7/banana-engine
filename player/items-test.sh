set -eu
cd "$(dirname "$0")"
mkdir -p ../out/clearview
d=$(mktemp -d "$PWD/../.player-test.XXXXXX")
trap 'rm -rf "$d"' EXIT
cp -L *.mjs *.css package.json *.js *.html *.luau *.gz *.wasm "$d/"
. ./world.sh
export RELAY_CACHE="$PWD/../out/relay-cache" TIMEOUT=180000
cd "$d"
echo "$PWD"
python3 - <<'PY'
p='relay.mjs'
s=open(p).read().replace(' const asset=url.href.match(anonymous);',"""
 if(url.pathname==='/v2/assetId/123456789012345')return send({status:200,headers:[],body:JSON.stringify({locations:[{location:'https://asset.rbxcdn.com/local-fixture',assetFormat:'source'}]})});
 if(url.href==='https://asset.rbxcdn.com/local-fixture')return send({status:200,headers:[],body:'<roblox version="4"><Item class="Tool" referent="RBX1"><Properties><string name="Name">Pearl</string></Properties><Item class="Part" referent="RBX2"><Properties><string name="Name">Handle</string></Properties><Item class="Script" referent="RBX3"><Properties><ProtectedString name="Source">print("CITY_ITEM unexpected")</ProtectedString></Properties></Item></Item></Item></roblox>'});
 const asset=url.href.match(anonymous);""")
open(p,'w').write(s)
p='play.js'
s=open(p).read().replace("look:{says:'BARE',keys:[]","""look:{says:'CITY_ITEM',keys:[[30,'Digit1',true],[34,'Digit1',false],[100,'KeyE',true],[105,'KeyE',false],[160,'Digit2',true],[165,'Digit2',false],[325,'Digit3',true],[330,'Digit3',false],[615,'Digit3',true],[620,'Digit3',false]],acts:[[60,{button:1,down:true}],[66,{button:1,down:false}],[130,{button:1,down:true}],[136,{button:1,down:false}],[180,{item:{op:'load',value:123456789012345}}],[350,{button:1,down:true}],[356,{button:1,down:false}],[645,{button:1,down:true}],[650,{button:1,down:false}]]""")
open(p,'w').write(s)
with open('items.luau','a') as f:
 f.write('\ntask.delay(6.3,function() player.Character.Humanoid.Health = 0 end)\n')
PY
SHOT=../out/clearview/items.png node run.mjs 'play-paced-look-fill-shot&steps=690' >../out/clearview/items.log 2>../out/clearview/items.err
node --input-type=module <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const raw=readFileSync('../out/clearview/items.log','utf8');
const j=JSON.parse(raw.slice(raw.indexOf('{')));
assert.deepEqual(j.diagnostics||[],[]);
const events=j.said.filter(s=>s.includes('CITY_ITEM ')).map(s=>s.split('CITY_ITEM ')[1]);
console.log(events);
assert(!events.includes('unexpected'));
// No builder should be able to collect the beacon before the human uses E.
assert(events.indexOf('slot 2 Beacon')>events.indexOf('note Lantern on'), 'Beacon claimed early');
for(const key of ['slot 1 Lantern','held 1','note Lantern on','slot 2 Beacon','note Beacon on','clear 2','slot 3 Pearl','hide','show'])assert(events.includes(key),key);
assert.equal(events.filter(v=>v==='note Pearl on').length,2);
JS
