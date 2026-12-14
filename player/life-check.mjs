import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const s=readFileSync(new URL('../out/clearview/life.log', import.meta.url),'utf8');
const j=JSON.parse(s.slice(s.indexOf('{')));
assert(!j.failure,j.failure);
assert.deepEqual(j.diagnostics||[],[]);
const lines=j.said.filter(s=>s.includes('BARE '));
console.log(lines,j.canvas);
assert.equal(lines.filter(s=>s.endsWith('CITY_DIED')).length,2);
assert.equal(lines.filter(s=>s.endsWith('oof ended running')).length,2);
const spawns=lines.filter(s=>/BARE (CITY_READY|second|third) /.test(s));
assert.equal(spawns.length,5);
for(const line of spawns){
 const [x,y,z]=line.split(/BARE \w+ /)[1].split(',').map(Number);
 assert(Math.abs(x-320)<5&&Math.abs(z-2500)<5&&y>423&&y<430,line);
}
assert(j.canvas[0]>j.canvas[2]&&j.canvas[1]>j.canvas[3]);
