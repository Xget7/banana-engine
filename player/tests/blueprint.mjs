import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, rgba, wait } from '../../web/tab.mjs';
import { model, part } from './blueprint-fixture.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-blueprint-'));
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  'export const version="banana-control-v1"; export function handle(req, res) { res.writeHead(503).end(); }',
);

const turned = (angle) => {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  return [c, 0, s, 0, 1, 0, -s, 0, c];
};
const mesh = '<Content name="MeshId"><url>rbxassetid://777000777</url></Content>';
const spy = `<Item class="Script" referent="spy"><Properties><string name="Name">PlanSpy</string>
<ProtectedString name="Source">print("SPY RAN")</ProtectedString></Properties></Item>`;
const first = model('B7_Plan', [
  part('Wall', [0, 10, -60], [16, 12, 2], { turn: turned(0.5) }),
  part('Ramp', [-20, 8, -60], [8, 8, 8], { shape: 'wedge', turn: turned(1) }),
  part('Corner', [20, 8, -60], [8, 8, 8], { shape: 'corner' }),
  part('Drum', [-32, 8, -60], [8, 8, 8], { shape: 'cylinder', turn: turned(0.7) }),
  part('Globe', [32, 8, -60], [8, 8, 8], { shape: 'ball' }),
  part('Shard', [44, 8, -60], [6, 6, 6], { shape: 'mesh', extra: mesh }),
  spy,
]);
const second = model('B7_Plan', [part('Wall', [0, 10, -60], [24, 14, 2])]);
const third = model('B7_Plan', [
  part('Wall', [0, 10, -60], [24, 14, 2]),
  part('Post', [0, 22, -60], [4, 10, 4]),
]);

const host = `
  const nativeFetch=window.fetch;
  window.EventSource=class {
    addEventListener(name, show) { if(name==='state')window.show=show; }
    close() {}
  };
  window.models=${JSON.stringify({ first, second, third })};
  window.current='first';
  window.states=[];
  window.lines=[];
  window.live={revision:1,reviews:[],units:[],hud:{
    robots:[{role:'interviewer',label:'Game Interviewer',status:'ready'}],
    omnibox:{placeholder:'Ask Banana anything',activeChip:null,selectedTarget:null,activeTopology:null},
    todo:[],
  }};
  document.addEventListener('banana-blueprint',({detail})=>states.push(detail.job+' '+detail.state));
  window.work=(change)=>{
    Object.assign(live,{reviews:[],drafts:[],units:[]},change);
    live.revision++;
    window.show?.({data:JSON.stringify({jobs:[],tasks:[],workers:[]})});
    document.dispatchEvent(new CustomEvent('banana-work',{detail:structuredClone(live)}));
  };
  window.fetch=async (url,options)=>{
    if(url==='relay'){
      const wanted=options.headers['x-relay-url'];
      if(wanted.endsWith('/777000777'))return Response.json({location:'https://c0.rbxcdn.com/shard'});
      if(wanted==='https://c0.rbxcdn.com/shard')
        return new Response(${JSON.stringify(readFileSync(new URL('../../web/sample.mesh', import.meta.url), 'latin1'))});
    }
    if(url!=='/api/turn')return nativeFetch(url,options);
    const request=JSON.parse(options.body);
    if(request.action==='model'){
      if(window.broken)return new Response('',{status:503});
      if(request.unit&&window.slow)await window.slow;
      return new Response(models[current]);
    }
    if(request.action==='live')return Response.json(live);
    if(request.action==='status')return Response.json({jobs:[]});
    return Response.json({},{status:503});
  };
  const post=Worker.prototype.postMessage;
  Worker.prototype.postMessage=function(data,...rest){
    if(data?.advance&&!window.scene){
      window.scene=this;
      this.addEventListener('message',({data})=>lines.push(...(data.logs||[])));
    }
    return post.call(this,data,...rest);
  };
`;

const watch = `(async()=>{
  const {View}=await import('/draw.js');
  window.calls=[];
  for(const name of ['blueprint_draw','blueprint_look','blueprint_remove']){
    const native=View.prototype[name];
    View.prototype[name]=function(...values){
      window.view=this;
      calls.push([name.slice(10),values[0],...(name==='blueprint_look'?values.slice(1):[])]);
      return native.apply(this,values);
    };
  }
})()`;

let tab;
try {
  tab = await openTab({
    env: {
      ADDON: '../player',
      CITY_CONTROL: adapter,
      WORLD: resolve('baseplate.rbxlx'),
      RELAY_REPLAY: '1',
    },
    early: [host],
  });
  const { read, until, send } = tab;
  let asked = 0;
  const run = async (server, script) => {
    const tag = 'ASK' + ++asked;
    await read(
      `void scene.postMessage(${JSON.stringify({ server, script: `print("${tag} "..tostring((function() ${script} end)()))` })})`,
    );
    const found = `lines.find(line=>line.includes(${JSON.stringify(tag + ' ')}))`;
    await until('!!' + found, script.slice(0, 60), 8000);
    return (await read(found)).split(tag + ' ')[1];
  };
  const blue = async () => {
    const box = await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
    const { data } = await send('Page.captureScreenshot', {
      format: 'png',
      clip: {
        x: box.x + box.width / 2 + 40,
        y: box.y + box.height / 2 - 20,
        width: 40,
        height: 40,
        scale: 1,
      },
    });
    const pixels = rgba(Buffer.from(data, 'base64'));
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) sum += pixels[i + 2] - pixels[i];
    return (sum * 4) / pixels.length;
  };
  const work = (change) => read(`work(${JSON.stringify(change)})`);
  const heard = (state) => until(`states.at(-1)===${JSON.stringify(state)}`, state, 10000);
  const drawn = () => read('window.view ? [...view.blueprint_stats()] : [0,0,0]');
  const count = (server) =>
    run(
      server,
      `local total=#game.ReplicatedStorage:GetDescendants()
       local own={}
       for _,name in {"CityRobots","RobotPaths"} do table.insert(own,workspace:FindFirstChild(name)) end
       for _,player in game.Players:GetPlayers() do table.insert(own,player.Character) end
       for _,o in workspace:GetDescendants() do
         local moving=false
         for _,owner in own do moving=moving or o==owner or o:IsDescendantOf(owner) end
         if not moving then total+=1 end
       end
       return total`,
    );
  const settled = async () => {
    let last = '';
    for (let same = 0, tries = 0; same < 4 && tries < 40; tries++) {
      const now = [await count(true), await count(false)];
      same = String(now) === last ? same + 1 : 0;
      last = String(now);
      await wait(300);
    }
    return last.split(',');
  };
  const review = (version) => ({
    reviews: [{ job: 'plan', label: 'Plan', approval: 'digest', version, center: [0, 10, -60] }],
  });

  await tab.playable();
  await read(watch);
  await run(
    false,
    `local c=workspace.CurrentCamera c.CameraType=Enum.CameraType.Scriptable
     c.CFrame=CFrame.lookAt(Vector3.new(0,34,-30),Vector3.new(0,10,-60)) return 1`,
  );
  await wait(600);
  const bare = await blue();
  const instances = await settled();

  await work(review(1));
  await heard('plan shown');
  assert.deepEqual(await read('states'), ['plan drawing', 'plan shown']);
  const steps = (await read("calls.filter(([name])=>name==='look')")).map((call) => call.slice(2));
  assert(
    steps.some(([lines, faces]) => lines > 0 && lines < 1 && faces === 0),
    'edges come first',
  );
  assert.deepEqual(steps.at(-1), [1, 1, 1]);
  const [jobs, triangles, edges] = await drawn();
  assert.equal(jobs, 1);
  assert(triangles > 100 && edges > 40, `${triangles} triangles, ${edges} edges`);
  await wait(200);
  assert((await blue()) > bare + 20, 'the plan is blue over the world');
  await tab.keep('blueprint-shown');

  assert.deepEqual([await count(true), await count(false)], instances, 'no instances');
  const look =
    'for _,o in game:GetDescendants() do if o.Name=="B7_Plan" or o.Name=="PlanSpy" then return o:GetFullName() end end return "none"';
  assert.deepEqual([await run(true, look), await run(false, look)], ['none', 'none']);
  const ray = `local hit=workspace:Raycast(Vector3.new(0,40,-60),Vector3.new(0,-39,0)) return hit and hit.Position.Y`;
  const under = Number(await run(true, ray));
  assert(!(under > 1), 'a ray passes through the plan');
  assert.equal(
    await run(
      false,
      // A robot walks up to the plan, so only the rest of the world is counted.
      `local others=OverlapParams.new() others.FilterDescendantsInstances={workspace.CityRobots}
       return #workspace:GetPartBoundsInBox(CFrame.new(0,10,-60),Vector3.new(16,8,8),others)`,
    ),
    '0',
  );
  const fall = `local ball=Instance.new("Part") ball.Name="Dropped" ball.Size=Vector3.one ball.Position=Vector3.new(0,20,-60) ball.Parent=workspace
    task.wait(2) local y=ball.Position.Y ball:Destroy() return y`;
  assert(Number(await run(true, fall)) < 4, 'a part falls through the plan');
  await read(`fetch('world').then(answer=>answer.text()).then(text=>{window.saved=text})`);
  await until('!!window.saved', 'the exported place');
  assert.equal(await read("saved.includes('<roblox')&&!saved.includes('B7_Plan')"), true);
  assert(!(await read("lines.some(line=>line.includes('SPY RAN'))")), 'its scripts stay asleep');

  await read("current='second'; calls.length=0");
  const watching = [];
  await work(review(2));
  for (const end = Date.now() + 900; Date.now() < end; ) watching.push(await blue());
  await heard('plan shown');
  assert(Math.min(...watching) > bare + 15, 'the swap never shows the bare world');
  const swap = await read('calls');
  assert.deepEqual(
    swap.slice(0, 3).map(([name, , ...rest]) => [name, ...rest]),
    [['draw'], ['look', 1, 1, 1], ['remove']],
  );
  assert.equal((await drawn())[0], 1);

  const before = await read('calls.length');
  await work(review(2));
  await wait(300);
  assert.equal(await read('calls.length'), before, 'the same version is not drawn again');

  await work({});
  await until('view.blueprint_stats()[0]===0', 'a rejected plan leaves', 3000);
  await wait(200);
  assert(Math.abs((await blue()) - bare) < 4, 'the world is bare again');

  await work(review(3));
  await heard('plan shown');
  await read('window.slow=new Promise(done=>{window.arrive=done}); calls.length=0');
  await work({ units: [{ id: 'unit-1', job: 'plan', label: 'Plan' }] });
  await wait(1500);
  assert.equal((await drawn())[0], 1, 'an accepted plan waits for the real thing');
  assert((await blue()) > bare + 15);
  await read('arrive()');
  await until('view.blueprint_stats()[0]===0', 'the plan gives way to the unit', 20000);
  assert.equal(await run(false, 'return workspace:FindFirstChild("B7_Plan")~=nil'), 'true');
  const fade = (await read("calls.filter(([name])=>name==='look')")).map((call) => call.at(-1));
  assert(
    fade.some((opacity) => opacity > 0 && opacity < 1),
    'it fades',
  );
  await tab.keep('blueprint-accepted');

  await work({ ...review(4), units: [{ id: 'unit-1', job: 'plan', label: 'Plan' }] });
  await heard('plan shown');
  assert.equal(await run(false, 'return workspace:FindFirstChild("B7_Plan")~=nil'), 'true');
  await work({ units: [{ id: 'unit-1', job: 'plan', label: 'Plan' }] });
  await until('view.blueprint_stats()[0]===0', 'a rejected revision leaves at once', 2000);

  await work({ ...review(5), units: [{ id: 'unit-1', job: 'plan', label: 'Plan' }] });
  await heard('plan shown');
  await read('window.slow=new Promise(done=>{window.arrive=done})');
  await work({ units: [{ id: 'unit-2', job: 'older', label: 'Older' }] });
  await wait(300);
  assert.equal((await drawn())[0], 1, 'a change joined to an older unit waits too');
  await work({});
  await until('view.blueprint_stats()[0]===0', 'undo takes the waiting plan away', 3000);
  await read('arrive()');

  await read('window.broken=true');
  await work({ drafts: [{ job: 'draft', version: 1, center: [0, 10, -60] }] });
  await heard('draft failed');
  await read('window.broken=false');
  await until("states.at(-1)==='draft shown'", 'a failed drawing tries again', 10000);
  await work({});
  await until('view.blueprint_stats()[0]===0', 'the draft leaves', 3000);

  await read('calls.length=0; states.length=0');
  await work({
    reviews: [{ job: 'rules', label: 'Rules', approval: 'digest', center: [0, 0, 0] }],
  });
  await wait(1500);
  assert.deepEqual(await read('[states,calls]'), [[], []], 'work without geometry has no drawing');
  await work({});

  await run(
    true,
    `local wall=Instance.new("Part") wall.Name="Standing" wall.Anchored=true wall.Size=Vector3.new(24,14,2)
     wall.Position=Vector3.new(0,10,-60) wall.Parent=workspace return 1`,
  );
  await wait(600);
  await read("current='third'; window.slow=new Promise(done=>{window.arrive=done})");
  await work(review(7));
  await heard('plan shown');
  await work({ units: [{ id: 'unit-3', job: 'plan', label: 'Plan' }] });
  await wait(2500);
  assert.equal((await drawn())[0], 1, 'parts that were already live are not the accepted work');
  await read('arrive()');
  await until('view.blueprint_stats()[0]===0', 'the revision gives way to the unit', 20000);
  await work({});
  await run(true, 'workspace.Standing:Destroy() return 1');
  await read("current='second'; window.slow=undefined");

  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  await read('calls.length=0');
  await work(review(6));
  await heard('plan shown');
  assert.deepEqual(
    (await read("calls.filter(([name])=>name==='look')")).map((call) => call.slice(2)),
    [
      [1, 1, 1],
      [1, 1, 1],
    ],
    'no animation with reduced motion',
  );
  await work({});
  assert.equal(await read('view.blueprint_stats()[0]'), 0);

  console.log('PASS blueprint');
} finally {
  if (tab) {
    console.log(await tab.read('JSON.stringify(states)'), tab.complaints.slice(-3));
    await tab.close();
  }
  rmSync(folder, { recursive: true, force: true });
}
