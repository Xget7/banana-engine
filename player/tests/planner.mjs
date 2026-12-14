// Run with node tests/planner.mjs. Uses the player's own Luau runtime, no browser or relay.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import Rook from '../../web/browser.js';
import { plan, readPlan } from '../planner.js';

assert.deepEqual(plan('Build a bench and a tree…'), ['bench', 'tree']);
assert.deepEqual(plan('Lighted path + Street lights'), ['path', 'lights']);
assert.deepEqual(plan('build an office and a bench'), []);
assert.deepEqual(plan('a bench and lights and a path'), []);
assert.deepEqual(plan(''), []);
assert.equal(readPlan('server Output CITY_PLAN {'), undefined);
assert.equal(readPlan('client Output CITY_PLAN {"ready":true,"paused":false}'), undefined);
assert.equal(
  readPlan('server Output CITY_PLAN {"worker":1,"id":2,"kind":"<b>","step":0,"status":"building"}'),
  undefined,
);

assert.equal(
  readPlan(
    'server Output CITY_PLAN {"worker":1,"id":2,"kind":"bench","step":0,"status":"building","quest":"invalid"}',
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
if (process.env.R15) {
  const { packageFile } = await import('../../web/server/packages.mjs');
  const root = runtime.UTF8ToString(runtime._packages() >>> 0);
  runtime.FS.mkdirTree(root + '/avatar');
  const path = 'avatar/characterR15DynamicHeadV2.rbxm';
  runtime.FS.writeFile(root + '/' + path, packageFile(path));
}
runtime._core_scripts(0);
give(
  Buffer.from(
    '<roblox version="4"><Item class="Workspace" referent="world"><Properties><string name="Name">Workspace</string></Properties></Item></roblox>',
  ),
);
runtime._load();
function script(code) {
  give(Buffer.from(code));
  const err = runtime.UTF8ToString(runtime._script(1) >>> 0);
  assert.equal(err, '');
}
function run(n = 1) {
  for (let i = 0; i < n; i++) runtime._step();
  const lines = runtime
    .UTF8ToString(runtime._logs() >>> 0)
    .trim()
    .split('\n')
    .filter(Boolean);
  assert.deepEqual(
    lines.filter((l) => l.includes(' Error ')),
    [],
  );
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
script(`local f=Instance.new("Part")
f.Name="Ground" f.Anchored=true f.Size=Vector3.new(200,1,200) f.Position=Vector3.new(0,-0.5,0) f.Parent=workspace
local pad=Instance.new("Part") pad.Name="ClearviewSpawn" pad.Anchored=true pad.Position=Vector3.new(0,0.1,0) pad.Parent=workspace`);
run(12);
script('game.Players:GetPlayers()[1].Character.HumanoidRootPart.CFrame=CFrame.new(0,4,0)');
if (process.argv.includes('--players')) script(read('items.luau'));
script(read('planner.luau'));
script(read('crew-motion.luau'));
function client(code) {
  give(Buffer.from(code));
  assert.equal(runtime.UTF8ToString(runtime._script(0) >>> 0), '');
}
client(read('crew-motion.luau'));
client(read('crew-review.luau'));
client(read('review-models.luau'));
// Use the local package/relay cache only. No asset bytes ship with this test.
if (process.argv.includes('--asset')) {
  assert(process.env.R15);
  const { createHash } = await import('node:crypto');
  const cached = (url) => {
    const u = new URL(url);
    const hash = createHash('sha256')
      .update(u.hostname.endsWith('.rbxcdn.com') ? u.origin + u.pathname : u.href)
      .digest('hex');
    return readFileSync('../out/relay-cache/' + hash);
  };
  globalThis.fetch = async (_, options) => {
    const url = options.headers['x-relay-url'];
    let bytes;
    try {
      bytes = cached(url);
    } catch {
      return new Response('', { status: 404, headers: { 'x-relay': '1' } });
    }
    return new Response(bytes, { headers: { 'x-relay': '1' } });
  };
  script('game.Players.Reef:SetAttribute("R15IdleId","507766666")');
  for (let i = 0; i < 24; i++) {
    run(8);
    await new Promise((resolve) => setImmediate(resolve));
  }
  const test =
    'local t=workspace.Reef.Humanoid.Animator:GetPlayingAnimationTracks()[1] assert(t and t.Length>0 and t.Animation.AnimationId=="rbxassetid://507766666",t and tostring(t.Animation.AnimationId) or "missing track")';
  script(test);
  client(test);
  run();
  console.log('PASS R15 cached ID 507766666 in both worlds');
  process.exit(0);
}
function exercisePlayers() {
  const tall = !!process.env.R15;
  const rig = tall ? 'R15' : 'R6';
  const low = process.argv.includes('--jump');
  run(75);
  // Alma spawns within touching distance of the beacon. Only the human may claim it.
  check(
    'workspace:FindFirstChild("BeaconPickup") and not game.Players.Alma.Backpack:FindFirstChild("Beacon")',
  );
  script('game.ServerStorage.CityItems:Fire("pickup",1)');
  run(3);
  check(
    'game.Players:GetPlayers()[1].Character:FindFirstChild("Beacon") and not workspace:FindFirstChild("BeaconPickup")',
  );
  const characterChecks = `
 local p=game.Players.Pip
 local c=p.Character
 assert(c.Humanoid.RigType==Enum.HumanoidRigType.${rig})
 assert((c:FindFirstChild("Torso") or c.UpperTorso).CanCollide and not c.PrimaryPart.Anchored)
 local hand=c:FindFirstChild("RightHand") or c["Right Arm"]
 assert(c.Fabricator:IsA("Tool") and hand.RightGrip.Part1==c.Fabricator.Handle)
 local anim=c.Humanoid.Animator:GetPlayingAnimationTracks()[1]
 assert(anim and anim.Name=="Building" and anim.Length>0 and anim.IsPlaying)
 local joint=c:FindFirstChild("RightShoulder",true) or c:FindFirstChild("Right Shoulder",true)
 assert(joint and joint:IsA("Motor6D") and joint.Transform~=CFrame.identity)
 `;
  script('game.ServerStorage.CityItems:Fire("slot",1)');
  run(3);
  check(
    'game.Players:GetPlayers()[1].Character.Lantern and not game.Players:GetPlayers()[1].Backpack:FindFirstChild("Fabricator")',
  );
  script(characterChecks);
  client(characterChecks);
  run();
  fire('remove', '1');
  run(110);
  check('game.Players.Pip.Backpack.Fabricator and not workspace.Pip:FindFirstChild("BuildBeam")');
  script(`
 local p=game.Players.Pip
 local wall=Instance.new("Part")
 wall.Name="Wall"
 wall.Size=Vector3.new(12,${low ? 3 : 12},1)
 wall.Position=Vector3.new(-6,wall.Size.Y/2,-14)
 wall.Anchored=true
 wall.Parent=workspace
 game:GetService("RunService").Heartbeat:Connect(function()
  local c=p.Character
  if c and c.PrimaryPart then
   local pos=c.PrimaryPart.Position
   if math.abs(pos.Z+14)<0.6 then
    if math.abs(pos.X+6)>6 then p:SetAttribute("Around",true) end
    if pos.Y>6 then p:SetAttribute("Over",true) end
   end
   local motion=p:GetAttribute("CrewMotion")
   if motion then p:SetAttribute("Saw"..motion,true) end
  end
 end)
 `);
  assert.equal(fire('pin', '-3 0 -30')[0].pins, 1);
  fire('buildAtPins', '1 tree');
  run(45);
  check('#workspace.CrewBuild2:GetChildren()==0 and not workspace.Pip:FindFirstChild("BuildBeam")');
  run(135);
  check('game.Players.Pip:GetAttribute("SawRun") and workspace.Pip.BuildBeam');
  check(
    low
      ? 'game.Players.Pip:GetAttribute("Over") and game.Players.Pip:GetAttribute("SawJump") and game.Players.Pip:GetAttribute("SawFall")'
      : 'game.Players.Pip:GetAttribute("Around") and game.Players.Pip:GetAttribute("SawWalk")',
  );
  run(78);
  script(`
 game.Players.RespawnTime=0.5
 local p=game.Players.Pip
 p:SetAttribute("Prior",#workspace.CrewBuild2:GetChildren())
 assert(p:GetAttribute("Prior")>0)
 p.Character.Humanoid.Health=0
 `);
  run(19);
  check(
    'game.Players.Pip:GetAttribute("CrewState")=="Respawning" and #workspace.CrewBuild2:GetChildren()==game.Players.Pip:GetAttribute("Prior")',
  );
  run(600);
  check(
    'workspace.Pip.Humanoid.Health>0 and workspace.Pip.HardHat and #game.Players:GetPlayers()==4 and workspace.CrewBuild2.Crown and game.Players.Pip:GetAttribute("CrewState")=="Review"',
  );
  fire('accept', '2');
  run(100);
  script(`
 workspace.Wall:Destroy()
 local box=Instance.new("Part")
 box.Name="Barrier"
 box.Anchored=true
 box.Size=Vector3.new(8,20,8)
 box.Position=Vector3.new(-30,10,-20)
 box.Parent=workspace
 `);
  // Place the goal inside an obstacle after the pin has been confirmed.
  script('workspace.Barrier.Parent=game.ServerStorage');
  fire('pin', '-27 0 -21.6');
  fire('buildAtPins', '1 bench');
  script('game.ServerStorage.Barrier.Parent=workspace');
  run(400);
  check('#workspace.CrewBuild3:GetChildren()==0 and not workspace.Pip:FindFirstChild("BuildBeam")');
  script('workspace.Barrier:Destroy()');
  run(830);
  check('workspace.CrewBuild3.Back and workspace.Pip.Humanoid.Health>0');
  check(
    'game.Players:GetPlayers()[1].Character.Lantern and game.Players:GetPlayers()[1].Character.Humanoid.Health>0',
  );
  console.log(
    'PASS',
    rig,
    low ? 'jump and fall' : 'wall detour',
    'client + server Animator, Motor6D, equip, respawn, blocked site and recovery',
  );
}
if (process.argv.includes('--players')) {
  exercisePlayers();
  process.exit(0);
}
const start = run(52);
assert.equal(start[0].ready, true);
check('#game.Players:GetPlayers()==4');
for (const name of ['Alma', 'Pip', 'Reef']) {
  check(
    `game.Players.${name}.Character==workspace.${name} and game.Players:GetPlayerFromCharacter(workspace.${name})==game.Players.${name}`,
  );
  check(
    `workspace.${name}.Humanoid.Health>0 and workspace.${name}.HardHat and (workspace.${name}:FindFirstChild("Left Leg") or workspace.${name}:FindFirstChild("LeftFoot")) and not workspace.${name}.PrimaryPart.Anchored and workspace.${name}.Humanoid.Animator and workspace.${name}.PrimaryPart==workspace.${name}.HumanoidRootPart`,
  );
}
check(
  'workspace.Alma.Blueprint and workspace.Pip.Fabricator and game.Players.Reef.Backpack.Fabricator',
);
check(
  'game.Players.Alma:GetAttribute("CrewRole")=="Architect" and game.Players.Reef:GetAttribute("CrewRole")=="Builder"',
);

assert.equal(start[1].kind, 'lights');
check(
  'workspace.Pip:FindFirstChild("Spark") ~= nil and workspace.Reef:FindFirstChild("Spark")==nil',
);
check(
  'workspace.Pip.BuildBeam and workspace.Alma.Head and game.Players.Reef:GetAttribute("CrewState")=="Available"',
);
assert.ok(fire('assign', '1 tree')[0].error);
assert.ok(fire('assign', '2 cottage')[0].error);
assert.equal(fire('assign', '2 tree')[0].id, 2);
assert.equal(fire('pause', '1')[0].paused, true);
assert.deepEqual(
  run(150).map((j) => j.id),
  [2],
);
check(
  'not workspace.Pip:FindFirstChild("BuildBeam") and game.Players.Pip:GetAttribute("CrewState")=="Paused" and game.Players.Reef:GetAttribute("CrewState")=="Building"',
);
assert.equal(fire('pauseAll')[0].paused, true);
assert.deepEqual(run(140), []);
check('#workspace.CrewBuild1:GetChildren()==0 and #workspace.CrewBuild2:GetChildren()==1');
assert.equal(fire('resumeAll')[0].paused, false);
assert.equal(fire('resume', '1')[0].paused, false);
const built = run(430);
assert.deepEqual(
  built.filter((j) => j.status === 'review').map((j) => j.id),
  [2, 1],
);
check('workspace.CrewBuild1.Lamp.PointLight.Brightness>0 and workspace.CrewBuild2.Crown.Anchored');
client(`local p=game.Players.LocalPlayer.PlayerGui
assert(workspace.ReviewModel1.Lamp and workspace.ReviewModel2.Crown)
assert(not workspace.ReviewModel1.Lamp:FindFirstChildOfClass("PointLight"))
assert(not workspace.ReviewModel2.Crown.CanCollide and not workspace.ReviewModel2.Crown.CanQuery)
p.CrewDetails:Fire(2,132)`);
run(12);
client(`local p=game.Players.LocalPlayer
assert(workspace.Reef.CrewHover.Adornee==workspace.Reef and p:GetAttribute("CardOwner")==2)
assert(workspace.ReviewModel2.Crown)
p.PlayerGui.CrewDetails:Fire(-1,0)
p:SetAttribute("EditorHidden",true)`);
run(3);
client(`assert(not workspace:FindFirstChild("ReviewModel2") and not workspace.Reef:FindFirstChild("CrewHover"))
game.Players.LocalPlayer:SetAttribute("EditorHidden",false)`);
run(3);
client('assert(workspace.ReviewModel2.Crown)');
assert.equal(fire('accept', '2')[0].status, 'kept');
assert.deepEqual(
  fire('edit', '1 bench').map((j) => j.status),
  ['removed', 'building'],
);
check('not workspace:FindFirstChild("CrewBuild1") and workspace:FindFirstChild("CrewBuild3")');
assert.equal(fire('assign', '2 path')[0].kind, 'path');
assert.equal(run(600).filter((j) => j.status === 'review').length, 2);
check('workspace.CrewBuild3.Back and #workspace.CrewBuild4:GetChildren()==12');
assert.equal(fire('remove', '3')[0].status, 'removed');
assert.equal(fire('remove', '2')[0].status, 'removed');
check(
  'not workspace:FindFirstChild("CrewBuild2") and not workspace:FindFirstChild("CrewBuild3") and workspace.CrewBuild4.Tile',
);
assert.ok(fire('accept', '3')[0].error);
assert.equal(fire('accept', '4')[0].status, 'kept');
assert.equal(fire('assign', '1 lights')[0].status, 'building');
assert.equal(fire('remove', '5')[0].status, 'removed');
check('not workspace:FindFirstChild("CrewBuild5") and workspace.CrewBuild4.Tile');
assert.equal(fire('pin', '-20 0 -20')[0].pins, 1);
assert.ok(fire('pin', '-19 0 -20')[0].error);
assert.equal(fire('pin', '20 0 -20')[0].pins, 2);
assert.ok(fire('buildAtPins', '1 lights,1 tree')[0].error);
check(
  'workspace.BuildPoint1 and workspace.BuildPoint2 and not workspace:FindFirstChild("CrewBuild6")',
);
assert.deepEqual(
  fire('buildAtPins', '1 lights,2 tree').map((j) => j.kind || j.pins),
  ['lights', 'tree', 0],
);
check(
  'not workspace:FindFirstChild("BuildPoint1") and workspace.Blueprint6.Step1.Foot.SelectionBox and not workspace.Blueprint6.Step4.Lamp:FindFirstChild("PointLight")',
);
check('workspace.Blueprint6.Step4.Lamp.Transparency>0.8');
run(36);
check('math.abs(workspace.Blueprint6.Step4.Lamp.Transparency-0.74)<0.01');
for (let i = 0; i < 400 && !run().some((j) => j.id === 6 && j.step === 1); i++) {}
check('workspace.CrewBuild6.Foot.Transparency>0 and workspace.CrewBuild6.Foot.Position.Y>0.14');
run(20);
check(
  'workspace.CrewBuild6.Foot.Transparency==0 and math.abs(workspace.CrewBuild6.Foot.Position.Y-0.14)<0.001',
);
check(
  'not workspace.Blueprint6:FindFirstChild("Step1") and workspace.Blueprint6.Step2 and workspace.CrewBuild6.Foot.Position.X==-20 and workspace.CrewBuild7.Planter.Position.X==20',
);
fire('remove', '6');
check('not workspace:FindFirstChild("Blueprint6")');
run(650);
check('not workspace:FindFirstChild("Blueprint7") and workspace.CrewBuild7.Crown');
const architectJob = fire('quest', '1 bench CV-23 architect')[0];
assert.equal(architectJob.reviewer, 0);
assert(run(600).some((j) => j.id === architectJob.id && j.status === 'review'));
client(`local plan=workspace.ReviewModel${architectJob.id}
assert((plan.Base.Position-workspace.Alma.Head.Position).Magnitude<4)
assert(game.Players.Alma:GetAttribute("CrewState")=="Review")
game.Players.LocalPlayer.PlayerGui.CrewDetails:Fire(0,132)`);
run(3);
client(
  'assert(workspace.Alma.CrewHover.Adornee==workspace.Alma) game.Players.LocalPlayer.PlayerGui.CrewDetails:Fire(-1,0)',
);
run();
const replacement = fire('edit', architectJob.id + ' path').at(-1);
assert.equal(replacement.reviewer, 0);
run(10);
client('assert(not workspace:FindFirstChild("ReviewModel' + architectJob.id + '"))');
run();
fire('remove', String(replacement.id));
console.log(
  'Planner passed: commands, two workers, effects, pause/resume, review, edit, accept, reject, undo and cancel.',
);
