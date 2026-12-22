import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import Rook from '../../web/browser.js';
import addon from '../addon.mjs';
import { readPlan } from '../planner.js';
import { world } from '../server/world.mjs';

assert.deepEqual(readPlan('server Output CITY_PLAN {"ready":true}'), { ready: true });
for (const line of [
  'server Output CITY_PLAN {',
  'server Output CITY_PLAN null',
  'server Output CITY_PLAN {"pins":3}',
  'server Output CITY_PLAN {"id":2,"kind":"bench","step":0,"status":"building"}',
  'client Output CITY_PLAN {"ready":true}',
])
  assert.equal(readPlan(line), undefined);

const read = (file) => readFileSync(new URL('../' + file, import.meta.url));
globalThis.self = { location: { href: import.meta.url } };
const mod = await WebAssembly.compile(gunzipSync(read('../web/browser.wasm.gz')));
const boot = () =>
  Rook({
    printErr: (line) => {
      if (!/avatar|XMLHttpRequest|trimming the cache/.test(line)) console.warn(line);
    },
    instantiateWasm(imports, done) {
      const instance = new WebAssembly.Instance(mod, imports);
      done(instance, mod);
      return instance.exports;
    },
  });
let runtime = await boot();
function give(buf) {
  const ptr = runtime._reserve(buf.length) >>> 0;
  runtime.HEAPU8.set(buf, ptr);
}
const clearview = process.argv.includes('--clearview');
runtime._core_scripts(0);
give(
  clearview
    ? readFileSync(world)
    : Buffer.from(
        '<roblox version="4"><Item class="Workspace" referent="world"><Properties><string name="Name">Workspace</string></Properties></Item></roblox>',
      ),
);
runtime._load();
function script(code, server = 1) {
  give(Buffer.from(code));
  const err = runtime.UTF8ToString(runtime._script(server) >>> 0);
  assert.equal(err, '');
}
function step(n) {
  for (let i = 0; i < n; i++) runtime._step();
  const lines = runtime
    .UTF8ToString(runtime._logs() >>> 0)
    .trim()
    .split('\n')
    .filter(Boolean);
  return { lines, errors: lines.filter((l) => l.includes(' Error ')) };
}
function run(n = 1) {
  const { lines, errors } = step(n);
  assert.deepEqual(errors, []);
  return lines.map(readPlan).filter(Boolean);
}
function fire(op, value = '') {
  script(`game.ServerStorage.CityPlanner:Fire("${op}","${value}")`);
  return run();
}
function check(expression) {
  script(`assert(${expression}, "scene assertion failed")`);
  run();
}
if (clearview) {
  const baseline = step(120).errors;
  runtime = await boot();
  runtime._core_scripts(0);
  give(readFileSync(world));
  runtime._load();
  const app = await addon({ manual: true, world });
  for (const file of app.server) script(read(file));
  for (const file of app.client) script(read(file), 0);
  const { lines, errors } = step(120);
  assert.deepEqual(lines.map(readPlan).filter(Boolean), [{ ready: true }]);
  console.log('Startup errors without and with editor', baseline.length, errors.length);
  assert.deepEqual(errors.sort(), baseline.sort());
  const alone =
    'assert(#game.Players:GetPlayers()==1 and not workspace:FindFirstChild("BuildPoint1"))';
  script(alone);
  script(alone, 0);
  run();
  await app.close();
  console.log('PASS server and client startup in the original map');
  process.exit(0);
}
script(`local f=Instance.new("Part")
f.Name="Ground" f.Anchored=true f.Size=Vector3.new(200,1,200) f.Position=Vector3.new(0,-0.5,0) f.Parent=workspace
local pad=Instance.new("Part") pad.Name="ClearviewSpawn" pad.Anchored=true pad.Position=Vector3.new(0,0.1,0) pad.Parent=workspace`);
run(12);
script('game.Players:GetPlayers()[1].Character.HumanoidRootPart.CFrame=CFrame.new(0,4,0)');
script(read('items.luau'));
script(read('planner.luau'));
assert.deepEqual(run(90), [{ ready: true }]);
check('#game.Players:GetPlayers()==1');
script('game.ServerStorage.CityItems:Fire("pickup",1)');
run(3);
check(
  'game.Players:GetPlayers()[1].Character:FindFirstChild("Beacon") and not workspace:FindFirstChild("BeaconPickup")',
);

script('workspace:SetAttribute("Before", #workspace:GetChildren())');
for (const op of ['propose', 'build', 'buildAtPins', 'quest', 'edit'])
  assert.deepEqual(fire(op, 'bench'), []);
assert.deepEqual(run(120), []);
check('#workspace:GetChildren()==workspace:GetAttribute("Before")');

assert.ok(fire('pin', 'nowhere')[0].error);
assert.ok(fire('pin', '-20 0.3 -20')[0].error);
assert.deepEqual(fire('pin', '-20 0 -20'), [{ pins: 1 }]);
assert.ok(fire('pin', '-19 0 -20')[0].error);
assert.deepEqual(fire('pin', '20 0 -20'), [{ pins: 2 }]);
assert.ok(fire('pin', '0 0 40')[0].error);
check(
  'workspace.BuildPoint1.Pin.Position.X==-20 and workspace.BuildPoint2.Pin.Position.X==20 and not workspace.BuildPoint1.Target.CanQuery',
);
assert.deepEqual(fire('clearPins'), [{ pins: 0 }]);
check('#workspace:GetChildren()==workspace:GetAttribute("Before")');
assert.deepEqual(fire('pin', '-20 0 -20'), [{ pins: 1 }]);
console.log('PASS single player, no fixed builds, surface checks, spacing and points');
