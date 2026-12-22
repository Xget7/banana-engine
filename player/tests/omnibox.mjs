import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-omnibox-'));
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  'export const version="banana-control-v1"; export function handle(req, res) { res.writeHead(503).end(); }',
);

const part = (name, x, ref) => `
  <Item class="Part" referent="${ref}"><Properties>
    <string name="Name">${name}</string>
    <bool name="Anchored">true</bool>
    <CoordinateFrame name="CFrame"><X>${x}</X><Y>3</Y><Z>-10</Z>
      <R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22>
    </CoordinateFrame>
    <Vector3 name="size"><X>3</X><Y>6</Y><Z>1</Z></Vector3>
  </Properties></Item>`;
const model = `<roblox version="4"><Item class="Model" referent="gate">
  <Properties><string name="Name">B1a2b3c_Gate</string></Properties>
  ${part('Post', 5, 'left')}${part('Post', 9, 'right')}
</Item></roblox>`;

const host = `
  const nativeFetch=window.fetch;
  window.EventSource=class {
    constructor() { window.stream=this; }
    addEventListener(name, show) { this.show=show; }
    close() {}
  };
  window.requests=[];
  window.lives=0;
  const order=[['interviewer','Game Interviewer'],['designer','Game Designer'],['planner','Build Planner'],
    ['models','3D Models Specialist'],['map','Map & Environment Specialist'],['gameplay','Gameplay Engineer'],
    ['ui','UI Specialist'],['vfx','VFX Specialist'],['sfx','SFX Specialist'],['animation','Animation Specialist'],
    ['testing','Blind Playtester']];
  const stubs=['animation','map','sfx','testing'];
  window.host={revision:3,undo:undefined,reviews:[],units:[],todo:[],active:{},pending:undefined};
  const hud=()=>({
    robots:order.map(([role,label])=>({role,label,
      status:host.active[role]?'working':stubs.includes(role)?'stub':'ready',
      ...(host.active[role]&&{activeTaskGoal:host.active[role]})})),
    omnibox:{placeholder:'Ask Banana anything',activeChip:null,selectedTarget:null,activeTopology:null,
      ...(host.pending&&{pendingClarification:host.pending})},
    todo:host.todo,
  });
  const deferred=(role,goal)=>({role,label:order.find(([name])=>name===role)[1],goal,reason:'specialist_not_ready'});
  const preview=(request,builders,later=[])=>{
    host.reviews=[...host.reviews,{job:request.id,label:request.message,approval:'digest'}];
    host.todo=[...host.todo,...later.map(item=>({kind:'capability',...item}))];
    return {kind:'preview',topology:'feature',builders,deferred:later,job:request.id,approval:'digest',verdict:'pass'};
  };
  const answers={
    async 'Make a gem that chimes'(request) {
      host.active={vfx:'Sparkle around the gem'};
      await new Promise(done=>{window.finish=done});
      host.active={};
      return preview(request,['vfx'],[deferred('sfx','Chime when collected')]);
    },
    'Coin counter':request=>preview(request,['ui']),
    'Play a chime':request=>{
      const later=[deferred('sfx','Play a chime')];
      host.todo=[...host.todo,...later.map(item=>({kind:'capability',...item}))];
      return {kind:'deferred',id:request.id,topology:'defer',deferred:later};
    },
    'Make it harder':request=>{
      host.pending={id:request.id,question:'What should be harder?',options:['Faster lava','Fewer lives']};
      return {kind:'clarify',...host.pending};
    },
    'Faster lava':request=>{ host.pending=undefined; return preview(request,['gameplay']); },
    'Paint the post red':request=>{
      host.pending={id:request.id,candidates:['Post','Post#2'].map((name,i)=>({id:String(i),path:'Workspace/B1a2b3c_Gate/'+name}))};
      return {kind:'point',...host.pending};
    },
    'Paint this blue':request=>preview(request,['models']),
    'Invent a game':request=>({kind:'brief',id:request.id,brief:{kind:'game',summary:'Collect gems before the lava rises.',capabilities:[],decisions:[]}}),
    undo:()=>{ host.revision++; host.undo=undefined; return {kind:'undone',revision:host.revision}; },
    stop:()=>{ host.active={}; window.finish?.(); return {kind:'stop'}; },
    'Break it':request=>({kind:'failed',id:request.id,reason:'The builder ran out of attempts.'}),
  };
  window.fetch=async (url,opts)=>{
    if(url!=='/api/turn')return nativeFetch(url,opts);
    const request=JSON.parse(opts.body);
    if(request.action==='live') { lives++; return Response.json({revision:host.revision,undo:host.undo,reviews:host.reviews,units:host.units,hud:hud()}); }
    if(request.action==='model')return new Response(${JSON.stringify(model)});
    requests.push(request);
    if(request.action==='status')return Response.json({jobs:[]});
    if(request.action==='approve'){
      const review=host.reviews.find(({job})=>job===request.job);
      host.reviews=host.reviews.filter(item=>item!==review);
      host.revision++;
      host.undo=request.job;
      host.units=[...host.units,{id:'unit-'+host.revision,job:request.job,label:review.label}];
      return Response.json({job:request.job,revision:host.revision});
    }
    if(request.action==='cancel'){
      host.reviews=host.reviews.filter(({job})=>job!==request.job);
      return Response.json({jobs:[]});
    }
    if(request.action==='undo'){
      host.units=host.units.filter(({job})=>job!==host.undo);
      host.undo=undefined;
      host.revision++;
      return Response.json({revision:host.revision});
    }
    if(request.action!=='omnibox')return Response.json({}, {status:400});
    if(request.target==='Workspace/B1a2b3c_Gate/Gone')return Response.json({}, {status:409});
    if(host.pending?.candidates&&host.pending.id===request.id){
      host.pending=undefined;
      return Response.json(preview(request,['models']));
    }
    return Response.json(await answers[request.message](request));
  };
  const post=Worker.prototype.postMessage;
  Worker.prototype.postMessage=function(data,...args){
    if(data?.advance && !window.scene){
      window.scene=this;
      this.addEventListener('message',({data})=>{
        for(const line of data.logs||[]){
          const match=line.match(/^client Output AIM (.+)$/);
          if(match) window.aim=JSON.parse(match[1]);
        }
      });
    }
    return post.call(this,data,...args);
  };
  window.el=selector=>document.querySelector('#planner '+selector);
  window.els=selector=>[...document.querySelectorAll('#planner '+selector)];
  window.press=name=>els('.idea-card button').find(button=>button.innerText===name).click();
  window.rows=()=>els('.chat-turn:last-child > *').slice(1).map(row=>row.querySelector('p').innerText);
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
  const click = (selector) => read(`el(${JSON.stringify(selector)}).click()`);
  const press = (name) => read(`press(${JSON.stringify(name)})`);
  const say = async (text) => {
    await read("el('.prompt textarea').select()");
    await send('Input.insertText', { text });
    await click('.go');
  };
  const last = () =>
    read("(({ id, ...request }) => request)(requests.findLast(({ action }) => action!=='status'))");
  const heading = () => read("el('.idea-card').offsetHeight ? el('.idea-heading').innerText : ''");
  const team = () =>
    read("els('.team li').map(row=>[row.dataset.role,row.dataset.state,row.innerText])");
  await tab.playable();
  await until("!!el('.visuals')", 'one composer for every request');
  assert.deepEqual(
    await read("els('.chat-drag > button').map(button=>button.ariaLabel??button.innerText.trim())"),
    ['Starter ideas', 'Visuals', 'Move interview'],
  );
  const shine = await read(
    "(({ animationName, pointerEvents }) => [animationName, pointerEvents])(getComputedStyle(el('.visuals'), '::after'))",
  );
  assert.deepEqual(shine, ['visuals-shine', 'none']);
  assert.equal(await read("el('.prompt textarea').placeholder"), 'Ask Banana anything');
  assert.equal(await read("el('.worker-toggle span').innerText"), '7');
  assert.deepEqual(await team(), []);
  assert.equal(await read("el('aside .tickets').innerText.trim()"), 'To-do');
  assert.equal(await read("el('.builds, .roster, [data-do=builds], [data-kind]')"), null);

  await click('.visuals');
  assert.equal(await read("el('.visuals').ariaPressed"), 'true');
  await say('Make a gem that chimes');
  await until("typeof window.finish==='function'", 'request in flight');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Make a gem that chimes',
    chip: 'visuals',
  });
  assert.equal(await read("el('.visuals').ariaPressed"), 'false', 'a chip covers one message');
  await until("el('.team li')?.dataset.role==='vfx'", 'the working robot, without an event');
  assert.match((await team())[0][2], /VFX Specialist\s+Working\s+Sparkle around the gem/);
  assert.equal(await read("el('form').dataset.interview"), 'thinking');
  assert.match((await read('rows()'))[0], /VFX Specialist working/);
  assert.equal(await read("el('.prompt [aria-label=Stop]').offsetHeight>0"), true);
  await tab.keep('omnibox-working');
  await read('finish()');
  await until(
    "el('.save-goal')?.offsetHeight>0 && els('.idea-card .save-goal').length===1",
    'review',
  );
  assert.equal(await heading(), 'Make a gem that chimes');
  assert.deepEqual(await team(), []);
  assert.equal(await read("el('.idea-queue').innerText.trim()"), 'Queued SFX Specialist');
  assert.deepEqual(await read('rows()'), [
    'Ready to review Make a gem that chimes',
    'Queued SFX Specialist',
  ]);
  assert.equal(await read("el('.queue-count').innerText"), '1');
  await wait(300);
  await tab.keep('omnibox-review');

  await press('Approve');
  await until("els('.idea-choices button').some(button=>button.innerText==='Undo')", 'approved');
  assert.equal((await last()).action, 'approve');
  assert.equal((await read('rows()'))[0], 'Accepted Make a gem that chimes');
  await press('Undo');
  await until("rows()[0].startsWith('Removed')", 'undone');
  assert.deepEqual(await last(), { action: 'undo', revision: 4 });

  await say('Coin counter');
  await until("rows()[0]==='Ready to review Coin counter'", 'interface');
  assert.equal((await last()).chip, null, 'the router finds the UI agent');
  await press('Discard');
  await until("rows()[0]==='Removed Coin counter'", 'discarded');
  assert.equal((await last()).action, 'cancel');

  await say('Make it harder');
  await until("els('.idea-choices button').length===2", 'question');
  assert.equal(await heading(), 'What should be harder?');
  assert.deepEqual(await read('rows()'), [], 'the open question is on the card only');
  assert.equal(await read("el('form').dataset.interview"), 'question');
  await tab.keep('omnibox-question');
  await press('Faster lava');
  await until("rows()[0]==='Ready to review Faster lava'", 'answered');
  assert.deepEqual(await last(), { action: 'omnibox', message: 'Faster lava', chip: null });
  await press('Approve');
  await until("!!el('.live-work [data-state=live]')", 'the unit is in the world', 20000);

  await read(
    `scene.postMessage(${JSON.stringify({
      server: false,
      script: `
      local gate=workspace:WaitForChild("B1a2b3c_Gate")
      local previous
      game:GetService("RunService").Heartbeat:Connect(function()
        if not gate.Parent then return end
        local at={}
        for i,post in gate:GetChildren() do
          local v=workspace.CurrentCamera:WorldToViewportPoint(post.Position)
          at[i]={v.X,v.Y}
        end
        local ground=workspace.CurrentCamera:WorldToViewportPoint(Vector3.new(0,0,-14))
        at[3]={ground.X,ground.Y}
        local rim=workspace:FindFirstChild("PointRim")
        local data=game.HttpService:JSONEncode({at=at,rim=rim and (rim.Color.G<0.5 and "red" or "white")})
        if previous~=data then print("AIM "..data) previous=data end
      end)`,
    })})`,
  );
  await until('window.aim?.at?.length===3', 'project the gate', 5000);
  const bounds = await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
  async function pick(index, rim) {
    const [x, y] = await read(`aim.at[${index}]`);
    const target = { x: x + bounds.left, y: y + bounds.top };
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...target });
    await until(`aim.rim===${JSON.stringify(rim)}`, rim + ' beam', 5000);
    for (const type of ['mousePressed', 'mouseReleased'])
      await send('Input.dispatchMouseEvent', { type, ...target, button: 'left', clickCount: 1 });
  }
  assert.equal(await read("els('.chat-turn').some(row=>row.offsetHeight>0)"), true);
  await read('document.activeElement.blur()');
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'q', code: 'KeyQ' });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'q', code: 'KeyQ' });
  await until("!els('.chat-turn').some(row=>row.offsetHeight>0)", 'the chat uncovers the scene');
  await pick(2, 'red');
  await until(
    "el('.idea-copy [role=alert]')?.innerText.includes('Banana didn’t build this')",
    'refused',
  );
  await pick(1, 'white');
  await until("el('.chat-tag')?.innerText.trim()==='Post#2'", 'picked');
  assert.equal(await read("el('.idea-copy [role=alert]')"), null);
  await tab.keep('omnibox-target');
  await say('Paint this blue');
  await until("rows()[0]==='Ready to review Paint this blue'", 'painted');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Paint this blue',
    chip: null,
    target: 'Workspace/B1a2b3c_Gate/Post#2',
  });
  assert.equal(
    await read("el('.chat-turn:last-child .chat-target').innerText.trim()"),
    'At Post#2',
  );
  await press('Discard');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await say('Paint the post red');
  await until("els('.idea-choices button').length===2", 'candidates');
  assert.equal(await heading(), 'Which one?');
  const asked = await read('requests.at(-1).id');
  await until("el('.chat-tag')?.innerText.trim()==='Point'", 'pointing starts by itself');
  await pick(0, 'white');
  await until("rows()[0]?.startsWith('Ready to review')", 'pointed');
  assert.deepEqual(await read('requests.at(-1)'), {
    action: 'omnibox',
    id: asked,
    message: 'Post',
    chip: null,
    target: 'Workspace/B1a2b3c_Gate/Post',
  });
  await press('Discard');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await say('Play a chime');
  await until("rows()[0]==='Queued SFX Specialist'", 'queued');
  assert.equal(await heading(), 'Play a chime');
  assert.equal(await read("el('.queue-count').innerText"), '2');
  await read(
    "host.todo=[...host.todo,{kind:'capability',role:'map',label:'Map & Environment Specialist',goal:'Raise the hills',reason:'specialist_ready'},{kind:'decision',id:'win',goal:'How does a round end?'}];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("el('.queue-count').innerText==='4'", 'an event refreshes the queue');
  await click('aside .tickets');
  await read(
    "window.board=selector=>[...document.querySelector('#ticket-board iframe').contentDocument.querySelectorAll(selector)]",
  );
  await until("board('article .live').length===4", 'queued tickets');
  assert.equal(await read("board('article').length"), 4);
  assert.equal(await read("board('#start, [name=kind], #examples').length"), 0);
  assert.deepEqual(
    await read(
      "board('article:has(.live)').map(row=>[row.querySelector('.title').innerText,row.querySelector('.live').innerText,row.draggable])",
    ),
    [
      ['Chime when collected', 'Queued', false],
      ['Play a chime', 'Queued', false],
      ['Raise the hills', 'Ready', false],
      ['How does a round end?', 'Question', false],
    ],
  );
  await tab.keep('omnibox-todo');
  await read("board('.title')[2].click()");
  await read("board('#chat')[0].click()");
  await until("!document.querySelector('#ticket-board')", 'board closed');
  assert.equal(await read("el('.prompt textarea').value"), 'Raise the hills');

  await say('Invent a game');
  await until("!!el('.reply-message')", 'brief');
  assert.equal((await read('rows()'))[0], 'Collect gems before the lava rises.');
  assert.equal(await read("!!el('.design-link')"), true);
  assert.equal(await read("el('.prompt textarea').offsetHeight>0"), true, 'the composer stays');

  await click('.visuals');
  await say('Break it');
  await until(
    "el('.idea-copy [role=alert]')?.innerText.includes('ran out of attempts')",
    'failure',
  );
  assert.equal(await read("el('.prompt textarea').value"), 'Break it');
  assert.equal(await read("el('.visuals').ariaPressed"), 'true');
  assert.equal(await read("el('form').dataset.interview"), 'error');
  await read("document.querySelector('#planner .idea-close').click()");
  await until("el('.visuals').ariaPressed==='false'", 'cleared');

  await say('Make a gem that chimes');
  await until("typeof window.finish==='function' && host.active.vfx", 'running');
  await read("el('.prompt textarea').select()");
  await send('Input.insertText', { text: 'stop' });
  await click('.go');
  await until(
    "host.active.vfx===undefined && rows().includes('Stopped')",
    'a message can interrupt',
  );

  await click('.worker-toggle');
  await until("els('.team li').length===10", 'every robot');
  assert.deepEqual(
    (await team()).filter(([, state]) => state === 'stub').map(([role]) => role),
    ['map', 'sfx', 'animation', 'testing'],
  );
  await wait(300);
  await tab.keep('omnibox-robots');
  await click('.worker-toggle');

  const quiet = await read('lives');
  await wait(4500);
  assert.equal(await read('lives'), quiet, 'nothing polls while the robots rest');

  await say('Make it harder');
  await until("els('.idea-choices button').length===2", 'question');
  for (const width of [1280, 390, 320]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 650,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(400);
    assert(
      await read(`{
        const form=el('form'), box=form.getBoundingClientRect();
        const grip=el('.chat-grip').getBoundingClientRect(), chip=el('.visuals').getBoundingClientRect();
        box.left>=0 && box.right<=innerWidth && box.top>=0 && box.bottom<=innerHeight &&
          form.scrollWidth<=form.clientWidth && chip.right<=grip.left && grip.right<=box.right &&
          el('.idea-heading').getBoundingClientRect().bottom<=el('.idea-choices').getBoundingClientRect().top
      }`),
      'composer fits at ' + width,
    );
    await tab.keep('omnibox-' + width);
  }
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS chips, picked object, robots, queue, question, pointing, approval, undo, brief, failure, stop and widths',
  );
} finally {
  await tab?.close();
  rmSync(folder, { recursive: true, force: true });
}
