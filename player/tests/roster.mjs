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
  const labels={interviewer:'Game Interviewer',planner:'Build Planner',models:'3D Models Specialist',
    vfx:'VFX Specialist',narrator:'Story Narrator'};
  window.host={reviews:[],roster:{version:1,phase:'idle',agents:[]},pending:undefined};
  window.tell=(phase,states={},version=host.roster.version+1)=>{
    const agents=Object.entries(states).map(([role,state])=>({role,label:labels[role],state}));
    const [asker]=agents.filter(({state})=>state==='asking');
    const roster={version,phase,agents,...(asker&&{askedBy:asker.role})};
    if(version>host.roster.version)host.roster=roster;
    listeners.roster?.({data:JSON.stringify(roster)});
  };
  window.fetch=async (url,opts)=>{
    if(url!=='/api/turn')return nativeFetch(url,opts);
    const request=JSON.parse(opts.body);
    if(request.action==='live')return Response.json({revision:1,reviews:host.reviews,units:[],stuck:[],hud:{
      robots:Object.entries(labels).map(([role,label])=>({role,label,status:'ready'})),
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

  await read("tell('planning',{planner:'working',vfx:'queued'})");
  await until("shown().rail.join()==='planner Working'", 'who the host names, without a poll');
  await until("shown().chat[0]?.startsWith('Build Planner is on it')", 'the same in the chat');
  assert.deepEqual((await read('shown()')).faces, ['planner']);
  await stands('planner work');

  await read(`{
    host.pending={id:request.id,question:'How many gems?',options:['One','Ten'],askedBy:'planner'};
    tell('waiting_for_user',{planner:'asking'});
    answer({kind:'clarify',...host.pending});
  }`);
  await until("els('.idea-choices button').length===2", 'question');
  assert.deepEqual(await read('shown()'), {
    rail: ['planner Needs you'],
    chat: ['How many gems?'],
    faces: ['planner'],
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
