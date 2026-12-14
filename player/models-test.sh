#!/bin/bash
set -eu
cd "$(dirname "$0")"
export MODEL_INSPECT="$PWD/model-inspect/target/debug/model-inspect"
export WORLD="${WORLD:-$PWD/../web/baseplate.rbxlx}"
. ./world.sh
export RELAY_CACHE="$PWD/../out/relay-cache" TIMEOUT=180000
d=$(mktemp -d "$PWD/../.player-test.XXXXXX")
trap 'rm -rf "$d"' EXIT
cp -L *.mjs *.css package.json *.js *.luau *.html *.gz *.wasm model-test.rbxmx "$d/"
cp "$HOME/Library/Application Support/Rook/content/packages/models/Thumbnails/Mannequins/R6.rbxm" "$d/"
cd "$d"
python3 - <<'PY'
p='play.js'
s=open(p).read().replace("look:{says:'BARE'","look:{says:'MODEL'").replace('if(n===1){ready=true;',"""if(n===1){ready=true;
 (async()=>{
 const panel=document.querySelector('#models');
 panel.open=true;
 const wait=async fn=>{for(let i=0;i<600;i++){if(fn())return;await new Promise(r=>setTimeout(r,25))}throw Error(panel.innerText)};
 for(const [file,active] of [['model-test.rbxmx',false],['model-test.rbxmx',true],['R6.rbxm',false]]){
  if(active){
   panel.querySelector('form input').value='https://create.roblox.com/store/asset/45678901/Test';
   panel.querySelector('form').requestSubmit();
  }else{
   const bytes=await (await fetch(file)).arrayBuffer();
   const transfer=new DataTransfer();
   transfer.items.add(new File([bytes],file));
   const input=panel.querySelector('[type=file]');
   input.files=transfer.files;input.dispatchEvent(new Event('change'));
  }
  await wait(()=>!panel.querySelector('fieldset').hidden);
  if(active){window.confirm=()=>true;panel.querySelector('[name=active]').checked=true}
  panel.querySelector('fieldset button').click();
  const row=panel.querySelector('.imports span');
  await wait(()=>row.textContent.includes(' instances'));
  said.push('MODEL_UI '+row.textContent);
 }
 panel.querySelector('.imports:last-child > div:last-child button').click();
 })().catch(record);
 """)
open(p,'w').write(s)
p='run.mjs'
s=open(p).read().replace("'index.html','items.luau'","'index.html','model-test.rbxmx','R6.rbxm','items.luau'")
s=s.replace(" if(path==='relay'&&req.method==='POST')", """ if(path==='relay'&&req.headers['x-relay-url']==='https://assetdelivery.roblox.com/v2/assetId/45678901'){res.end(JSON.stringify({locations:[{location:'https://test.rbxcdn.com/fixture'}]}));return}
 if(path==='relay'&&req.headers['x-relay-url']==='https://test.rbxcdn.com/fixture'){res.end(readFileSync('model-test.rbxmx'));return}
 if(path==='relay'&&req.method==='POST')""")
open(p,'w').write(s)
PY
node run.mjs 'play-paced-look&steps=480' >../out/clearview/models.log 2>../out/clearview/models.err
node --input-type=module <<'JS'
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const raw=readFileSync('../out/clearview/models.log','utf8');
const j=JSON.parse(raw.slice(raw.indexOf('{')));
const lines=j.said.filter(l=>l.includes('MODEL')||l.includes('CITY_ITEM'));
console.log(lines);
assert.deepEqual(j.diagnostics||[],[]);
assert.equal(lines.filter(l=>l.includes('MODEL_TEST ran')).length,1);
assert(lines.some(l=>l.includes('MODEL_TEST ran true 42')));
assert(lines.some(l=>l.includes('CITY_ITEM slot 9 Marker')));
assert(lines.some(l=>l.includes('CITY_ITEM remove 9')));
assert.equal(lines.filter(l=>l.includes('MODEL_UI')).length,3);
assert(lines.some(l=>l.includes('ready 37 instances')));
assert(lines.some(l=>l.includes(' removed')));
JS
