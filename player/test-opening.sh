#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./world.sh
node --input-type=module <<'JS'
import {openTab} from '../web/tab.mjs';
import assert from 'node:assert/strict';
const tab=await openTab({query:'play&opening',env:{ADDON:'../player'}});
try{
 await tab.firstFrame();
 const times=await tab.read('performance.getEntriesByType("mark").filter(m=>m.name.startsWith("city-")).map(m=>[m.name,m.startTime])');
 const marks=Object.fromEntries(times);
 console.log(marks);
 assert(marks['city-preview']>0 && marks['city-preview']<marks['city-frame']);
 assert((await tab.picture())[0]>100);
 await tab.keep('opening');
 assert.deepEqual(tab.complaints,[]);
}finally{await tab.close()}
JS
