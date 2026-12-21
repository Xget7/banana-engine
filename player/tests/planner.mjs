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
function fire(op, value = '', turn) {
  script(
    `game.ServerStorage.CityPlanner:Fire("${op}","${value}"${turn === undefined ? '' : ',' + turn})`,
  );
  return run();
}
function cardState(op, value, slot) {
  if (op) assert.deepEqual(fire(op, value, slot), []);
  run(3);
  const prefix = 'client Output WORKER_CARD ';
  script(
    `local card=game.ReplicatedStorage.CityWorkerCard
      assert(card.Value==(card:GetAttribute("Observed") or ""), "missing card change")
      print("WORKER_CARD "..game:GetService("HttpService"):JSONEncode(card.Value))`,
    0,
  );
  const { lines, errors } = step(1);
  assert.deepEqual(errors, []);
  const raw = JSON.parse(lines.find((line) => line.startsWith(prefix)).slice(prefix.length));
  return raw && JSON.parse(raw);
}
function rejected(op, value, turn) {
  const [result, ...rest] = fire(op, value, turn);
  assert.equal(rest.length, 0);
  assert.ok(result.error);
  assert.equal(result.turn, turn);
}
function propose(op, kinds, turn) {
  const [plan, ...rest] = fire(op, kinds, turn);
  assert.equal(rest.length, 0);
  assert.equal(plan.proposal, turn, plan.error);
  assert.equal(plan.anchors.length, kinds.split(',').length);
  for (const [index, anchor] of plan.anchors.entries()) {
    script(`local m=workspace.Builder${turn}_${index + 1}
      local top=m.Crest.Position+Vector3.new(0,m.Crest.Size.Y/2,0)
      assert((top-Vector3.new(${anchor.join(',')})).Magnitude < 0.001)
      assert(m.Helmet and m.Hammer and m.Visor and m.Eye.Material==Enum.Material.Neon)
      for _,part in m:GetChildren() do
        assert(part.Anchored and not part.CanCollide and not part.CanTouch and not part.CanQuery)
      end`);
  }
  run();
  return plan.anchors;
}
function check(expression, server = 1) {
  script(`assert(${expression}, "scene assertion failed")`, server);
  run();
}
if (clearview) {
  // Compare with the same unmodified place. Report its own errors separately.
  const baseline = step(120).errors;
  runtime = await boot();
  runtime._core_scripts(0);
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
  propose('propose', 'bench,tree', 1);
  check(
    'not workspace:FindFirstChild("Blueprint1") and not workspace:FindFirstChild("LocalBuild1")',
  );
  fire('dismissPlan', '', 1);
  propose('propose', 'bench', 2);
  assert.equal(fire('build', 'bench', 2)[0].kind, 'bench');
  assert.equal(fire('remove', '1')[0].status, 'removed');
  check('not workspace:FindFirstChild("Builder2_1")');
  await app.close();
  console.log('PASS server and client startup, staged proposals, manual build and cancellation');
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
for (const turn of [undefined, 0, -1, 1.5]) assert.ok(fire('propose', 'bench', turn)[0].error);
rejected('build', 'tree', 1);
rejected('propose', 'bench,cottage', 1);
check('not workspace:FindFirstChild("Builder1_1")');
propose('propose', 'bench', 2);
const anchors = propose('propose', 'lights,tree', 3);
script(
  `local card=game.ReplicatedStorage.CityWorkerCard
  card:GetPropertyChangedSignal("Value"):Connect(function()
    card:SetAttribute("Observed", card.Value)
  end)`,
  0,
);
assert.equal(cardState(), '');
assert.equal(cardState('showPlan', '2', 1), '');
assert.equal(cardState('showPlan', '3', 3), '');
const { serial: planSerial, ...shown } = cardState('showPlan', '3', 2);
assert.ok(planSerial > 0);
assert.deepEqual(shown, {
  model: 'Builder3_2',
  credits: 0,
  kind: 'tree',
  turn: 3,
  slot: 2,
  count: 2,
  point: 0,
  id: 0,
});
assert.equal(cardState('showPlan', '2', 1).serial, planSerial);
assert.equal(cardState('hideCard'), '');
assert.equal(cardState('showPlan', '3', 1).model, 'Builder3_1');
check('not workspace:FindFirstChild("Builder2_1")');
assert.ok(anchors[0][0] < -8 && anchors[1][0] > 8);
assert.deepEqual(fire('dismissPlan', '', 2), []);
rejected('propose', 'path', 2);
rejected('build', 'bench', 2);
rejected('build', 'tree,lights', 3);
rejected('buildAtPins', 'lights,tree', 3);
rejected('build', 'lights,tree');
assert.deepEqual(run(450), []);
check(
  'workspace.Builder3_1.Helmet and workspace.Builder3_2.Visor and not workspace:FindFirstChild("Blueprint1")',
  0,
);
check(
  'workspace.Builder3_1 and workspace.Builder3_2 and not workspace:FindFirstChild("Blueprint1") and not workspace:FindFirstChild("LocalBuild1")',
);
script(`workspace.Builder3_1:SetAttribute("Seen", true)
  game.Players:GetPlayers()[1].Character.HumanoidRootPart.CFrame=CFrame.new(20,4,0)`);
const pair = fire('build', 'lights,tree', 3);
assert.equal(cardState(), '');
assert.equal(cardState('showResult', '1'), '');
assert.deepEqual(
  pair.map((j) => [j.id, j.turn, j.slot]),
  [
    [1, 3, 1],
    [2, 3, 2],
  ],
);
for (const [i, j] of pair.entries()) {
  assert.deepEqual(j.anchor, anchors[i]);
  assert.equal(j.duration, undefined);
  assert.ok(Math.abs(Math.abs(anchors[i][0] - j.site[0]) - 4.7) < 0.01);
  assert.ok(Math.abs(anchors[i][2] - j.site[2]) < 0.01);
}
check(
  'workspace.Builder3_1:GetAttribute("Seen") and workspace.Builder3_2 and workspace.Blueprint1 and workspace.Blueprint2',
);
rejected('build', 'lights,tree', 3);
script('game.Players:GetPlayers()[1].Character.HumanoidRootPart.CFrame=CFrame.new(0,4,0)');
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
const reviews = built.filter((j) => j.status === 'review');
assert.deepEqual(
  reviews.map((j) => j.id),
  [2, 1],
);
for (const job of reviews) {
  assert.deepEqual(job.anchor, anchors[job.slot - 1]);
  assert.equal(job.checked, true);
  assert.ok(job.duration > 9 && job.duration < 13, String(job.duration));
}
assert.ok(reviews[1].duration - reviews[0].duration > 2);
check(
  'workspace.LocalBuild1.Lamp.PointLight.Brightness>0 and workspace.LocalBuild2.Crown.Anchored',
);
check('workspace.Builder3_1:GetAttribute("Seen") and workspace.Builder3_2.Helmet');
assert.equal(cardState(), '');
const { serial: reviewSerial, ...review } = cardState('showResult', '1');
assert.deepEqual(review, {
  model: 'Builder3_1',
  credits: 0,
  kind: 'lights',
  turn: 3,
  slot: 1,
  count: 1,
  point: 0,
  id: 1,
  duration: reviews[1].duration,
  checked: true,
});
rejected('propose', 'lights,tree', 3);
assert.ok(fire('edit', '1 cottage')[0].error);
const tested = fire('test', '1')[0];
assert.equal(tested.checked, true);
assert.equal(tested.duration, reviews[1].duration);
assert.deepEqual(tested.anchor, anchors[0]);
const { serial: repeatSerial, ...repeat } = cardState('showResult', '1');
assert.ok(repeatSerial > reviewSerial);
assert.deepEqual(repeat, review);
script('workspace.LocalBuild1.Foot:Destroy()');
const broken = fire('test', '1')[0];
assert.equal(broken.checked, false);
assert.equal(broken.duration, tested.duration);
assert.equal(cardState('showResult', '1').checked, false);
assert.equal(fire('test', '2')[0].checked, true);
const kept = fire('accept', '2')[0];
assert.equal(kept.status, 'kept');
assert.equal(kept.anchor, undefined);
check('workspace.Builder3_1 and not workspace:FindFirstChild("Builder3_2")');
assert.equal(cardState('showResult', '2').id, 1);
const edit = fire('edit', '1 bench');
assert.equal(cardState(), '');
assert.deepEqual(
  edit.map((j) => j.status),
  ['removed', 'building'],
);
assert.deepEqual(edit[1].anchor, anchors[0]);
assert.deepEqual(edit[1].site, pair[0].site);
assert.equal(edit[1].duration, undefined);
assert.equal(edit[1].checked, undefined);
check(
  'not workspace:FindFirstChild("LocalBuild1") and workspace:FindFirstChild("LocalBuild3") and workspace.Builder3_1:GetAttribute("Seen")',
);
assert.equal(fire('build', 'path')[0].kind, 'path');
const rebuilt = run(600).filter((j) => j.status === 'review');
assert.equal(rebuilt.length, 2);
const edited = rebuilt.find((j) => j.id === 3);
assert.deepEqual(edited.anchor, anchors[0]);
assert.equal(edited.checked, true);
assert.ok(edited.duration > 6.8 && edited.duration < 7);
const direct = rebuilt.find((j) => j.id === 4);
assert.equal(direct.checked, undefined);
assert.equal(direct.duration, undefined);
assert.equal(direct.anchor, undefined);
assert.equal(cardState('showResult', '4'), '');
assert.equal(cardState('showResult', '3').kind, 'bench');
check(
  'workspace.LocalBuild3.Back and #workspace.LocalBuild4:GetChildren()==12 and workspace.Builder3_1:GetAttribute("Seen")',
);
assert.equal(fire('remove', '3')[0].status, 'removed');
assert.equal(cardState(), '');
check('not workspace:FindFirstChild("Builder3_1")');
assert.equal(fire('remove', '2')[0].status, 'removed');
check(
  'not workspace:FindFirstChild("LocalBuild2") and not workspace:FindFirstChild("LocalBuild3") and workspace.LocalBuild4.Tile',
);
assert.ok(fire('accept', '3')[0].error);
assert.equal(fire('accept', '4')[0].status, 'kept');
assert.equal(fire('build', 'lights')[0].status, 'building');
assert.equal(fire('remove', '5')[0].status, 'removed');
check('not workspace:FindFirstChild("LocalBuild5") and workspace.LocalBuild4.Tile');
assert.ok(fire('pin', '-20 0.3 -20')[0].error);
assert.equal(fire('pin', '-20 0 -20')[0].pins, 1);
propose('proposeAtPins', 'bench', 4);
assert.equal(cardState('showPlan', '4', 2), '');
assert.equal(cardState('showPlan', '4', 1).point, 1);
assert.deepEqual(fire('dismissPlan', '', 4), []);
assert.equal(cardState(), '');
check('workspace.BuildPoint1 and not workspace:FindFirstChild("Builder4_1")');
rejected('buildAtPins', 'bench', 4);
propose('proposeAtPins', 'tree', 5);
assert.ok(fire('pin', '-19 0 -20')[0].error);
assert.equal(fire('pin', '20 0 -20')[0].pins, 2);
check('not workspace:FindFirstChild("Builder5_1")');
rejected('buildAtPins', 'tree', 5);
assert.ok(fire('buildAtPins', 'lights,invalid')[0].error);
check(
  'workspace.BuildPoint1 and workspace.BuildPoint2 and not workspace:FindFirstChild("LocalBuild6")',
);
const pinAnchors = propose('proposeAtPins', 'lights,tree', 6);
assert.ok(pinAnchors[0][0] < -24 && pinAnchors[1][0] > 24);
script(`local obstacle=Instance.new("Part")
  obstacle.Name="Obstacle" obstacle.Anchored=true obstacle.Size=Vector3.new(2,2,2)
  obstacle.Position=Vector3.new(21,1,-20) obstacle.Parent=workspace`);
run(2);
rejected('buildAtPins', 'lights,tree', 6);
check(
  'workspace.BuildPoint1 and workspace.BuildPoint2 and not workspace:FindFirstChild("Builder6_1") and not workspace:FindFirstChild("Builder6_2") and not workspace:FindFirstChild("Blueprint6")',
);
rejected('proposeAtPins', 'lights,tree', 7);
script('workspace.Obstacle:Destroy()');
run(2);
const finalAnchors = propose('proposeAtPins', 'lights,tree', 8);
assert.equal(cardState('showPlan', '8', 2).point, 2);
rejected('build', 'lights,tree', 8);
const pinned = fire('buildAtPins', 'lights,tree', 8);
assert.deepEqual(
  pinned.map((j) => j.kind || j.pins),
  ['lights', 'tree', 0],
);
assert.deepEqual(
  pinned.slice(0, 2).map((j) => [j.site[0], j.site[2], j.target]),
  [
    [-20, -20, 'Ground'],
    [20, -20, 'Ground'],
  ],
);
check(
  'not workspace:FindFirstChild("BuildPoint1") and workspace.Blueprint6.Step1.Foot.SelectionBox and not workspace.Blueprint6.Step4.Lamp:FindFirstChild("PointLight")',
);
check('workspace.Blueprint6.Step4.Lamp.Transparency>0.8');
run(36);
check('math.abs(workspace.Blueprint6.Step4.Lamp.Transparency-0.74)<0.01');
for (let i = 0; i < 400 && !run().some((j) => j.id === 6 && j.step === 1); i++) {}
check('workspace.LocalBuild6.Foot.Transparency>0 and workspace.LocalBuild6.Foot.Position.Y>0.14');
run(6);
check('workspace.Builder8_1.Hammer.Position.Y < 1.8');
run(16);
check('math.abs(workspace.Builder8_1.Hammer.Position.Y - 2) < 0.01');
check(
  'workspace.LocalBuild6.Foot.Transparency==0 and math.abs(workspace.LocalBuild6.Foot.Position.Y-0.14)<0.001',
);
check(
  'not workspace.Blueprint6:FindFirstChild("Step1") and workspace.Blueprint6.Step2 and workspace.LocalBuild6.Foot.Position.X==-20 and workspace.LocalBuild7.Planter.Position.X==20',
);
fire('remove', '6');
check(
  'not workspace:FindFirstChild("Blueprint6") and not workspace:FindFirstChild("Builder8_1") and workspace.Builder8_2',
);
script('workspace.LocalBuild7.Planter:Destroy()');
const failed = run(650).find((j) => j.status === 'review');
assert.equal(failed.checked, false);
const failedCard = cardState('showResult', '7');
assert.equal(failedCard.checked, false);
assert.equal(failedCard.slot, 2);
assert.equal(failedCard.count, 1);
assert.equal(failedCard.point, 0);
assert.deepEqual(failed.anchor, finalAnchors[1]);
assert.ok(failed.duration > 6.8 && failed.duration < 7);
check('not workspace:FindFirstChild("Builder8_1") and workspace.Builder8_2.Helmet', 0);
check(
  'not workspace:FindFirstChild("Blueprint7") and workspace.LocalBuild7.Crown and workspace.Builder8_2.Helmet',
);
assert.equal(fire('remove', '7')[0].status, 'removed');
assert.equal(cardState(), '');
run(10);
check(
  'not workspace:FindFirstChild("Builder8_2") and not workspace:FindFirstChild("LocalBuild7")',
  0,
);
assert.equal(fire('pin', '-20 0 -20')[0].pins, 1);
propose('proposeAtPins', 'path', 9);
assert.equal(fire('clearPins')[0].pins, 0);
check('not workspace:FindFirstChild("Builder9_1") and not workspace:FindFirstChild("BuildPoint1")');
rejected('buildAtPins', 'path', 9);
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
  'PASS single player, worker proposals, site checks, approvals, pins, pause, review, edit and cancellation',
);
