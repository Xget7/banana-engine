import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-roster-'));
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  'export const version="banana-control-v1"; export function handle(req, res) { res.writeHead(503).end(); }',
);

// Every request stays open until the test answers it, and nothing but the host names a robot.
const host = `
  const nativeFetch=window.fetch;
  const listeners={};
  window.EventSource=class {
    addEventListener(name, show) { listeners[name]=show; }
    close() {}
  };
  const labels={interviewer:'Game Interviewer',designer:'Game Designer',planner:'Build Planner',models:'3D Models Specialist',
    vfx:'VFX Specialist',narrator:'Story Narrator',ui:'UI Specialist'};
  window.host={reviews:[],roster:{version:1,phase:'idle',agents:[]},pending:undefined};
  window.tell=(phase,states={},version=host.roster.version+1)=>{
    const agents=Object.entries(states).map(([role,told])=>({role,label:labels[role],...(told.state?told:{state:told})}));
    const [asker]=agents.filter(({state})=>state==='asking');
    const roster={version,phase,agents,handoffs:host.handoffs,...(asker&&{askedBy:asker.role})};
    if(version>host.roster.version)host.roster=roster;
    listeners.roster?.({data:JSON.stringify(roster)});
    if(agents.some(agent=>agent.area))listeners.state({data:JSON.stringify({build:'active',jobs:[]})});
  };
  window.fetch=async (url,opts)=>{
    if(url!=='/api/turn')return nativeFetch(url,opts);
    const request=JSON.parse(opts.body);
    if(request.action==='live')return Response.json({revision:1,reviews:host.reviews,units:[],stuck:[],hud:{
      robots:Object.entries(labels).map(([role,label])=>({role,label,status:'ready',
        ...(host.roster.agents.some(agent=>agent.role===role&&agent.area&&agent.state==='working')&&{progress:{step:'writing'}})})),
      omnibox:{placeholder:'Ask Banana anything',activeChip:null,selectedTarget:null,activeTopology:null,
        ...(host.pending&&{pendingClarification:host.pending})},
      todo:[],roster:host.roster}});
    if(request.action==='status')return Response.json({jobs:[]});
    window.request=request;
    return Response.json(await new Promise(done=>{window.answer=done}));
  };
  const post=Worker.prototype.postMessage;
  Worker.prototype.postMessage=function(data,...args){
    if(data?.advance && !window.scene){
      window.scene=this;
      this.addEventListener('message',({data})=>{
        for(const line of data.logs||[]){
          const crew=line.match(/^client Output CREW (.*)$/);
          if(crew) window.crew=crew[1];
          const passed=line.match(/^client Output PASSED (.*)$/);
          if(passed)window.passed.push(passed[1]);
          const came=line.match(/^client Output CAME (.*)$/);
          if(came) (window.came??=[]).push(came[1]);
        }
      });
    }
    return post.call(this,data,...args);
  };
  window.el=selector=>document.querySelector('#planner '+selector);
  window.els=selector=>[...document.querySelectorAll('#planner '+selector)];
  window.shown=()=>({
    rail:els('.team li').map(row=>row.dataset.role+' '+row.querySelector('[data-state]').innerText.trim()),
    chat:els('.chat-turn:last-child > *').slice(1).map(row=>row.querySelector('p').innerText),
    faces:els('.chat-turn:last-child > * .chat-author .robot[data-role]').map(face=>face.dataset.role),
  });
`;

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
  const say = async (text) => {
    await read("delete window.answer;el('.prompt textarea').select()");
    await send('Input.insertText', { text });
    await read("el('.go').click()");
    await until('!!window.answer', 'request in flight');
  };
  const luau = (script) =>
    read(`scene.postMessage({server:false,script:${JSON.stringify(script)}})`);
  const world = async () => {
    await read('delete window.crew');
    await luau(`
      local list = {}
      for _, model in workspace.CityRobots:GetChildren() do
        table.insert(list, model.Name .. " " .. tostring(model:GetAttribute("Step")))
      end
      table.sort(list)
      print("CREW " .. (list[1] and table.concat(list, ",") or "none"))
    `);
    await until('!!window.crew', 'the robots of the scene');
    return read('window.crew');
  };
  const stands = async (expected) => {
    for (let i = 0; i < 40; i++) {
      if ((await world()) === expected) return;
      await wait(200);
    }
    assert.equal(await world(), expected);
  };
  const follow = async (role, area) => {
    await read('delete window.crew');
    await luau(`
      local robot = workspace.CityRobots:WaitForChild("${role}")
      local root = robot:WaitForChild("HumanoidRootPart")
      local center = Vector3.new(${area.center.join()})
      local size = Vector3.new(${area.size.join()})
      local function beyond()
        local off = root.Position - center
        return math.max(math.abs(off.X) - size.X / 2, math.abs(off.Z) - size.Z / 2)
      end
      local began = os.clock()
      repeat
        task.wait()
      until robot:GetAttribute("Pose") and beyond() <= 3.6 or os.clock() - began > 15
      local start, out, moved = root.Position, -math.huge, 0
      began = os.clock()
      while os.clock() - began < 10 do
        out = math.max(out, beyond())
        moved = math.max(moved, (root.Position - start).Magnitude)
        task.wait()
      end
      local parts = 0
      for _, part in robot.UpperTorso:GetChildren() do
        parts += part.Name == "Console" and 1 or 0
      end
      print(string.format("CREW %.2f %.2f %d %s", out, moved, parts, robot:GetAttribute("Step")))
    `);
    await until('!!window.crew', role + ' in its area', 30000);
    const [out, moved, parts, step] = (await read('window.crew')).split(' ');
    return { out: Number(out), moved: Number(moved), parts: Number(parts), step };
  };
  const stays = ({ out, moved }) => {
    assert.ok(out <= 3.6, `the robot leaves the place it builds on by ${out} studs`);
    assert.ok(moved > 2, `the robot walks around its work: ${moved}`);
  };
  await tab.playable();
  await until("!!el('.visuals')", 'one composer for every request');
  await luau(`
    workspace:WaitForChild("CityRobots").ChildAdded:Connect(function(model)
      print("CAME " .. model.Name)
    end)
  `);

  await say('Add a sparkling gem');
  await read("tell('routing')");
  await wait(1500);
  assert.deepEqual(
    await read('shown()'),
    { rail: [], chat: ['Thinking'], faces: [] },
    'nobody works on a request that is still being read',
  );
  assert.equal(await world(), 'none', 'no robot comes for a guess');
  await tab.keep('roster-routing');

  await read("tell('planning',{designer:'working'})");
  await stands('designer work');
  await read('window.passed=[]');
  await luau(`
    local crew = workspace.CityRobots
    local giver = crew.designer
    local pushed, portal, faded = 0, 0, 0
    local began = os.clock()
    repeat
      task.wait()
      local set = workspace.RobotPaths:FindFirstChild("designer")
      local receiver = crew:FindFirstChild("planner")
      if set and receiver and giver:GetAttribute("Step") == "handoff" then
        for _, part in set:GetChildren() do
          local near = (part.Position - receiver.HumanoidRootPart.Position).Magnitude < 2.5
          pushed = part.Transparency == 0 and near and 1 or pushed
        end
      end
      for _, part in workspace.RobotPaths:GetChildren() do
        portal = part:IsA("BasePart") and part.Size.Y > 6 and 1 or portal
      end
      faded = giver.Head.LocalTransparencyModifier == 1 and 1 or faded
    until pushed + portal + faded == 3 or os.clock() - began > 14
    local left = os.clock()
    repeat
      task.wait()
    until not giver.Parent or os.clock() - left > 12
    print(string.format("PASSED %d %d %d %d", pushed, portal, faded, giver.Parent and 0 or 1))
  `);
  await read(`{
    host.handoffs=[
      {turn:request.id,role:'interviewer',detail:'Collect gems'},
      {turn:'elsewhere',role:'designer',detail:'Another request'},
      {turn:request.id,role:'designer',detail:'A garden around a jade gem'},
    ];
    tell('planning',{planner:{state:'working',turn:request.id},vfx:'queued'});
  }`);
  await until("shown().rail.join()==='planner Working'", 'who the host names, without a poll');
  await until('shown().chat.length === 3', 'completed steps stay with this request');
  const handoffs = await read('shown()');
  assert.match(
    handoffs.chat.join(' '),
    /Game Interviewer.*Collect gems.*Game Designer.*garden.*Build Planner.*tasks/s,
  );
  assert.doesNotMatch(handoffs.chat.join(' '), /Another request|Add a sparkling gem/);
  assert.deepEqual(handoffs.faces, ['interviewer', 'designer', 'planner']);
  await tab.keep('roster-handoffs');
  await until('window.passed.length===1', 'the end of the handoff', 30000);
  assert.equal(
    await read('window.passed[0]'),
    '1 1 1 1',
    'the work reaches the planner, a portal opens, the designer enters it and is gone',
  );
  await stands('planner work');

  await read(`{
    host.pending={id:request.id,question:'How many gems?',options:['One','Ten'],askedBy:'planner'};
    tell('waiting_for_user',{planner:'asking'});
    answer({kind:'clarify',...host.pending});
  }`);
  await until("els('.idea-choices button').length===2", 'question');
  assert.deepEqual(await read('shown()'), {
    rail: ['planner Needs you'],
    chat: [...handoffs.chat.slice(0, 2), 'How many gems?'],
    faces: ['interviewer', 'designer', 'planner'],
  });
  assert.equal(
    await read("el('.chat-turn:last-child .reply-message').ariaLabel"),
    'Build Planner',
    'the question has the name of its asker',
  );
  await stands('planner asks');
  await tab.keep('roster-planner-asks');

  await say('Ten');
  await read("tell('routing',{planner:'asking'})");
  await wait(500);
  assert.deepEqual(
    await read('shown()'),
    { rail: ['planner Needs you'], chat: ['Build Planner is thinking'], faces: ['planner'] },
    'the asker stays until the host says otherwise',
  );
  await read("tell('planning',{planner:'queued',vfx:'queued'})");
  await wait(300);
  await read("tell('building',{vfx:'working',models:'working'})");
  await until("shown().rail.join()==='vfx Working,models Working'", 'two at once');
  await stands('models work,vfx work');
  await read("tell('planning',{planner:'working'},2)");
  await wait(300);
  assert.equal((await read('shown()')).rail.join(), 'vfx Working,models Working', 'old news');
  const area = { center: [60, 5, -50], size: [10, 10, 8] };
  const told = (state) => JSON.stringify({ state, area });
  await read(`tell('building',{models:${told('working')}})`);
  const built = await follow('models', area);
  stays(built);
  assert.deepEqual([built.step, built.parts], ['work', 0], 'no console while it builds');
  await read(`tell('building',{models:${told('playtesting')},ui:${told('working')}})`);
  await until(
    `shown().rail.join()==="models I'm playtesting the game,ui Building"`,
    'the robot says that it playtests',
  );
  await until("el('.robot-sign[data-role=models]')?.dataset.found==='true'", 'its sign');
  const [played, joined] = [await follow('models', area), await follow('ui', area)];
  stays(played);
  stays(joined);
  assert.equal(played.step, 'playtesting');
  assert.ok(played.parts > 5, 'a console in its hands');
  await read("el('.robot-sign[data-role=models]').click()");
  await until(
    `el('.robot-card[data-role=models] p')?.innerText.trim()==="I'm playtesting the game"`,
    'the same on its card',
  );
  await tab.keep('roster-playtesting');
  await read(
    "el('.robot-card').dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))",
  );
  await until("!el('.robot-card')", 'folded');
  await read(`tell('building',{models:${told('working')}})`);
  await stands('models work');
  const after = await follow('models', area);
  stays(after);
  assert.equal(after.parts, 0, 'the console goes away with the playtest');
  await read("tell('building',{narrator:'working'})");
  await until("shown().rail.join()==='narrator Working'", 'a robot this editor never heard of');
  assert.equal(
    await read("el('.team li .robot').dataset.role ?? ''"),
    '',
    'an unknown robot never wears the face of another one',
  );
  await read(`{
    host.pending=undefined;
    tell('idle');
    answer({kind:'stopped',id:request.id});
  }`);
  await until("shown().rail.length===0 && shown().chat[0]==='Stopped'", 'settled');
  assert.deepEqual((await read('shown()')).faces, [], 'a note of the editor has no robot');
  await stands('none');
  const came = await read('window.came');
  assert.ok(!came.includes('interviewer'), came.join());
  assert.equal(came.filter((role) => role === 'planner').length, 1, 'the asker never left');
  console.log('PASS routing without a robot, the asker by name, parallel and unknown robots');
} finally {
  await tab?.close();
  rmSync(folder, { recursive: true, force: true });
}
