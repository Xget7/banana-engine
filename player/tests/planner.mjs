// Run with node tests/planner.mjs. Uses the player's own Luau runtime, no browser or relay.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import Rook from '../../web/browser.js';
import addon from '../addon.mjs';
import { plan, readPlan } from '../planner.js';
import { world } from '../server/world.mjs';

assert.deepEqual(plan('Build a bench and a tree…'), ['bench', 'tree']);
assert.deepEqual(plan('Lighted path + Street lights'), ['path', 'lights']);
assert.deepEqual(plan('build an office and a bench'), []);
assert.deepEqual(plan('a bench and lights and a path'), []);
assert.deepEqual(plan(''), []);
assert.equal(readPlan('server Output CITY_PLAN {'), undefined);
assert.equal(readPlan('client Output CITY_PLAN {"ready":true,"paused":false}'), undefined);
assert.equal(
  readPlan('server Output CITY_PLAN {"id":2,"kind":"<b>","step":0,"status":"building"}'),
  undefined,
);

assert.equal(
  readPlan(
    'server Output CITY_PLAN {"id":2,"kind":"bench","step":0,"status":"building","quest":"invalid"}',
  ),
  undefined,
);

const read = (file) => readFileSync(new URL('../' + file, import.meta.url));
globalThis.self = { location: { href: import.meta.url } };
const mod = await WebAssembly.compile(gunzipSync(read('../web/browser.wasm.gz')));
const runtime = await Rook({
  printErr: (line) => {
    if (!/avatar|XMLHttpRequest|trimming the cache/.test(line)) console.warn(line);
  },
  instantiateWasm(imports, done) {
    const instance = new WebAssembly.Instance(mod, imports);
    done(instance, mod);
    return instance.exports;
  },
});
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
  // Compare with the same unmodified place. Report its own errors separately.
  const baseline = step(120).errors;
  give(readFileSync(world));
  runtime._load();
  const app = await addon({ manual: true, world });
  for (const file of app.server) script(read(file));
  for (const file of app.client) script(read(file), 0);
  const { lines, errors } = step(120);
  assert.deepEqual(lines.map(readPlan).filter(Boolean), [{ ready: true, paused: false }]);
  console.log('Startup errors without and with editor', baseline.length, errors.length);
  assert.deepEqual(errors.sort(), baseline.sort());
  const empty =
    'assert(#game.Players:GetPlayers()==1 and not workspace:FindFirstChild("Blueprint1") and not workspace:FindFirstChild("LocalBuild1"))';
  script(empty);
  script(empty, 0);
  run();
  assert.equal(fire('build', 'bench')[0].kind, 'bench');
  assert.equal(fire('remove', '1')[0].status, 'removed');
  await app.close();
  console.log('PASS Clearview server and client startup, manual build and cancellation');
  process.exit(0);
}
script(`local f=Instance.new("Part")
f.Name="Ground" f.Anchored=true f.Size=Vector3.new(200,1,200) f.Position=Vector3.new(0,-0.5,0) f.Parent=workspace
local pad=Instance.new("Part") pad.Name="ClearviewSpawn" pad.Anchored=true pad.Position=Vector3.new(0,0.1,0) pad.Parent=workspace`);
run(12);
script('game.Players:GetPlayers()[1].Character.HumanoidRootPart.CFrame=CFrame.new(0,4,0)');
script(read('items.luau'));
script(read('planner.luau'));
assert.deepEqual(run(90), [{ ready: true, paused: false }]);
check('#game.Players:GetPlayers()==1 and not workspace:FindFirstChild("Blueprint1")');
script('game.ServerStorage.CityItems:Fire("pickup",1)');
run(3);
check(
  'game.Players:GetPlayers()[1].Character:FindFirstChild("Beacon") and not workspace:FindFirstChild("BeaconPickup")',
);

assert.ok(fire('build', 'bench,cottage')[0].error);
assert.ok(fire('build', 'bench,tree,lights')[0].error);
assert.deepEqual(
  fire('build', 'lights,tree').map((j) => j.id),
  [1, 2],
);
assert.ok(fire('build', 'tree')[0].error);
assert.equal(fire('pause', '1')[0].paused, true);
assert.deepEqual(
  run(150).map((j) => j.id),
  [2],
);
assert.equal(fire('pauseAll')[0].paused, true);
assert.deepEqual(run(140), []);
check('#workspace.LocalBuild1:GetChildren()==0 and #workspace.LocalBuild2:GetChildren()==1');
assert.equal(fire('resumeAll')[0].paused, false);
assert.equal(fire('resume', '1')[0].paused, false);
const built = run(430);
assert.deepEqual(
  built.filter((j) => j.status === 'review').map((j) => j.id),
  [2, 1],
);
check(
  'workspace.LocalBuild1.Lamp.PointLight.Brightness>0 and workspace.LocalBuild2.Crown.Anchored',
);
assert.ok(fire('edit', '1 cottage')[0].error);
assert.equal(fire('test', '1')[0].checked, true);
assert.equal(fire('test', '2')[0].checked, true);
assert.equal(fire('accept', '2')[0].status, 'kept');
assert.deepEqual(
  fire('edit', '1 bench').map((j) => j.status),
  ['removed', 'building'],
);
check('not workspace:FindFirstChild("LocalBuild1") and workspace:FindFirstChild("LocalBuild3")');
assert.equal(fire('build', 'path')[0].kind, 'path');
assert.equal(run(600).filter((j) => j.status === 'review').length, 2);
check('workspace.LocalBuild3.Back and #workspace.LocalBuild4:GetChildren()==12');
assert.equal(fire('remove', '3')[0].status, 'removed');
assert.equal(fire('remove', '2')[0].status, 'removed');
check(
  'not workspace:FindFirstChild("LocalBuild2") and not workspace:FindFirstChild("LocalBuild3") and workspace.LocalBuild4.Tile',
);
assert.ok(fire('accept', '3')[0].error);
assert.equal(fire('accept', '4')[0].status, 'kept');
assert.equal(fire('build', 'lights')[0].status, 'building');
assert.equal(fire('remove', '5')[0].status, 'removed');
check('not workspace:FindFirstChild("LocalBuild5") and workspace.LocalBuild4.Tile');
assert.equal(fire('pin', '-20 0 -20')[0].pins, 1);
assert.ok(fire('pin', '-19 0 -20')[0].error);
assert.equal(fire('pin', '20 0 -20')[0].pins, 2);
assert.ok(fire('buildAtPins', 'lights,invalid')[0].error);
check(
  'workspace.BuildPoint1 and workspace.BuildPoint2 and not workspace:FindFirstChild("LocalBuild6")',
);
assert.deepEqual(
  fire('buildAtPins', 'lights,tree').map((j) => j.kind || j.pins),
  ['lights', 'tree', 0],
);
check(
  'not workspace:FindFirstChild("BuildPoint1") and workspace.Blueprint6.Step1.Foot.SelectionBox and not workspace.Blueprint6.Step4.Lamp:FindFirstChild("PointLight")',
);
check('workspace.Blueprint6.Step4.Lamp.Transparency>0.8');
run(36);
check('math.abs(workspace.Blueprint6.Step4.Lamp.Transparency-0.74)<0.01');
for (let i = 0; i < 400 && !run().some((j) => j.id === 6 && j.step === 1); i++) {}
check('workspace.LocalBuild6.Foot.Transparency>0 and workspace.LocalBuild6.Foot.Position.Y>0.14');
run(20);
check(
  'workspace.LocalBuild6.Foot.Transparency==0 and math.abs(workspace.LocalBuild6.Foot.Position.Y-0.14)<0.001',
);
check(
  'not workspace.Blueprint6:FindFirstChild("Step1") and workspace.Blueprint6.Step2 and workspace.LocalBuild6.Foot.Position.X==-20 and workspace.LocalBuild7.Planter.Position.X==20',
);
fire('remove', '6');
check('not workspace:FindFirstChild("Blueprint6")');
run(650);
check('not workspace:FindFirstChild("Blueprint7") and workspace.LocalBuild7.Crown');
const quest = fire('quest', 'bench CV-23')[0];
assert.equal(quest.quest, 'CV-23');
assert.ok(fire('quest', 'tree CV-23')[0].error);
assert(run(600).some((j) => j.id === quest.id && j.status === 'review'));
assert.equal(fire('test', String(quest.id))[0].checked, true);
const replacement = fire('edit', quest.id + ' path').at(-1);
assert.equal(replacement.quest, quest.quest);
assert.equal(replacement.kind, 'path');
run(10);
fire('remove', String(replacement.id));
assert.equal(fire('quest', 'bench CV-23')[0].quest, quest.quest);
check('#game.Players:GetPlayers()==1');
console.log(
  'PASS single player, empty start, pickup, builds, pins, pause, review, edit, accept, reject and cancel',
);
