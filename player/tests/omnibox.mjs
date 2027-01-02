import assert from 'node:assert/strict';
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-omnibox-'));
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  'export const version="banana-control-v1"; export function handle(req, res) { res.writeHead(503).end(); }',
);

const part = (name, x, ref, y = 3, height = 6) => `
  <Item class="Part" referent="${ref}"><Properties>
    <string name="Name">${name}</string>
    <bool name="Anchored">true</bool>
    <CoordinateFrame name="CFrame"><X>${x}</X><Y>${y}</Y><Z>-10</Z>
      <R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22>
    </CoordinateFrame>
    <Vector3 name="size"><X>3</X><Y>${height}</Y><Z>1</Z></Vector3>
  </Properties></Item>`;
const model = `<roblox version="4"><Item class="Model" referent="gate">
  <Properties><string name="Name">B1a2b3c_Gate</string></Properties>
  ${part('Leg', 5, 'leg', 1.5, 3)}${part('Top', 5, 'top', 4.5, 3)}
</Item>${part('B1a2b3c_Post', 9, 'post')}</roblox>`;

const questions = [
  'What do players mainly do during the battle?\n* Capture and hold trench points\n* Defend the city against waves\n* Push a front line forward',
  'What should a new player do in their first minute?\n* Pick a side, then fight\n* Follow a sergeant through a trench\n* Grab a rifle and shoot targets',
  'What must the first version include, leaving everything else for later?\n* One small map, one weapon\n* Two teams, few weapons\n* Computer soldiers only',
].join('\n\n');
const host = `
  const nativeFetch=window.fetch;
  window.EventSource=class {
    constructor() { window.stream=this; }
    addEventListener(name, show) { if(name==='roster')this.tell=show; else this.show=show; }
    close() {}
  };
  window.requests=[];
  window.rises={};
  window.lives=0;
  const order=[['interviewer','Game Interviewer'],['designer','Game Designer'],['planner','Build Planner'],
    ['models','3D Models Specialist'],['map','Map & Environment Specialist'],['gameplay','Gameplay Engineer'],
    ['ui','UI Specialist'],['vfx','VFX Specialist'],['sfx','SFX Specialist'],['animation','Animation Specialist'],
    ['testing','Blind Playtester']];
  const stubs=['animation','map','sfx','testing'];
  window.host={revision:3,undo:undefined,jobs:[],reviews:[],units:[],todo:[],active:{},pending:undefined};
  let open=0, told;
  host.stuck=[{job:'old',task:'body',label:'Make a cart',reason:'Checks failed',done:0,total:1}];
  const roster=()=>{
    const label=role=>order.find(([name])=>name===role)[1];
    const asker=host.pending?.askedBy??host.plan;
    const agents=Object.entries(host.active).map(([role,task])=>({role,label:label(role),state:'working',task}));
    if(asker&&!host.active[asker])agents.push({role:asker,label:label(asker),state:'asking'});
    const phase=Object.keys(host.active).length?'building':open?'routing':host.pending||host.plan?'waiting_for_user':host.reviews.length?'review':'idle';
    const next=JSON.stringify({phase,agents,...(asker&&{askedBy:asker})});
    if(next!==told?.next)told={next,view:{version:(told?.view.version??0)+1,...JSON.parse(next)}};
    return told.view;
  };
  let sent;
  setInterval(()=>{
    const view=roster();
    if(!window.stream?.tell||sent===view.version)return;
    sent=view.version;
    stream.tell({data:JSON.stringify(view)});
  },20);
  const hud=()=>({
    roster:roster(),
    model:{id:'claude-opus-5-6',label:'Opus 5.6',effort:'medium'},
    robots:order.map(([role,label])=>({role,label,
      status:host.active[role]?'working':stubs.includes(role)?'stub':'ready',
      ...(host.active[role]&&{activeTaskGoal:host.active[role],progress:host.progress}),
      ...(role==='models'&&host.modelProgress&&{progress:host.modelProgress})})),
    omnibox:{images:host.images,targets:host.targets,specialists:host.specialists,spots:host.spots,placeholder:'Ask Banana anything',activeChip:null,selectedTarget:null,activeTopology:null,
      ...(host.pending&&{pendingClarification:host.pending})},
    todo:host.todo,
  });
  const deferred=(role,goal)=>({role,label:order.find(([name])=>name===role)[1],goal,reason:'specialist_not_ready'});
  const preview=(request,builders,later=[])=>{
    host.reviews=[...host.reviews,{job:request.id,label:request.message,approval:'digest',...host.extra}];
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
    'Copy this look':request=>preview(request,['models']),
    'Coin counter':request=>preview(request,['ui']),
    'Build a village':request=>{
      const reply=preview(request,['map']);
      Object.assign(host.reviews.at(-1),{stage:'layout',title:'Village square',placeholders:12,remaining:5});
      return reply;
    },
    'Play a chime':request=>{
      const later=[deferred('sfx','Play a chime')];
      host.todo=[...host.todo,...later.map(item=>({kind:'capability',...item}))];
      return {kind:'deferred',id:request.id,topology:'defer',deferred:later};
    },
    'Make it harder':request=>{
      host.pending={id:request.id,askedBy:'gameplay',question:'What should be harder?',options:['Faster lava','Fewer lives']};
      return {kind:'clarify',...host.pending};
    },
    'Create me a tractor':request=>{
      const models=Array.from({length:20},(_,i)=>({id:String(i+1),name:i===19?'Old tractor':'Tractor '+(i+1),picture:'/robots.png?'+i}));
      host.pending={id:request.id,askedBy:'models',question:'Do you like one of these?',options:['Create from zero'],models:models.slice(0,6),loading:true};
      window.offer=count=>{host.pending.models=models.slice(0,count);host.pending.loading=count<models.length};
      return {kind:'clarify',...host.pending};
    },
    'Tractor 1':request=>answers['Old tractor'](request),
    async 'Old tractor'(request){
      await new Promise(done=>{window.placeModel=done});
      host.pending=undefined;
      return {kind:'preview',topology:'scoped_feature',builders:['models'],deferred:[],job:request.id,approval:'digest',verdict:'pass'};
    },
    'Create from zero':request=>{ host.pending=undefined; return preview(request,['models']); },
    'Plan a trench war':request=>{
      host.pending={id:request.id,askedBy:'interviewer',options:[],question:${JSON.stringify(questions)}};
      return {kind:'clarify',...host.pending};
    },
    'Faster lava':request=>{ host.pending=undefined; return preview(request,['gameplay']); },
    'Paint the post red':request=>{
      host.pending={id:request.id,candidates:['Gate','Post'].map((name,i)=>({id:String(i),path:'Workspace/B1a2b3c_'+name}))};
      return {kind:'point',...host.pending};
    },
    'Put trees here':request=>preview(request,['models']),
    'Paint this blue':request=>preview(request,['models']),
    'Delete it':request=>{
      host.pending={id:request.id,askedBy:'models',question:'Which part of the selected object should be removed, and which parts should stay?',options:[]};
      return {kind:'clarify',...host.pending};
    },
    'This gate':request=>{ host.pending=undefined; return preview(request,['models']); },
    'Make these older':request=>host.refuse?{kind:'failed',id:request.id,reason:'Accept or reject the waiting change first'}:preview(request,['models']),
    'Invent a game':request=>(host.plan='interviewer',{kind:'brief',id:request.id,askedBy:host.plan,brief:{kind:'game',summary:'Collect gems before the lava rises.',capabilities:[],decisions:[]}}),
    'Build it':request=>preview(request,['models']),
    undo:()=>{ host.revision++; host.undo=undefined; return {kind:'undone',revision:host.revision}; },
    stop:()=>{ host.active={}; window.finish?.(); return {kind:'stop'}; },
    'Break it':request=>({kind:'failed',id:request.id,reason:'It did not work when tested'}),
  };
  window.fetch=async (url,opts)=>{
    if(url!=='/api/turn')return nativeFetch(url,opts);
    const request=JSON.parse(opts.body);
    if(request.action==='live') {
      if (++lives === 1) return new Response(null, {status:503});
      const response=Response.json({revision:host.revision,undo:host.undo,game:host.game,reviews:host.reviews,drafts:host.drafts,units:host.units,stuck:host.stuck,hud:hud()});
      if(host.delay){host.delay=false;await new Promise(done=>{window.releaseShelf=done})}
      return response;
    }
    if(request.action==='model')return new Response(${JSON.stringify(model)});
    requests.push(request);
    if(request.action==='dismiss'&&host.pending?.id===request.id){
      host.pending=undefined;
      return Response.json({kind:'dismissed',id:request.id});
    }
    if(request.action==='robot'){
      host.threads??={};
      const rows=host.threads[request.job+'/'+request.task]??=[{seq:1,activity:'Started work'}];
      if(request.message){
        if(host.chatOffline)return new Response(null,{status:503});
        rows.push({seq:rows.length+1,id:request.id,message:request.message,answer:'I am building the back wall.'});
      }
      return Response.json({rows});
    }
    if(request.action==='status')return Response.json({jobs:host.jobs});
    if(request.action==='rate'){
      const item=[...host.reviews,...host.units].find(item=>item.job===request.job);
      const {score,robots,comment}=request;
      item.rating.value={score,robots,comment};
      return Response.json(item.rating.value);
    }
    if(request.action==='approve'){
      const review=host.reviews.find(({job})=>job===request.job);
      host.reviews=host.reviews.filter(item=>item!==review);
      if(review.stage){
        window.detailed=()=>{ host.reviews=[...host.reviews,{...review,stage:undefined,approval:'detail'}]; };
        return Response.json({job:request.job,revision:host.revision,stage:'detail'});
      }
      host.revision++;
      host.undo=request.job;
      host.units=[...host.units,{id:'unit-'+host.revision,job:request.job,label:review.label,rating:review.rating}];
      return Response.json({job:request.job,revision:host.revision});
    }
    if(request.action==='correct')return Response.json({jobs:host.jobs});
    if(request.action==='cancel'){
      host.jobs=host.jobs.filter(({id})=>id!==request.job);
      host.reviews=host.reviews.filter(({job})=>job!==request.job);
      return Response.json({jobs:[]});
    }
    if(request.action==='undo'){
      host.units=host.units.filter(({job})=>job!==host.undo);
      host.undo=undefined;
      host.revision++;
      return Response.json({revision:host.revision});
    }
    if(request.action==='retry'){
      const [build]=host.stuck;
      if(host.gone)return Response.json({}, {status:409});
      host.stuck=[];
      host.active={vfx:'Sparkle around the gem'};
      const outcome=await new Promise(done=>{window.finishRetry=done});
      host.active={};
      if(outcome){ host.stuck=[{...build,reason:outcome}]; return Response.json({kind:'failed',id:build.job,reason:outcome}); }
      return Response.json(preview({id:build.job,message:build.label},['vfx']));
    }
    if(request.action==='revise'){
      if(request.message==='Make it taller')return Response.json({kind:'clarify',id:request.id,question:'How tall?',options:[]});
      host.reviews=host.reviews.filter(({job})=>job!==request.job);
      return Response.json(preview(request,['models']));
    }
    if(host.offline)throw new TypeError('Failed to fetch');
    if(request.action!=='omnibox')return Response.json({}, {status:400});
    if(request.target==='Workspace/B1a2b3c_Gate/Gone')return Response.json({}, {status:409});
    if(host.pending?.candidates&&host.pending.id===request.id){
      host.pending=undefined;
      return Response.json(preview(request,['models']));
    }
    if(request.message.endsWith('Computer soldiers only')){
      host.pending=undefined;
      return Response.json(preview({...request,message:'Computer soldiers only'},['map']));
    }
    if(request.message!=='stop')host.plan=undefined;
    open++;
    try { return Response.json(await answers[request.message](request)); }
    finally { open--; }
  };
  const post=Worker.prototype.postMessage;
  Worker.prototype.postMessage=function(data,...args){
    if(data?.advance && !window.scene){
      window.scene=this;
      this.addEventListener('message',({data})=>{
        for(const line of data.logs||[]){
          const match=line.match(/^client Output AIM (.+)$/);
          if(match) window.aim=JSON.parse(match[1]);
          const crew=line.match(/^client Output CREW (.*)$/);
          if(crew) window.crew=crew[1];
          const rise=line.match(/^client Output RISE (\\w+) (.*)$/);
          if(rise) rises[rise[1]]=rise[2].split(' ').map(Number);
        }
      });
    }
    return post.call(this,data,...args);
  };
  window.el=selector=>document.querySelector('#planner '+selector);
  window.els=selector=>[...document.querySelectorAll('#planner '+selector)];
  window.press=name=>els(':is(.idea-card,.standing) button').find(button=>button.innerText===name).click();
  window.controls=name=>els('button').filter(button=>button.innerText.trim()===name).length;
  window.rows=()=>els('.chat-turn:last-child > *').slice(1).map(row=>row.querySelector('p').innerText);
`;

let tab;
try {
  const world = join(folder, 'Highland Park.rbxlx');
  copyFileSync(resolve('baseplate.rbxlx'), world);
  tab = await openTab({
    env: {
      ADDON: '../player',
      CITY_CONTROL: adapter,
      WORLD: world,
      RELAY_REPLAY: '1',
    },
    early: [host],
  });
  const { read, until, send } = tab;
  const click = (selector) => read(`el(${JSON.stringify(selector)}).click()`);
  const press = (name) => read(`press(${JSON.stringify(name)})`);
  const middle = (selector, down = 0.5) =>
    read(
      `{const box=el(${JSON.stringify(selector)}).getBoundingClientRect();[box.left+box.width/2,box.top+box.height*${down}]}`,
    );
  const paint = (selector, part) =>
    read(`{
      const context=document.createElement('canvas').getContext('2d');
      context.fillStyle=getComputedStyle(el(${JSON.stringify(selector)}))[${JSON.stringify(part)}];
      context.fillRect(0,0,1,1);
      [...context.getImageData(0,0,1,1).data].slice(0,3).join()
    }`);
  const tap = async (key, code = key, modifiers = 0) => {
    for (const type of ['rawKeyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', {
        type,
        key,
        code,
        modifiers,
        windowsVirtualKeyCode:
          { Escape: 27, ArrowLeft: 37, ArrowRight: 39 }[key] ?? code.charCodeAt(3),
      });
  };
  const decide = async (name) => {
    await until("!!el('.standing')", 'a robot holds the review');
    if (await read("!!el('.standing-pill')")) await click('.standing-pill');
    await until("!!el('.standing-card')", 'open review');
    assert.deepEqual(
      await read(
        "[controls('Accept')+controls('Build details'),controls('Approve'),controls('Reject'),controls('Discard')]",
      ),
      [1, 0, 1, 0],
      'one place to decide',
    );
    await press(name);
  };
  const say = async (text) => {
    await read("el('.prompt textarea').select()");
    await send('Input.insertText', { text });
    await click('.go');
  };
  const draw = async (count, width = 64, height = 64) => {
    await read(`(async()=>{
    window.transfer=new DataTransfer();
    for(let i=0;i<${count};i++){
      const canvas=Object.assign(document.createElement('canvas'),{width:${width},height:${height}});
      const paint=canvas.getContext('2d');
      paint.fillStyle=['#e33','#3c6','#36e','#fb0','#a4e'][i]; paint.fillRect(0,0,${width},${height});
      const blob=await new Promise(done=>canvas.toBlob(done));
      transfer.items.add(new File([blob],'look-'+(i+1)+'.png',{type:'image/png'}));
    }
  })()`);
    await until(`transfer.items.length===${count}`, 'drawn images');
  };
  const thumbs = () => read("els('.prompt-images img').map(({alt})=>alt)");
  const choose = async (...size) => {
    await draw(...size);
    await read(
      "{const field=el('input[type=file][accept^=image]');field.files=transfer.files;field.dispatchEvent(new Event('change',{bubbles:true}))}",
    );
  };
  const paste = (extra = '') =>
    read(
      `{${extra};el('.prompt textarea').dispatchEvent(new ClipboardEvent('paste',{clipboardData:transfer,bubbles:true,cancelable:true}))}`,
    );
  const last = () =>
    read(
      "(({ id, player, occupied, ...request }) => request)(requests.findLast(({ action }) => action!=='status'))",
    );
  const heading = () => read("el('.idea-card').offsetHeight ? el('.idea-heading').innerText : ''");
  const team = () =>
    read("els('.team li').map(row=>[row.dataset.role,row.dataset.state,row.innerText])");
  const arrives = async (role) => {
    await until(`rises.${role}`, role + ' arrives');
    const [low, high, drift, end] = await read(`rises.${role}`);
    assert.ok(low < -4, `${role} starts under the ground: ${low}`);
    assert.ok(high < 0.1 && Math.abs(end) < 0.1, `${role} only rises to it: ${high} ${end}`);
    assert.ok(drift < 0.1, `${role} rises in place: ${drift}`);
  };
  await tab.playable();
  await until('!!window.stream?.tell', 'recover after the first project read fails', 3500);
  await until("!!el('.visuals')", 'one composer for every request');
  assert.deepEqual(
    await read("els('.chat-drag > button').map(button=>button.ariaLabel??button.innerText.trim())"),
    ['Add', 'Visuals', 'Move interview'],
  );
  const shine = await read(
    "(({ animationName, pointerEvents }) => [animationName, pointerEvents])(getComputedStyle(el('.visuals'), '::after'))",
  );
  assert.deepEqual(shine, ['visuals-shine', 'none']);
  assert.equal(await read("el('.prompt textarea').placeholder"), 'Ask Banana anything');
  assert.equal(await read("el('.project-heading h3')?.textContent"), 'Highland Park');
  assert.ok(await read("el('.project-heading a[download]').checkVisibility()"));
  assert.ok(
    await read(
      "els('.workers button').some(button=>button.innerText.trim()==='Try again'&&button.checkVisibility())",
    ),
    'work that stopped before this visit can be retried without looking for it',
  );
  assert.equal(await read("el('.chat-model').innerText.replace(/\\s+/g,' ')"), 'Opus 5.6 Medium');
  assert.deepEqual(
    await read(
      "els('.team-tabs button').map(tab=>[tab.innerText.replace(/\\s+/g,' '),tab.ariaSelected])",
    ),
    [
      ['Overview', 'true'],
      ['Robots 1', 'false'],
    ],
  );
  await read(`{
    const task=(id,role,state,needs)=>({id,role,name:id,goal:id,state,needs,attempt:1});
    host.old=host.stuck;
    host.stuck=[{job:'arena',task:'rules',profile:'gameplay',label:'Make an arena',reason:'It did not work when tested',done:3,total:5}];
    host.jobs=[{id:'arena',state:'blocked',tasks:[task('land','map','verified',[]),task('tub','models','verified',['land']),
      task('arch','models','verified',['tub']),task('rules','gameplay','failed',['arch']),task('score','ui','pending',['rules'])]}];
    host.game={idea:'Hop on snacks. Take the butter.',loop:'Run and jump',choices:['Four players'],
      things:[{name:'Tub',about:'Landmark',state:'ready'},{name:'Tractor',state:'live'}]};
    stream.show({data:JSON.stringify({build:'idle',jobs:[]})});
  }`);
  await until("els('.agent').length===4", 'one step for each robot of the build');
  const lines = (selector) =>
    read(`els(${JSON.stringify(selector)}).map(row=>row.innerText.replace(/\\s+/g,' ').trim())`);
  assert.deepEqual(await lines('.agent b'), ['Map', '3D Models', 'Gameplay', 'UI']);
  assert.deepEqual(await read("['value','max'].map(key=>el('.flow progress')[key])"), [3, 5]);
  assert.ok(
    await read("el('.flow .stopped').checkVisibility() && !el('.game-map').checkVisibility()"),
  );
  await tab.keep('omnibox-overview');
  await click('.agent summary');
  assert.deepEqual(await lines('.agent li span'), ['tub', 'arch']);
  await click('.game-plan > summary');
  assert.deepEqual(await lines('.idea, .branch, .things'), [
    'Hop on snacks.',
    'Loop Run and jump',
    'Decisions 1',
    'In the game 1 Tractor',
    'Built 1 Tub',
  ]);
  await click('.things button');
  assert.equal((await lines('.things')).at(-1), 'Built 1 Tub Landmark');
  assert.ok(await read("el('.overview').scrollWidth<=el('.overview').clientWidth"));
  await read(`{
    host.game={...host.game,things:Array.from({length:9},(_,i)=>({name:'Part '+(i+1),state:'ready'}))};
    stream.show({data:JSON.stringify({build:'idle',jobs:[]})});
  }`);
  await until("el('.things-more')?.innerText.trim()==='+3 more'", 'many objects start compact');
  assert.equal(await read("els('.things li').length"), 7);
  await click('.things-more');
  await until("el('.things-more')?.innerText.trim()==='Less'", 'all objects open on demand');
  assert.equal(await read("els('.things li').length"), 10);
  await read(
    "host.stuck=[];host.jobs=[];host.game=undefined;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("el('.overview').innerText.trim()==='No game yet'", 'an empty project');
  const said = "(el('.live-work > p[role=status]')?.innerText??'')";
  await read("stream.show({data:JSON.stringify({build:'active',jobs:[]})})");
  await until(`${said}==='Planning'`, 'a new build is planned');
  await read(
    "stream.show({data:JSON.stringify({build:'idle',jobs:[{id:'left',state:'blocked',tasks:[]}]})})",
  );
  await until(`${said}===''`, 'a build that left the list is not called blocked');
  await read("host.stuck=host.old;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("el('#robots-tab span').innerText==='1'", 'the stopped robot is counted');
  await read("el('#overview-tab').focus()");
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code: 'ArrowRight', key: 'ArrowRight' });
  await until("el('#robots-panel').checkVisibility()", 'arrows change the tab');
  assert.equal(await read('document.activeElement.id'), 'robots-tab');
  assert.equal(await read("el('#overview-panel').checkVisibility()"), false);
  await read(
    "host.stuck=[];host.undo='removed';stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until(
    "el('.version-zero').innerText.replace(/\\s+/g,' ')==='Latest change Undo'",
    'a removal can be undone without any objects left',
  );
  await read("host.undo=undefined;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  assert.equal(await read("el('aside .tickets').innerText.trim()"), 'To-do');
  assert.equal(await read("el('.builds, .roster, [data-do=builds], [data-kind]')"), null);

  await click('.idea-picker');
  await until("!!el('.add-menu')", 'add menu');
  assert.deepEqual(
    await read(
      "els('.add-menu button').map(row=>[row.querySelector('strong').innerText,row.disabled])",
    ),
    [
      ['Point and Prompt', false],
      ['Many', true],
      ['Suggestions', false],
      ['Attach images', true],
    ],
  );
  assert.equal(await read("document.activeElement===el('.add-menu button')"), true);
  await wait(300);
  await tab.keep('add-menu');
  await click('.add-menu button');
  await until("el('.chat-tag')?.innerText.trim()==='Point'", 'the menu starts pointing');
  assert.equal(await read("el('.add-menu')"), null);
  await click('.chat-tag');
  await until("!el('.chat-tag')", 'pointing stops');
  await click('.idea-picker');
  await click('.add-menu button:nth-child(3)');
  await until("els('.starters button').length===3", 'suggestions');
  await click('.idea-picker');
  await until("!el('.starters, .add-menu')", 'the same button closes suggestions');

  await draw(1);
  await paste();
  await wait(300);
  assert.deepEqual(await thumbs(), [], 'nothing is attached before the adapter reads images');
  await read("host.images=4;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await click('.idea-picker');
  await until("el('.add-menu button:nth-child(4)')?.disabled===false", 'images can be attached');
  await click('.idea-picker');
  await choose(1, 3000, 1500);
  await until("els('.prompt-images img').length===1", 'chosen image');
  await draw(2);
  await paste();
  await until("els('.prompt-images img').length===3", 'pasted images');
  await paste("transfer.setData('text/plain','words')");
  await wait(300);
  assert.equal((await thumbs()).length, 3, 'pasted words stay words');
  await click('.prompt-images li:nth-child(3) button');
  await until("els('.prompt-images img').length===2", 'removed');
  await wait(300);
  await tab.keep('omnibox-images');
  await read(
    `scene.postMessage({server:false,script:${JSON.stringify(`
      local crew = workspace:WaitForChild("CityRobots")
      local frames = game:GetService("RunService")
      crew.ChildAdded:Connect(function(model)
        local root = model:WaitForChild("HumanoidRootPart")
        local height = model:WaitForChild("Humanoid").HipHeight + root.Size.Y / 2
        local low, high, drift, start, began = math.huge, -math.huge, 0, nil, nil
        local watch
        watch = frames.PreRender:Connect(function()
          if not model:GetAttribute("Pose") then
            return
          end
          local at = crew:GetAttribute("Site"):PointToObjectSpace(root.Position)
          local lift = at.Y - height
          start, began = start or at, began or os.clock()
          low, high = math.min(low, lift), math.max(high, lift)
          if lift < -0.1 then
            drift = math.max(drift, ((at - start) * Vector3.new(1, 0, 1)).Magnitude)
          end
          if os.clock() - began > 1.6 or not model.Parent then
            watch:Disconnect()
            print(string.format("RISE %s %.2f %.2f %.2f %.2f", model.Name, low, high, drift, lift))
          end
        end)
      end)
    `)}})`,
  );
  await say('Copy this look');
  await until("rows()[0]==='Ready to review Copy this look'", 'sent with images');
  assert.deepEqual(await thumbs(), []);
  assert.equal(await read("els('.chat-turn:last-child .chat-images img').length"), 2);
  await read(`Promise.all(requests.at(-1).images.map(async url=>{
    const image=new Image(); image.src=url; await image.decode();
    return [url.split(',')[0],image.width,image.height];
  })).then(sizes=>{window.sizes=sizes})`);
  await until('!!window.sizes', 'decoded images');
  assert.deepEqual(await read('sizes'), [
    ['data:image/jpeg;base64', 1536, 768],
    ['data:image/jpeg;base64', 64, 64],
  ]);
  await tab.keep('omnibox-images-sent');
  assert.deepEqual(await read('Object.keys(rises)'), [], 'nobody comes before the host names him');
  await decide('Reject');
  await until("rows()[0]==='Removed Copy this look'", 'discarded');
  await choose(5);
  await until("el('#worker-list > [role=alert]')?.innerText.trim()==='Up to 4 images'", 'limit');
  assert.equal((await thumbs()).length, 4);
  await read('host.offline=true');
  await click('.visuals');
  await say('Copy this look');
  const retry = '.chat-turn:last-child .build-message button';
  await until(`!!el('${retry}')`, 'retry in the failed message');
  assert.equal(await read("el('.prompt textarea').value"), '');
  assert.deepEqual(await thumbs(), []);
  const original = await last();
  const count = await read("els('.chat-turn').length");
  await read("el('.prompt textarea').focus()");
  await send('Input.insertText', { text: 'Another idea' });
  await click(retry);
  await until("requests.filter(r=>r.message==='Copy this look').length===3", 'second failure');
  await until(`!!el('${retry}')`, 'can retry again');
  await read(`{host.offline=false;const button=el('${retry}');button.click();button.click()}`);
  await until("rows()[0]==='Ready to review Copy this look'", 'retry worked');
  assert.deepEqual(await last(), original);
  const attempts = await read("requests.filter(r=>r.message==='Copy this look').map(r=>r.id)");
  assert.equal(attempts.length, 4);
  assert.equal(new Set(attempts).size, attempts.length);
  assert.equal(await read("el('.prompt textarea').value"), 'Another idea');
  assert.equal(await read("els('.chat-turn').length"), count);
  assert.equal(await read(`!!el('${retry}')`), false);
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');
  await read(
    "transfer=new DataTransfer();transfer.items.add(new File(['no'],'broken.png',{type:'image/png'}))",
  );
  await paste();
  await until(
    "el('#worker-list > [role=alert]')?.innerText.includes('open this image')",
    'unreadable',
  );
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
  await until("el('.team li')?.dataset.role==='vfx'", 'the robot the host names');
  assert.match((await team())[0][2], /^VFX\s+Working$/, 'no invented step');
  assert.equal(
    await read("el('.team h3').innerText.replace(/\\s+/g,' ')"),
    'Make a gem that chimes 1',
    'the request it works on',
  );
  const stepColours = () =>
    read("['.team li span[data-state]','.robot-sign b'].map(at=>getComputedStyle(el(at)).color)");
  await read(
    "host.progress={step:'thinking'};stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("el('.team li').innerText.includes('Thinking')", 'a robot that thinks');
  await until("el('.robot-sign')?.dataset.found==='true'", 'a sign over the thinking robot');
  await arrives('vfx');
  await until("el('.crew-count')?.innerText==='1 robot building'", 'the count over the creator');
  assert.equal(await read("el('.robot-sign').innerText.trim()"), 'Planning effects');
  await read(
    `scene.postMessage({server:false,script:${JSON.stringify(`
      local robot = workspace.CityRobots.vfx
      local root = robot.HumanoidRootPart
      local camera = workspace.CurrentCamera
      local kind, frame = camera.CameraType, camera.CFrame
      camera.CameraType = Enum.CameraType.Scriptable
      camera.CFrame = CFrame.lookAt(robot.Head.Position + Vector3.new(9, 6, 16), robot.Head.Position)
      local sparks = false
      for _, item in workspace.RobotPaths:GetDescendants() do
        if item:IsA("ParticleEmitter") and item.Enabled then sparks = true end
      end
      print("CREW " .. robot:GetAttribute("Pose") .. " " .. tostring(sparks))
      local facing = root.CFrame.LookVector
      while not robot:FindFirstChildOfClass("Highlight") do
        facing = root.CFrame.LookVector
        task.wait()
      end
      task.wait(0.2)
      print("CREW " .. robot:GetAttribute("Pose") .. " " .. facing:Dot(root.CFrame.LookVector))
      repeat task.wait() until not robot:FindFirstChildOfClass("Highlight")
      camera.CFrame, camera.CameraType = frame, kind
    `)}})`,
  );
  await until('!!window.crew', 'the planning pose');
  assert.equal(await read('window.crew'), 'think false', 'no sparks while planning');
  await until(
    `{
      const box=el('.robot-sign').getBoundingClientRect();
      const world=document.querySelector('canvas').getBoundingClientRect();
      Math.abs(box.left+box.width/2-world.left-world.width/2)<2 &&
        box.top>world.top+100 && box.bottom<world.top+world.height/2;
    }`,
    'the sign is centered over the robot in the camera’s sights',
  );
  const thinking = await stepColours();
  assert.equal(new Set(thinking).size, 1, 'one thinking colour in the list and over the robot');
  await tab.keep('omnibox-thinking');
  await read(
    "host.progress={step:'writing',made:12,unit:'lines',since:Date.now()};stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("el('.team li').innerText.includes('Building 12 lines')", 'what is made so far');
  const writing = await stepColours();
  assert.ok(
    writing.every((colour) => !thinking.includes(colour)),
    'thinking is not the colour of work',
  );
  assert.equal(await read("el('form').dataset.interview"), 'thinking');
  assert.equal((await read('rows()'))[0], 'VFX\nWriting 12 lines');
  await until("el('.robot-sign')?.dataset.found==='true'", 'a sign over the working robot');
  assert.equal(await read("!!el('.robot-card')||!!el('.robot-steer')"), false, 'only its state');
  assert.equal(await read("el('.robot-sign').innerText.trim()"), 'Writing 12 lines');
  const point = ([x, y]) => send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  const outside = [100, 640];
  await tab.keep('omnibox-robot-state');
  await point(await middle('.robot-sign'));
  await until("el('.robot-card')?.dataset.found==='true'", 'its card under the pointer');
  await tab.keep('omnibox-robot-hover');
  assert.deepEqual(
    await read(
      "[el('.robot-card b').innerText,el('.robot-card p').innerText,el('.robot-card progress').position]",
    ),
    ['Sparkle around the gem', 'Writing 12 lines', -1],
    'its work, its step and no invented progress',
  );
  await wait(1500);
  const [pose, facing] = (await read('window.crew')).split(' ');
  assert.notEqual(pose, 'listen', 'hovering keeps the robot at work');
  assert.ok(Number(facing) > 0.999, 'opening the card preserves the robot’s heading');
  const stopped = await middle('.robot-card');
  await wait(1500);
  const later = await middle('.robot-card');
  // Its sign follows the head, which rounds to the next pixel while the robot breathes.
  assert.ok(
    later.every((at, i) => Math.abs(at - stopped[i]) <= 2),
    `the robot waits while its card is open: ${stopped} to ${later}`,
  );
  await point(outside);
  await until("!el('.robot-card')&&!!el('.robot-sign')", 'back to its state');
  assert.equal(await read("el('.prompt [aria-label=Stop]').offsetHeight>0"), true);
  await tab.keep('omnibox-working');
  await read("host.extra={rating:{version:'gem',robots:['models','vfx']}};finish()");
  await until("el('.standing-pill')?.offsetHeight>0", 'review');
  await read('delete host.extra');
  assert.equal(await read("!el('form .review-card, form .save-goal')"), true, 'not in the chat');
  await until("el('.team li')?.dataset.role==='planner'", 'the planner carries it');
  assert.match((await team())[0][2], /^Build Planner\s+Ready for review$/);
  assert.equal(
    await read("el('form').offsetHeight"),
    92,
    'a queued follow-up leaves the composer compact',
  );
  assert.deepEqual(await read('rows()'), [
    'Ready to review Make a gem that chimes',
    'Queued SFX Specialist',
  ]);
  assert.equal(await read("el('.queue-count').innerText"), '1');
  await wait(300);
  await tab.keep('omnibox-review');
  await click('.standing-pill');
  await until("!!el('.standing .rate-build')", 'rate the preview');
  await click('.standing .rate-build');
  await until("el('.rating-sheet')?.open", 'rating dialog');
  await read("el('.score-stars label:nth-child(3) input').focus()");
  await tap('ArrowRight');
  await click('.rating-sheet summary');
  await click('.rating-sheet .score-robot label:nth-child(5) input');
  await read("el('.rating-sheet textarea').focus()");
  await send('Input.insertText', { text: 'Great shape' });
  await tab.keep('creator-rating');
  await click('.score-save');
  await until("!el('.rating-sheet')&&el('.rate-build')?.innerText==='4/5'", 'rating saved');
  assert.deepEqual((await last()).robots, { models: 5 });
  assert.equal(await read('host.reviews.length'), 1);

  await decide('Accept');
  await until("controls('Undo')>0", 'approved');
  assert.equal((await last()).action, 'approve');
  await until("rows()[0]==='Accepted Make a gem that chimes'", 'accepted');
  await click('.versions .rate-build');
  await until("el('.rating-sheet textarea')?.value==='Great shape'", 'open saved rating');
  await tap('Escape');
  await until("!el('.rating-sheet')", 'dismiss without changing the build');
  await click('.versions .rate-build');
  await until("el('.rating-sheet')?.open", 'edit rating');
  await click('.rating-sheet [aria-label="Overall rating"] label:nth-child(3) input');
  await click('.score-save');
  await until(
    "!el('.rating-sheet')&&el('.versions .rate-build')?.innerText==='3/5'",
    'updated rating',
  );
  assert.equal(await read("controls('Undo')"), 1, 'one Undo');
  await read("els('.live-work button').find(button=>button.innerText.trim()==='Undo').click()");
  await until("rows()[0].startsWith('Removed')", 'undone');
  assert.deepEqual(await last(), { action: 'undo', revision: 4 });

  await say('Coin counter');
  await until("rows()[0]==='Ready to review Coin counter'", 'interface');
  assert.equal((await last()).chip, null, 'the router finds the UI agent');
  await decide('Reject');
  await until("rows()[0]==='Removed Coin counter'", 'discarded');
  assert.equal((await last()).action, 'cancel');

  // Accept on a layout starts the detailed work of the same job, which waits for a second answer.
  await say('Build a village');
  await until(
    "rows()[0]==='Map layout ready\\nVillage square (12 placeholders)\\n5 tasks after approval'",
    'layout',
  );
  await tab.keep('omnibox-layout');
  await decide('Build details');
  await until("rows()[0]==='Building Build a village'", 'the objects are being made');
  assert.equal(await read("host.units.some(({label})=>label==='Build a village')"), false);
  const { job } = await last();
  await read(
    `host.stuck=[{job:${JSON.stringify(job)},task:'map',label:'Build a village',reason:'Checks failed',done:1,total:2}];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})`,
  );
  await until(
    "rows().length===0 && !!el('.team li[data-step=stuck]')",
    'only Robots reports the interruption',
  );
  await read("host.stuck=[];detailed();stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("rows()[0]==='Ready to review Build a village'", 'second review');
  await decide('Accept');
  await until("rows()[0]==='Accepted Build a village'", 'accepted after the second review');
  assert.equal((await last()).approval, 'detail');
  await read("host.units=[];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("!el('.live-work [data-state=live]')", 'one copy of the objects at a time');

  await say('Create me a tractor');
  await until("els('.shelf [aria-pressed]').length===6", 'photos of ready-made models');
  assert.deepEqual(await read('rows()'), ['Do you like one of these?']);
  assert.equal(
    await read("el('.chat-turn:last-child .reply-message .robot').dataset.role"),
    'models',
  );
  assert.equal((await team())[0]?.[0], 'models', 'the robot that offers them waits');
  assert.deepEqual(await read("els('.idea-choices button').map(({innerText})=>innerText)"), [
    'Create from zero',
  ]);
  await until(
    "els('.shelf img').every(({complete,naturalWidth})=>complete&&naturalWidth)",
    'photos',
  );
  await wait(300);
  await tab.keep('omnibox-shelf');
  const nextModels = '.shelf [aria-label="Next models"]';
  const previousModels = '.shelf [aria-label="Previous models"]';
  const offer = await read("window.firstModel=el('.shelf img');offer(12);host.pending.id");
  await until(`el('${nextModels}')?.disabled===false`, 'more choices arrive');
  assert.ok(await read("firstModel===el('.shelf img')"), 'the first photos stay mounted');
  await click(nextModels);
  await read("window.secondPage=el('.shelf img');offer(20)");
  await until(`!el('${nextModels}').disabled`, 'more pages arrive');
  assert.ok(await read("secondPage===el('.shelf img')"), 'the page stays put');
  const settled = await read('lives');
  await wait(1100);
  assert.equal(await read('lives'), settled, 'a complete shelf uses no polling');
  await click(nextModels);
  await click(nextModels);
  await until("els('.shelf img').length===2", 'last two models');
  assert.equal(await read(`el('${nextModels}').disabled`), true);
  await click(previousModels);
  await until("els('.shelf img').length===6", 'previous six');
  await click(nextModels);
  await click('.shelf [aria-label="Old tractor"]');
  await until('!!window.placeModel', 'chosen');
  assert.deepEqual(
    await read("els('.shelf [aria-pressed]').map(item=>[item.ariaPressed,item.disabled].join())"),
    ['false,true', 'true,true'],
    'one choice',
  );
  assert.deepEqual(await read('rows()'), ['3D Models is thinking']);
  assert.equal((await team())[0]?.[0], 'models', 'the robot that offered them brings it');
  await tab.keep('omnibox-shelf-taken');
  await read('placeModel()');
  await until("!el('.shelf')", 'the photos leave with the answer');
  await until("rows()[0]==='Accepted Old tractor'", 'the model is in the world');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Old tractor',
    chip: null,
    model: '20',
    offer,
  });
  const { player } = await read("requests.findLast(({model})=>model==='20')");
  assert.ok(player?.length === 3 && player.every(Number.isFinite), JSON.stringify(player));
  assert.equal(await read("!!el('.standing')"), false, 'nothing is left to accept');
  await say('Create me a tractor');
  await until("els('.shelf [aria-pressed]').length===6", 'photos again');
  assert.equal(await read(`el('${previousModels}').disabled`), true);
  await read('host.delay=true;delete window.placeModel');
  await until('!!window.releaseShelf', 'another batch is in flight');
  await click('.shelf [aria-label="Tractor 1"]');
  await until('!!window.placeModel', 'choose from the first six without waiting');
  assert.equal((await last()).model, '1');
  await read('placeModel()');
  await until("!el('.shelf')", 'the choice closes the shelf');
  await read('releaseShelf()');
  await wait(100);
  assert.equal(await read("!!el('.shelf')"), false, 'an old batch cannot reopen the shelf');
  await say('Create me a tractor');
  await until("els('.shelf img').length===6", 'another shelf');
  await press('Create from zero');
  await until("rows()[0]==='Ready to review Create from zero'", 'built from zero');
  await decide('Reject');
  await until("rows()[0]==='Removed Create from zero'", 'discarded');

  await say('Make it harder');
  await until("els('.idea-choices button').length===2", 'question');
  assert.equal(await heading(), '');
  assert.deepEqual(await read('rows()'), ['What should be harder?'], 'the robot asks in the chat');
  assert.equal(
    (await team())[0]?.join(' ').replace(/\s+/g, ' '),
    'gameplay Gameplay Engineer Needs you',
    'the robot that asked stays for the answer',
  );
  await click('.lift');
  assert.equal(await heading(), 'What should be harder?', 'a folded chat keeps the question');
  await click('.lift');
  assert.equal(await read("el('form').dataset.interview"), 'question');
  await tab.keep('omnibox-question');
  const lavaQuestion = await read('host.pending.id');
  await press('Faster lava');
  await until("rows()[0]==='Ready to review Faster lava'", 'answered');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Faster lava',
    chip: null,
    replyTo: lavaQuestion,
  });
  await decide('Accept');
  await until("!!el('.live-work [data-state=live]')", 'the unit is in the world', 20000);
  const relabel = (label) =>
    read(
      `host.units.at(-1).label=${JSON.stringify(label)};stream.show({data:JSON.stringify({build:'idle',jobs:[]})})`,
    );
  const lava = await read('host.units.at(-1).label');
  await relabel('A lava floor that rises faster every round until nobody is left standing');
  await until("el('.versions b').scrollWidth>el('.versions b').clientWidth", 'a long name is cut');
  await tab.keep('omnibox-version');
  assert.ok(
    await read("el('.versions').scrollWidth<=el('.versions').clientWidth"),
    'a long name does not widen the versions',
  );
  await relabel(lava);
  await read(
    "host.units.unshift({...host.units.at(-1),id:'old/1',job:'old',label:'Old gate'});stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("els('.versions li').length===2", 'two versions');
  await until(
    "!el('.versions li:last-child [data-state]')",
    'an older version has no label once it is in the world',
    20000,
  );
  assert.equal(await read("!!el('.versions li:first-child [data-state=live]')"), true);
  assert.equal(await read("el('.version-zero').checkVisibility()"), false);
  assert.equal(await read("el('.project-heading h3').textContent"), 'Highland Park');
  await click('.version-fold');
  assert.ok(await read("el('.version-zero').checkVisibility()"));
  await tab.keep('omnibox-versions');
  await read("host.units.shift();stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until(`el('.versions b').innerText.trim()===${JSON.stringify(lava)}`, 'the name is back');

  await read(
    `scene.postMessage(${JSON.stringify({
      server: false,
      script: `
      local gate=workspace:WaitForChild("B1a2b3c_Gate")
      local single=workspace:WaitForChild("B1a2b3c_Post")
      local roots={gate,single}
      local previous
      game:GetService("RunService").Heartbeat:Connect(function()
        if not gate.Parent then return end
        local at={}
        for i,post in {gate:WaitForChild("Leg"),single,single,gate:WaitForChild("Top")} do
          local v=workspace.CurrentCamera:WorldToViewportPoint(post.Position)
          at[i]={v.X,v.Y}
        end
        local ground=workspace.CurrentCamera:WorldToViewportPoint(Vector3.new(-7,0,-10))
        at[3]={ground.X,ground.Y}
        local hill=RaycastParams.new()
        hill.FilterType=Enum.RaycastFilterType.Include
        hill.FilterDescendantsInstances={workspace.Terrain}
        local slope=workspace:Raycast(Vector3.new(-9,40,-11),Vector3.new(0,-60,0),hill)
        if slope then
          local v=workspace.CurrentCamera:WorldToViewportPoint(slope.Position)
          at[5]={v.X,v.Y}
        end
        local rim=workspace:FindFirstChild("PointRim")
        local marked={}
        for _,item in workspace:GetChildren() do
          if item:IsA("Highlight") then table.insert(marked,table.find(roots,item.Adornee) or 0) end
        end
        table.sort(marked)
        local data=game.HttpService:JSONEncode({at=at,marked=table.concat(marked,","),spot=workspace:FindFirstChild("PointBeacon")~=nil,slope=slope and slope.Normal.Y,rim=rim and (rim.Color.G<0.5 and "red" or "white")})
        if previous~=data then print("AIM "..data) previous=data end
      end)`,
    })})`,
  );
  await until('window.aim?.at?.length===4', 'project the gate', 5000);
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
  await click('.idea-picker');
  await click('.add-menu button');
  assert.ok(await read("el('.chat-history')?.offsetHeight>0"), 'pointing keeps the chat open');
  await pick(2, 'red');
  await until(
    "el('#worker-list > [role=alert]')?.innerText.includes('Banana didn’t build this')",
    'refused',
  );
  await read("host.spots=true;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await click('.chat-tag');
  await until("!el('.chat-tag')", 'pointing ends');
  await wait(300);
  const named = () => read("el('.point-head span')?.innerText.trim() ?? null");
  const carded = (name, what) =>
    until(
      `el('.point-card[data-found] .point-head span')?.innerText.trim()===${JSON.stringify(name)}`,
      what,
    );
  const written = () => read("el('.point-card input').value");
  const dismiss = async () => {
    await click('.point-head button');
    await until("!el('.point-card')&&!aim.spot", 'the card and its beam go away');
  };
  const pressEscape = async () => {
    for (const type of ['keyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', { type, code: 'Escape', key: 'Escape' });
  };
  await read("el('.prompt textarea').value='a draft of its own'");
  await click('.idea-picker');
  await click('.add-menu button');
  await pick(2, 'white');
  await carded('At Baseplate', 'the clicked thing is named');
  await until('aim.spot', 'a beam stands at the place', 5000);
  assert.ok(await read("document.activeElement===el('.point-card input')"), 'ready to type');
  assert.equal(await written(), '');
  assert.equal(await read("el('.prompt textarea').value"), 'a draft of its own');
  await read(
    "els('.point-ideas button').find(button=>button.innerText.trim()==='Raise a hill').click()",
  );
  assert.equal(await written(), 'Raise a hill', 'a suggestion fills the input');
  assert.equal(await read("el('.prompt textarea').value"), 'a draft of its own');
  const covered = await read(
    "{const a=el('.point-card').getBoundingClientRect(),b=el('form').getBoundingClientRect();[a.left>=0&&a.right<=innerWidth&&a.top>=0,a.bottom<=b.top||a.right<=b.left||a.left>=b.right]}",
  );
  assert.deepEqual(covered, [true, true], 'inside the window and clear of the composer');
  await tab.keep('omnibox-ground');
  await pressEscape();
  await until("!el('.point-card')&&!aim.spot", 'Escape closes the card');
  await click('.idea-picker');
  await click('.add-menu button');
  await pick(2, 'white');
  await carded('At Baseplate', 'pointed again');
  await dismiss();
  const terrain = (script) =>
    read(`scene.postMessage(${JSON.stringify({ server: true, script })})`);
  await terrain(
    'workspace.Terrain:FillBlock(CFrame.new(-9,0,-16)*CFrame.Angles(math.rad(42),0,0),Vector3.new(12,12,12),Enum.Material.Grass)',
  );
  await until('aim.slope>0.55&&aim.slope<0.83', 'a hillside', 10000);
  await click('.idea-picker');
  await click('.add-menu button');
  await pick(4, 'white');
  await carded('At Terrain', 'the hillside is picked');
  await tab.keep('omnibox-hillside');
  await dismiss();
  await terrain('workspace.Terrain:Clear()');
  await until('aim.slope===undefined', 'the hill is gone', 10000);
  await click('.idea-picker');
  await click('.add-menu button');
  await pick(2, 'white');
  await carded('At Baseplate', 'the ground is picked again');
  const note = async (text) => {
    await read("el('.point-card input').select()");
    await send('Input.insertText', { text });
    await click('.point-row button');
  };
  await note('Put trees here');
  await until("!el('.point-card')&&!aim.spot", 'sent, and the card goes away');
  assert.equal(await read("el('.prompt textarea').value"), 'a draft of its own');
  await read("el('.prompt textarea').value=''");
  await until("rows()[0]==='Ready to review Put trees here'", 'built there');
  const { spot, ...trees } = await last();
  assert.deepEqual(trees, { action: 'omnibox', message: 'Put trees here', chip: null });
  assert.ok(Math.hypot(spot[0] + 7, spot[1], spot[2] + 10) < 0.5, spot.join());
  assert.equal(
    await read("el('.chat-turn:last-child .chat-target').innerText.trim()"),
    'At Baseplate',
  );
  assert.ok(await read("els('.chat-turn').some(row=>row.offsetHeight>0)"), 'the chat stays');
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await click('.idea-picker');
  await click('.add-menu button');
  await pick(1, 'white');
  await carded('At Post', 'picked');
  assert.equal(await read("el('form [role=alert]')"), null);
  assert.equal(await named(), 'At Post');
  await tab.keep('omnibox-target');
  await read("el('.point-card input').focus()");
  await send('Input.insertText', { text: 'Paint this blue' });
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code: 'Enter', key: 'Enter', text: '\r' });
  await until("rows()[0]==='Ready to review Paint this blue'", 'painted');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Paint this blue',
    chip: null,
    target: 'Workspace/B1a2b3c_Post',
  });
  assert.equal(await read("el('.chat-turn:last-child .chat-target').innerText.trim()"), 'At Post');
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await click('.idea-picker');
  await click('.add-menu button');
  await pick(0, 'white');
  await carded('At Gate', 'pointed at a model part');
  await read("el('.point-card input').focus()");
  await send('Input.insertText', { text: 'Delete it' });
  await click('.point-row button');
  await until(
    "rows()[0]==='Which part of the selected object should be removed, and which parts should stay?'",
    'asked about the object',
  );
  assert.equal((await last()).target, 'Workspace/B1a2b3c_Gate');
  await until(
    `{
      const history = el('.chat-history').getBoundingClientRect();
      const turn = el('.chat-turn:last-child').getBoundingClientRect();
      !el('.point-card') && !el('.idea-card').offsetHeight &&
        el('.lift').getBoundingClientRect().bottom <= history.top &&
        turn.top >= history.top - 1 && turn.bottom <= history.bottom + 1
    }`,
    'the whole exchange moves from the pointer into chat',
  );
  const gateQuestion = await read('host.pending.id');
  assert.equal(await read("els('.reply-message[data-asking]').length"), 1);
  await click('.lift');
  await until(
    "el('.idea-card .question-author .robot')?.dataset.role==='models'",
    'modeler portrait',
  );
  assert.match(await read("el('.idea-card .question-author').innerText"), /3D Agent/);
  await click('.lift');
  await click('.visuals');
  await say('This gate');

  await until("rows()[0]==='Ready to review This gate'", 'answered about the model');
  assert.equal((await last()).target, 'Workspace/B1a2b3c_Gate');
  assert.equal((await last()).chip, 'visuals');
  assert.equal((await last()).replyTo, gateQuestion);
  assert.equal(await read("els('.reply-message[data-asking]').length"), 0);
  assert.equal(await named(), null);
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  const objects = () => read("els('.prompt-objects button').map(item=>item.innerText.trim())");
  const marked = (which) => until(`aim.marked===${JSON.stringify(which)}`, 'marked ' + which, 5000);
  await marked('');
  await read("host.targets=2;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await click('.idea-picker');
  await until("el('.add-menu button:nth-child(2)')?.disabled===false", 'many can be picked');
  await click('.add-menu button:nth-child(2)');
  await until("el('.chat-tag')?.innerText.trim()==='Many'", 'picking many');
  await pick(0, 'white');
  await until("els('.prompt-objects button').length===1", 'first object');
  await pick(2, 'red');
  await until("!!el('#worker-list > [role=alert]')", 'refused while picking many');
  await pick(1, 'white');
  await until("els('.prompt-objects button').length===2", 'second object');
  assert.deepEqual(await objects(), ['Gate', 'Post']);
  await marked('1,2');
  await wait(300);
  await tab.keep('omnibox-many');
  await pick(3, 'white');
  await until("els('.prompt-objects button').length===1", 'another piece of it lets go');
  await marked('2');
  await pick(0, 'white');
  await until("els('.prompt-objects button').length===2", 'picked again');
  await click('.prompt-objects button');
  await until("els('.prompt-objects button').length===1", 'removed from the list');
  await pick(0, 'white');
  await until("els('.prompt-objects button').length===0", 'none left');
  const clicks = [];
  for (const index of [1, 0]) {
    const [x, y] = await read(`aim.at[${index}]`);
    for (const type of ['mousePressed', 'mouseReleased'])
      clicks.push({ type, x: x + bounds.left, y: y + bounds.top, button: 'left', clickCount: 1 });
  }
  await Promise.all(clicks.map((event) => send('Input.dispatchMouseEvent', event)));
  await until("els('.prompt-objects button').length===2", 'two quick clicks pick both');
  await click('.chat-tag');
  await until("!el('.chat-tag')", 'picking ends');
  assert.deepEqual(await objects(), ['Post', 'Gate'], 'the objects stay');
  await read('host.refuse=true');
  await say('Make these older');
  await until(
    "el('#worker-list > [role=alert]')?.innerText.includes('Accept or reject the waiting change first')",
    'refused by the host',
  );
  assert.deepEqual(await objects(), []);
  await read('host.refuse=false');
  await click(retry);
  await until("rows()[0]==='Ready to review Make these older'", 'changed together');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Make these older',
    chip: null,
    targets: ['Workspace/B1a2b3c_Post', 'Workspace/B1a2b3c_Gate'],
  });
  assert.equal(
    await read("el('.chat-turn:last-child .chat-target').innerText.trim()"),
    'At Post, Gate',
  );
  assert.deepEqual(await objects(), []);
  await marked('');
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await say('Paint the post red');
  await until("els('.idea-choices button').length===2", 'candidates');
  assert.equal(await heading(), 'Which one?');
  const answer = "els('.idea-choices .answer').length";
  assert.equal(await read(answer), 2, 'every answer to a question looks the same');
  const asked = await read('requests.at(-1).id');
  await until("el('.chat-tag')?.innerText.trim()==='Point'", 'pointing starts by itself');
  await pick(0, 'white');
  await until("rows()[0]?.startsWith('Ready to review')", 'pointed');
  assert.deepEqual(await read('requests.at(-1)'), {
    action: 'omnibox',
    id: asked,
    message: 'Gate',
    chip: null,
    target: 'Workspace/B1a2b3c_Gate',
  });
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');

  await say('Play a chime');
  await until("rows()[0]==='Queued SFX Specialist'", 'queued');
  assert.equal(await heading(), '', 'the queue stays in history and To-do');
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
  await until("rows()[0]==='Collect gems before the lava rises.'", 'brief');
  assert.equal(await read("!!el('.design-link')"), true);
  assert.equal(await read("el('.prompt textarea').offsetHeight>0"), true, 'the composer stays');
  assert.equal((await team())[0]?.[0], 'interviewer', 'his plan waits for the creator');
  await press('Build it');
  await until("rows()[0]==='Ready to review Build it'", 'the plan is built');
  assert.deepEqual(await last(), { action: 'omnibox', message: 'Build it', chip: null });
  await until("!el('.team li[data-role=interviewer]')", 'handed over');
  await decide('Reject');
  await until("rows()[0]==='Removed Build it'", 'discarded');
  await click('.idea-picker');
  await click('.add-menu button:nth-child(3)');
  await until("els('.starters button').length===3", 'ideas for the game that exists');
  await click('.starters button');
  await until("!el('.starters') && !el('.go').disabled", 'unsent suggestion');
  assert.match(await read("el('.prompt textarea').value"), /second time in the air/);
  assert.equal(await read("el('.idea-picker').offsetWidth>0"), true, 'the menu stays with a draft');

  await click('.visuals');
  await say('Break it');
  await until(
    "el('#worker-list > [role=alert]')?.textContent.includes('It did not work when tested')",
    'the failure goes to Robots',
  );
  assert.equal(await read("el('.prompt textarea').value"), '');
  assert.equal(await read("el('form [role=alert]')"), null);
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
  await wait(500);
  await read("host.reviews=[];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("!el('.team li')", 'nothing left to review');

  await click('.worker-toggle');
  await until("el('.worker-toggle').ariaExpanded==='true'", 'open robots');
  assert.deepEqual(await team(), [], 'only working robots are listed');
  assert.equal(await read("el('.interviewer').offsetHeight"), 0);
  await wait(300);
  await tab.keep('omnibox-robots');
  await click('.worker-toggle');

  const report = (state, task, attempt = 1) =>
    read(`{
      host.jobs=[{id:'route',state:${JSON.stringify(state)},tasks:[
        {id:'gate',role:'models',goal:'Build a gate',state:${JSON.stringify(task)},attempt:${attempt}}]}];
      stream.show({data:JSON.stringify({build:'active',jobs:host.jobs.map((job,sequence)=>({...job,sequence}))})});
    }`);
  const standsBeside = async () => {
    for (let i = 0; i < 40; i++) {
      await read(
        `scene.postMessage({server:false,script:${JSON.stringify(`
        local at = workspace.CityRobots.planner.HumanoidRootPart.Position
        print("CREW " .. at.X .. " " .. at.Z)
      `)}})`,
      );
      await wait(250);
      const [x, z] = (await read('window.crew')).split(' ').map(Number);
      if (Math.abs(x) > 9.5 && Math.abs(x) < 12.5 && z > -32 && z < -28) return;
    }
    assert.fail(
      'the robot stands clear of its work and the creator: ' + (await read('window.crew')),
    );
  };
  const roams = async (role) => {
    await read(
      `scene.postMessage({server:false,script:${JSON.stringify(`
        local robot = workspace.CityRobots.${role}
        local root = robot.HumanoidRootPart
        local start, far, poses, seen, litter = root.Position, 0, {}, {}, 0
        local began = os.clock()
        while os.clock() - began < 18 do
          far = math.max(far, ((root.Position - start) * Vector3.new(1, 0, 1)).Magnitude)
          local pose = robot:GetAttribute("Pose")
          if pose and not seen[pose] then
            seen[pose] = true
            table.insert(poses, pose)
          end
          for _, part in workspace.RobotPaths:GetDescendants() do
            if part:IsA("BasePart") and part.Transparency < 1 and pose ~= "carry" then
              litter += 1
            end
          end
          task.wait(0.1)
        end
        print("CREW " .. string.format("%.1f %d ", far, litter) .. table.concat(poses, ","))
      `)}})`,
    );
    await wait(18500);
    await until("window.crew?.includes(',')", 'where it walked');
    const [far, litter, poses] = (await read('window.crew')).split(' ');
    return { far: Number(far), litter, poses: poses.split(',') };
  };
  const alone = async (expected) => {
    for (let i = 0; i < 40; i++) {
      await read(
        `scene.postMessage({server:false,script:${JSON.stringify(`
        local robot = workspace.CityRobots.vfx
        print("CREW " .. #workspace.RobotPaths:GetChildren() .. " " .. tostring(robot:FindFirstChildOfClass("Highlight") ~= nil))
      `)}})`,
      );
      await wait(250);
      if ((await read('window.crew')) === expected) return;
    }
    assert.equal(await read('window.crew'), expected, 'its things and outline');
  };
  const scene = async (expected) => {
    for (let i = 0; i < 80; i++) {
      await read(
        `scene.postMessage({server:false,script:${JSON.stringify(`
        local list = {}
        for _, model in workspace.CityRobots:GetChildren() do
          table.insert(list, model.Name .. " " .. tostring(model:GetAttribute("Step"))
            .. " " .. tostring(model:GetAttribute("Attempt")) .. " " .. tostring(model:GetAttribute("Pose") ~= nil))
        end
        table.sort(list)
        print("CREW " .. (list[1] and table.concat(list, ",") or "none"))
      `)}})`,
      );
      await wait(250);
      if ((await read('window.crew')) === expected) return;
    }
    assert.equal(await read('window.crew'), expected);
  };
  await scene('none');
  await report('running', 'pending', 0);
  await wait(500);
  assert.match((await team())[0]?.[2] ?? '', /Up next/, 'a robot with a job waits in the world');
  await scene('models queue 1 true');
  await read("host.modelProgress={step:'writing'}");
  await report('running', 'running');
  await scene('models work 1 true');
  const walked = await roams('models');
  assert.ok(walked.far > 5, `the robot walks the world: ${walked.far}`);
  assert.ok(walked.poses.includes('point'), `it points at things: ${walked.poses}`);
  assert.ok(walked.poses.includes('lift'), `it mimics its trade: ${walked.poses}`);
  assert.equal(walked.litter, '0', 'it leaves nothing on the ground');
  await tab.keep('omnibox-roam');
  await read('delete host.modelProgress');
  await report('running', 'verified');
  await scene('models check 1 true');
  await until("el('.robot-sign')?.innerText.trim()==='Part finished'", 'waiting for other work');
  assert.equal(
    await read("getComputedStyle(el('.team span[data-state=check]')).color"),
    await read("getComputedStyle(el('.robot-sign b')).color"),
    'a finished part has one color in the list and over the robot',
  );
  await read(
    `scene.postMessage({server:false,script:${JSON.stringify(`
      local robot = workspace.CityRobots.models
      local root = robot.HumanoidRootPart
      local start = root.Position
      task.wait(1)
      print("CREW " .. robot:GetAttribute("Pose") .. " " .. (root.Position - start).Magnitude)
    `)}})`,
  );
  await until("window.crew.startsWith('rest ')", 'relaxed after finishing its part');
  assert.ok(
    Number((await read('window.crew')).split(' ')[1]) < 0.1,
    'the finished robot stays put',
  );
  const colours = new Set();
  const colour = () => paint('.team li[data-role=models] span[data-state]', 'color');
  for (const [task, attempt, step, label] of [
    ['running', 1, 'work', 'Working'],
    ['running', 2, 'work', 'Repairing'],
    ['waiting', 2, 'asks', 'Needs you'],
    ['running', 3, 'work', 'Repairing'],
  ]) {
    await report('running', task, attempt);
    await until(
      `el('.team li[data-role=models] span[data-state]')?.innerText.trim().startsWith(${JSON.stringify(label)})`,
      label,
    );
    colours.add(await colour());
    assert.equal(await read("el('#robots-tab span').innerText"), '1');
    await scene(`models ${step} ${attempt} true`);
  }
  await wait(2500);
  await tab.keep('omnibox-route');
  await read(`{
    const crew=[['models','running',1],['animation','running',2],['sfx','waiting',1],['vfx','verified',1],['map','running',1]];
    host.jobs=crew.map(([role,state,attempt],i)=>({id:'team-'+i,state:state==='verified'?'review':'running',
      tasks:[{id:'task',role,goal:'Build part '+i+' of a long request'.repeat(15),name:'Bot back wall',state,attempt},
        ...(i?[]:[{id:'next',role,goal:'Later',state:'verified',attempt:1}])]}));
    stream.show({data:JSON.stringify({build:'active',jobs:host.jobs.map((job,sequence)=>({...job,sequence}))})});
  }`);
  await until("els('.team span[data-state]').length===5", 'five robots at once');
  await until("els('.robot-sign[data-found=true]').length===4", 'a sign over each robot');
  assert.equal(await read("!!el('.robot-card')"), false, 'no card that nobody asked for');
  await click('.robot-sign[data-role=models]');
  await until("el('.robot-card')?.dataset.found==='true'", 'a card over the first robot');
  const centred = (what) =>
    until(
      `(()=>{
        const card=el('.robot-card'),box=card.getBoundingClientRect(),bar=el('.game-actions').getBoundingClientRect();
        const [x,left,right]=['--x','--left','--right'].map(side=>parseFloat(card.style.getPropertyValue(side)));
        const inside=Math.max(left+box.width/2,Math.min(x,right-box.width/2));
        return Math.abs(box.left+box.width/2-inside)<1&&
          !(box.left<bar.right&&box.right>bar.left&&box.top<bar.bottom&&box.bottom>bar.top);
      })()`,
      what,
    );
  await centred('a card centred on its robot, or stopped at the edge');
  await read(`{
    const box=el('.robot-card').getBoundingClientRect(),bar=el('.game-actions');
    bar.style.cssText='right:auto;left:'+(box.left+box.width/2+20)+'px;top:'+(box.top+20)+'px';
  }`);
  await wait(500);
  await centred('clear of the toolbar and still centred');
  await tab.keep('omnibox-card-toolbar');
  assert.deepEqual(
    await read(`{
      const card=el('.robot-card'),bar=el('.game-actions');
      [300,600,900].filter(y=>{
        const stand=()=>document.dispatchEvent(new CustomEvent('banana-spot',{detail:{role:'models',spot:{x:900,y,height:90,left:288,right:innerWidth}}}));
        bar.style.cssText='';
        stand();
        const from=card.getBoundingClientRect();
        bar.style.cssText='right:auto;left:'+(from.left+20)+'px;top:'+(from.top+60)+'px';
        stand();
        const box=card.getBoundingClientRect(),tools=bar.getBoundingClientRect();
        return box.top<tools.bottom&&box.bottom>tools.top;
      });
    }`),
    [],
    'the card leaves the toolbar free at any height of its robot',
  );
  await read("el('.game-actions').style.cssText=''");
  assert.deepEqual(
    await read(`{
      const card=el('.robot-card'),copy=card.cloneNode(true),style=card.style;
      const [left,right]=['--left','--right'].map(side=>parseFloat(style.getPropertyValue(side)));
      card.after(copy);
      const reach=[left+30,(left+right)/2,right-30].map(x=>{
        copy.style.setProperty('--x',x+'px');
        const box=copy.getBoundingClientRect(),panel=copy.querySelector('.robot-panel');
        const tail=parseFloat(getComputedStyle(panel,'::after').left)+panel.clientLeft+7;
        return [box.left>=left-1&&box.right<=right+1,Math.round(panel.getBoundingClientRect().left+tail-x)];
      });
      copy.remove();
      reach;
    }`),
    [
      [true, 0],
      [true, 0],
      [true, 0],
    ],
    'the tail reaches the robot, also at both edges',
  );
  await until("el('.crew-count')?.dataset.found==='true'", 'a count over the creator');
  assert.deepEqual(
    await read(`{
      const card=el('.robot-card'),bar=card.querySelector('progress'),title=card.querySelector('b');
      [title.innerText,card.querySelector('p').innerText.replace(/\\s+/g,' '),bar.value,bar.max,
        title.offsetHeight<24,el('.crew-count').innerText];
    }`),
    ['Bot back wall', 'Getting started', 1, 2, true, '3 robots building'],
  );
  await wait(2500);
  assert.deepEqual(
    await read(`{
      const signs=els('.robot-sign'),boxes=[...signs,el('.robot-card'),el('.crew-count')].map(sign=>sign.getBoundingClientRect());
      const crossed=boxes.filter((a,i)=>boxes.some((b,j)=>j>i&&a.left<b.right&&a.right>b.left&&a.top<b.bottom&&a.bottom>b.top));
      [signs.map(sign=>sign.innerText.trim()).filter(Boolean).join(),els('.robot-sign progress').length,crossed.length,
        [signs[0],el('.robot-panel')].map(at=>getComputedStyle(at).backgroundColor).join()];
    }`),
    ['Repairing,Needs you,Getting started', 2, 0, 'rgb(44, 47, 54),rgb(44, 47, 54)'],
    'solid signs with the step and a bar, none over another',
  );
  await tab.keep('omnibox-team');
  const outlined = async (expected) => {
    for (let i = 0; i < 40; i++) {
      await read(
        `scene.postMessage({server:false,script:${JSON.stringify(`
        local list = {}
        for _, model in workspace.CityRobots:GetChildren() do
          if model:FindFirstChildOfClass("Highlight") then table.insert(list, model.Name) end
        end
        print("CREW " .. (list[1] and table.concat(list, ",") or "none"))
      `)}})`,
      );
      await wait(250);
      if ((await read('window.crew')) === expected) return;
    }
    assert.equal(await read('window.crew'), expected, 'the outlined robot');
  };
  await outlined('models');
  await click('.robot-sign[data-role=map]');
  await until("el('.robot-card').dataset.role==='map'", 'another robot opens its card');
  await outlined('map');
  await click('.robot-ask');
  const chat = '.robot-chat textarea';
  await until("document.activeElement===el('.robot-chat textarea')", 'ready to ask');
  await point(outside);
  await send('Input.insertText', { text: 'Which wall?' });
  await read('host.chatOffline=true');
  await click('.robot-send');
  await until("!!el('.robot-chat [role=alert]')", 'message failed');
  assert.equal(await read("el('.robot-chat textarea').value"), 'Which wall?');
  await read('host.chatOffline=false');
  await click('.robot-send');
  await until("!!el('.robot-answer')", 'the robot answered');
  assert.deepEqual(
    await read(
      "requests.filter(r=>r.action==='robot'&&r.message).map(r=>[r.job,r.task,r.message])",
    ),
    Array(2).fill(['team-4', 'task', 'Which wall?']),
  );
  assert.equal(await read("requests.some(r=>r.action==='correct')"), false);
  await click('.team li[data-role=models] button');
  await until(
    "el('.robot-chat')?.dataset.role==='models'&&!el('.robot-answer')",
    'separate conversations',
  );
  await click('.team li[data-role=map] button');
  await until("!!el('.robot-answer')", 'previous exchange');
  await click('.robot-edit');
  await until(
    "el('.robot-chat textarea').value.startsWith('Build part 4')",
    'edit the actual prompt',
  );
  await send('Input.insertText', { text: 'Make it gold' });
  await click('.robot-send');
  await until("requests.some(r=>r.action==='correct')", 'edit sent');
  assert.deepEqual(await read("requests.findLast(r=>r.action==='correct')"), {
    action: 'correct',
    job: 'team-4',
    task: 'task',
    goal: 'Make it gold',
  });
  await read(
    `el('${chat}').dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}))`,
  );
  await until("!el('.robot-chat')&&els('.robot-sign').length===4", 'folded');
  assert.equal(await read("document.activeElement.closest('li')?.dataset.role"), 'map');
  await outlined('none');
  assert.deepEqual(
    await read(`[
      els('.team span[data-state]').map(state=>state.dataset.state).sort().join(),
      new Set(els('.team b').map(part=>part.getBoundingClientRect().left)).size,
      new Set(els('.team span[data-state]').map(part=>part.getBoundingClientRect().left)).size,
      new Set(els('.team li').map(row=>row.querySelector('span[data-state]').getBoundingClientRect().top-row.getBoundingClientRect().top)).size,
      el('#robots-tab span').innerText,
      el('.team li[data-role=models]').innerText.replace(/\\s+/g,' '),
      els('.team h3').length,
      el('.project').getBoundingClientRect().top-el('.workers').getBoundingClientRect().bottom<=9,
      el('.live-work > p').offsetHeight,
    ]`),
    ['asks,repair,review,work,work', 1, 1, 1, '5', 'Bot back wall Working 3D Models', 0, true, 1],
    'equal rows, no invented request and a panel down to the tools',
  );
  assert.deepEqual(
    await read(`{
      const list=el('.team');
      [els('.team li').every(row=>row.offsetWidth<=list.parentElement.clientWidth),
        els('.team li').some(row=>row.innerText.includes('long request')),els('.team b').every(name=>name.scrollWidth<=name.clientWidth)];
    }`),
    [true, false, true],
    'names fit and no goal fills a row',
  );
  const pictured = () =>
    read(
      "[...el('.robot-preview').querySelectorAll('small,b')].map(part=>part.innerText).concat(els('.robot-preview img').length)",
    );
  assert.equal(await read("!!el('.robot-preview')"), false, 'no preview without a draft');
  await read(
    "host.drafts=[{job:'team-4'}];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("!!el('.robot-preview')", 'a draft shows the map preview');
  const planned = await pictured();
  assert.equal(planned[0], 'Map preview');
  assert.equal(planned[2], 0, 'no picture before a real one');
  await read(
    "host.drafts=[{job:'team-4',photos:[{url:'/first-game.png',width:152,height:85}]}];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("els('.robot-preview img').length===1", 'a real photo appears');
  assert.equal(await read("el('.robot-preview').innerText.trim()"), '');
  await point(await middle('.robot-preview img'));
  await until("!!el('.robot-card .robot-photos img')&&!!el('.robot-ask')", 'photo and controls');
  await point(await middle('.robot-ask'));
  await wait(700);
  assert.ok(await read("!!el('.robot-ask:hover')"), 'the chat leaves the controls reachable');
  await point(outside);
  await until("!!el('.robot-preview img')", 'only the picture remains');
  await read("host.drafts=undefined;stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("!el('.robot-preview')", 'the preview leaves with the draft');
  const kicks = () =>
    read("requests.filter(({action})=>action==='cancel').map(({job})=>job).join()");
  const before = await kicks();
  const kick = "els('.robot-steer button').find(button=>button.innerText==='Kick').click()";
  await click('.robot-sign[data-role=map]');
  await until("el('.robot-card')?.dataset.role==='map'", 'the card of the map robot');
  await read(kick);
  await until("!el('.team li[data-role=map]')", 'a kicked robot goes home');
  await click('.robot-sign[data-role=models]');
  await until("el('.robot-card')?.dataset.role==='models'", 'the card of a team');
  await tab.keep('omnibox-steer');
  await read(kick);
  await until("!!el('.robot-steer .danger')", 'finished pieces are at stake');
  assert.equal(await kicks(), [before, 'team-4'].filter(Boolean).join(), 'nothing is lost yet');
  await click('.robot-steer button');
  await until("!!el('.robot-ask')", 'kept');
  await report('review', 'verified', 3);
  await until(
    "el('.team li[data-role=models] span[data-state]')?.innerText==='Ready for review'",
    'a finished robot waits for the creator',
  );
  colours.add(await colour());
  assert.deepEqual(
    [...colours],
    ['201,204,210', '225,188,41', '255,159,67', '108,197,150'],
    'grey work, saffron repair, orange question and green review',
  );
  await scene('models review 3 true');

  await report('accepted', 'verified', 3);
  await until("!el('.team li')", 'an accepted robot leaves the list');
  await scene('models done 3 true');
  await scene('none');

  const retries = () =>
    read("requests.filter(({action})=>action==='retry').map(({job})=>job).join()");
  const again = "els('.team button').find(button=>button.innerText.trim()==='Try again')";
  await read(`{
    host.jobs=[{id:'castle',state:'blocked',tasks:[
      ...[1,2,3].map(n=>({id:'wall-'+n,role:'models',goal:'Wall '+n,state:'verified',attempt:1})),
      {id:'glow',role:'vfx',goal:'Glow',name:'Torch glow',state:'failed',attempt:3},
      {id:'horn',role:'sfx',goal:'Horn',state:'pending',attempt:0}]}];
    host.stuck=[{job:'castle',task:'glow',label:'Build a castle with torches',reason:'Too many pieces',done:3,total:5}];
    stream.show({data:JSON.stringify({build:'idle',jobs:host.jobs.map(job=>({...job,sequence:9}))})});
  }`);
  await until("!!el('.team li[data-step=stuck]')", 'a stopped build has a row');
  await wait(4500);
  assert.deepEqual(
    await read(`{
      const row=el('.team li[data-step=stuck]');
      [row.dataset.role,row.querySelector('b').innerText,row.querySelector('[data-state]').innerText,
        row.querySelector('[data-state]').title,row.querySelectorAll('button').length,row.offsetHeight<=90,
        row.innerText.includes('castle'),row.scrollWidth<=row.clientWidth,el('.live-work > p').offsetHeight>1]
    }`),
    ['vfx', 'VFX', '3/5 Too many pieces', 'Too many pieces', 2, true, false, true, false],
    'the robot that failed says why',
  );
  assert.equal(await retries(), '', 'nothing runs before a click');
  await read(`{
    host.stuck[0].profile='gameplay';
    stream.show({data:JSON.stringify({build:'idle',jobs:host.jobs.map(job=>({...job,sequence:9}))})});
  }`);
  await until(
    "el('.team li[data-step=stuck] b').innerText==='Gameplay'",
    'the specialist that failed',
  );
  assert.deepEqual(
    await read(`els('.team li[data-step=stuck] button').map(button=>{
      const {left,top,width,height}=button.getBoundingClientRect();
      const at=document.elementFromPoint(left+width/2,top+height/2);
      return [button.innerText.trim(),at===button,button.scrollWidth<=button.clientWidth];
    })`),
    [
      ['Try again', true, true],
      ['Discard', true, true],
    ],
    'each button can be read and clicked',
  );
  await tab.keep('omnibox-stuck');

  await read('host.gone=true');
  await read(`${again}.click()`);
  await until(
    "el('#worker-list > [role=alert]')?.textContent==='Out of date'",
    'a build that already moved on',
  );
  assert.deepEqual(await read('rows()'), ['Out of date']);
  assert.equal(await retries(), 'castle');
  await read("host.gone=false;requests.length=0;els('.prompt textarea')[0].value=''");

  await until(`!${again}.disabled`, 'ready again');
  await read(`{const button=${again};button.click();button.click()}`);
  await until("typeof window.finishRetry==='function'", 'the build continues');
  await until("!el('.team li[data-step=stuck]')&&!!el('.team li[data-role=vfx]')", 'working again');
  assert.equal(await retries(), 'castle', 'one run for two clicks');
  await read("{const done=finishRetry;delete window.finishRetry;done('Took too long')}");
  await until(
    "el('.team li[data-step=stuck] [data-state]')?.innerText==='3/5 Took too long'",
    'the row says why it stopped again',
  );
  await wait(4500);
  assert.equal(await retries(), 'castle', 'a failure does not start another run');
  await read(`${again}.click()`);
  await until("typeof window.finishRetry==='function'", 'the build continues again');
  await read('host.jobs=[];finishRetry()');
  await until(
    "!!el('.standing')&&!el('.team li[data-step=stuck]')",
    'a finished build waits for review',
  );
  await decide('Reject');
  await until("!host.reviews.some(({job})=>job==='castle')&&!el('.standing')", 'rejected');
  await read(`{
    requests.length=0;
    host.stuck=[{job:'drop-me',task:'glow',label:'Drop stuck build',reason:'Timed out',done:1,total:3}];
    stream.show({data:JSON.stringify({build:'idle',jobs:[{id:'drop-me',state:'blocked',sequence:10,tasks:[]}]})});
  }`);
  await until("!!el('.team li[data-step=stuck]')", 'stuck row appears for discard');
  await read("els('.team button').find(button=>button.innerText.trim()==='Discard').click()");
  await until(
    "requests.some(({action,job})=>action==='cancel'&&job==='drop-me')",
    'discard cancels the stuck job',
  );
  await read(`{
    host.stuck=[];
    stream.show({data:JSON.stringify({build:'idle',jobs:[]})});
  }`);
  await until("!el('.team li[data-step=stuck]')", 'discarded row leaves the list');
  await scene('none');

  await read(`{
    host.reviews=[{job:'shared',label:'Lay the land',approval:'shared',center:[0,0,-30],size:[16,6]}];
    host.jobs=[{id:'shared',state:'review',tasks:['map','models'].map(role=>(
      {id:role,role,goal:'Lay the land',state:'verified',attempt:1}))}];
    stream.show({data:JSON.stringify({build:'idle',jobs:host.jobs.map((job,sequence)=>({...job,sequence}))})});
  }`);
  await scene('map review 1 true,models review 1 true');
  await wait(6000);
  await read(
    `scene.postMessage({server:false,script:${JSON.stringify(`
      local crew = workspace.CityRobots
      local apart = crew.map.HumanoidRootPart.Position - crew.models.HumanoidRootPart.Position
      print("CREW " .. (apart * Vector3.new(1, 0, 1)).Magnitude)
    `)}})`,
  );
  await wait(500);
  const apart = Number(await read('window.crew'));
  assert.ok(apart > 5.5, `robots that share a review stand apart: ${apart}`);
  await read(`{
    host.reviews=[];host.jobs=[];
    stream.show({data:JSON.stringify({build:'idle',jobs:[]})});
  }`);
  await scene('none');

  await read(`
    window.works=[];
    document.addEventListener('banana-work',({detail})=>works.push(detail.reviews.length));
    host.extra={title:'Try the gate',steps:['Walk up to the gate','Press E to open it'],
      photos:[1,2,3].map(n=>({url:'/robots.png?'+n,width:640,height:360})),
      elapsedMs:612000,costMicroUsd:710000,center:[0,0,-30],size:[16,6],editable:true,testable:true};
    window.tested=[];document.addEventListener('banana-test',({detail})=>tested.push(detail.job));`);
  await read('host.active={};delete window.finish');
  await say('Make a gem that chimes');
  await until("typeof window.finish==='function'", 'request in flight');
  await read('finish()');
  await until("el('.standing-pill')?.offsetHeight>0", 'review');
  await scene('planner review 1 true');
  await standsBeside();
  await tab.keep('omnibox-jev');
  await point(await middle('.standing-pill .preview-picture'));
  await until("el('.review-card')?.offsetHeight>0", 'review card');
  assert.equal(await read("el('.standing header b').innerText"), 'Try the gate');
  assert.deepEqual(await read("els('.review-card li').map(({innerText})=>innerText)"), [
    'Walk up to the gate',
    'Press E to open it',
  ]);
  assert.equal(await read("el('.review-card p').innerText"), '10 min, $0.71');
  assert.equal(await read('works.at(-1)>0'), true, 'the scene hears about the work');
  await wait(300);
  await tab.keep('omnibox-review-card');
  assert.deepEqual(
    await read(
      "els('.standing .review-card>:not(.review-photos) button, .standing .review-card>button').map(({innerText})=>innerText.trim())",
    ),
    ['Accept', 'Edit', 'Reject', 'Test it'],
  );
  assert.equal(await paint('.standing .save-goal', 'backgroundColor'), '59,178,115');
  assert.equal(await paint('.standing .save-goal', 'color'), '255,255,255');
  const reject = await middle('.standing .reject');
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: reject[0], y: reject[1] });
  await wait(300);
  await tab.keep('omnibox-reject');
  assert.equal(await paint('.standing .reject', 'backgroundColor'), '225,85,84');
  await click('.review-test');
  assert.equal(await read('tested.join()===host.reviews.at(-1).job'), true, 'the work to test');
  await until("!!document.querySelector('#test-world[open] button')", 'the test opens');
  await read("document.querySelector('#test-world button').click()");
  await until("!document.querySelector('#test-world')", 'the test closes');
  const waiting = await read('host.reviews.at(-1).job');
  await press('Edit');
  await until("el('.recipient')?.innerText.trim()==='Editing Try the gate'", 'the work to correct');
  await say('Make it taller');
  await until(
    "els('.reply-message').some(item=>item.innerText.includes('How tall?'))",
    'a question about the correction',
  );
  const first = await last();
  assert.deepEqual([first.action, first.job, first.message], ['revise', waiting, 'Make it taller']);
  assert.equal(
    await read("el('.recipient')?.innerText.trim()"),
    'Editing Try the gate',
    'the answer still corrects this work',
  );
  await say('Twice as tall');
  await until("rows().includes('Ready to review Twice as tall')", 'corrected');
  const { action, job: corrected, message } = await last();
  assert.deepEqual(
    [action, corrected, message],
    ['revise', waiting, 'Make it taller\nTwice as tall'],
  );
  assert.equal(
    await read("new Set(requests.filter(({action})=>action==='revise').map(({id})=>id)).size"),
    2,
    'each correction has its own id',
  );
  await until("!!el('.standing')", 'the corrected work waits');
  if (await read("!!el('.standing-pill')")) await click('.standing-pill');
  await until("el('.standing .review-photos button')?.offsetHeight>0", 'its card');
  const shows = (n, why) =>
    until(`el('.review-photo[open] img')?.getAttribute('src')==='/robots.png?${n}'`, why, 3000);
  const enlarge = async (n) => {
    await click(`.review-photos button:nth-child(${n})`);
    await shows(n, 'larger photo ' + n);
  };
  const closed = async (why) => {
    await until("!el('.review-photo')", why, 3000);
    assert.equal(
      await read("el('.standing .review-card')?.offsetHeight>0"),
      true,
      'the card stays',
    );
  };
  await enlarge(1);
  for (const [key, code, n] of [
    ['ArrowRight', 'ArrowRight', 2],
    ['ArrowRight', 'ArrowRight', 3],
    ['ArrowRight', 'ArrowRight', 1],
    ['ArrowLeft', 'ArrowLeft', 3],
    ['a', 'KeyA', 2],
    ['A', 'KeyA', 1],
    ['a', 'KeyA', 3],
    ['d', 'KeyD', 1],
    ['D', 'KeyD', 2],
  ]) {
    await tap(key, code);
    await shows(n, `${key} shows photo ${n}`);
  }
  await tap('d', 'KeyD', 2);
  await read(
    "el('.review-photo').append(document.createElement('input'));el('.review-photo input').focus()",
  );
  await tap('d', 'KeyD');
  await tap('ArrowRight');
  await wait(100);
  await shows(2, 'shortcuts and typing leave the photo alone');
  await read("el('.review-photo input').remove()");
  await tab.keep('omnibox-review-photo');
  await tap('Escape');
  await closed('Escape closes the photo');
  await enlarge(3);
  const [x, y] = await middle('.review-photo-close');
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
  await closed('the X closes the photo');
  await send('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 650,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await until("document.querySelector('#planner').classList.contains('folded')", 'narrow');
  await click('[data-do=toggle]');
  await until("!document.querySelector('#planner').classList.contains('folded')", 'open sidebar');
  await enlarge(1);
  await tab.keep('omnibox-review-photo-390');
  await tap('Escape');
  await closed('Escape closes the photo before the sidebar');
  assert.equal(
    await read("document.querySelector('#planner').classList.contains('folded')"),
    false,
    'the sidebar stays open',
  );
  await send('Emulation.clearDeviceMetricsOverride', {});
  await wait(400);
  await read(
    "host.jobs=[{id:host.reviews.at(-1).job,state:'review',tasks:[{id:'gem',role:'vfx',goal:'Sparkle',state:'verified',attempt:1}]}];stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until(
    "el('.team li[data-role=vfx] button')?.innerText.includes('Ready for review')",
    'reviewable robot',
  );
  assert.equal(await read("el('.team li[data-role=vfx] button').title"), 'Try the gate');
  await scene('vfx review 1 true');
  await read("el('.standing-card .standing-turn').click()");
  await until("el('.standing-pill')?.offsetHeight>0", 'a pill over the robot');
  assert.equal(
    await read("els('.standing').length"),
    1,
    'the specialist takes it from the planner',
  );
  await read("el('.idea-heading button')?.click()");
  await wait(2500);
  await tab.keep('omnibox-robot-pill');
  await point(await middle('.standing-pill', 1.25));
  await until("el('.standing .review-card')?.offsetHeight>0", 'the robot opens its card');
  await alone('0 true');
  await wait(300);
  await tab.keep('omnibox-robot-card');
  assert.equal(
    await read(
      "{const box=el('.standing').getBoundingClientRect();box.width===240&&box.left>=0&&box.top>=0&&box.bottom<=innerHeight}",
    ),
    true,
    'card fits',
  );
  for (const bar of ['', '700px']) {
    const covered = await read(`{
      const tools=el('.game-actions');
      tools.style.right=${JSON.stringify(bar)};
      const at=tools.getBoundingClientRect();
      [at.left-20,at.left+at.width/2,at.right-20].filter(x=>{
        document.dispatchEvent(new CustomEvent('banana-spot',{detail:{role:'vfx',spot:{x,y:290,height:90,left:288,right:innerWidth}}}));
        const card=el('.standing').getBoundingClientRect();
        return card.left<at.right&&card.right>at.left&&card.top<at.bottom&&card.bottom>at.top
          || card.left<288 || card.right>innerWidth;
      }).length
    }`);
    if (!bar) await tab.keep('omnibox-card-bar');
    assert.equal(covered, 0, `the card leaves the top bar free ${bar}`);
  }
  await read("el('.game-actions').style.right=''");
  await wait(500);
  await point(await middle('.standing-card'));
  await wait(900);
  assert.equal(await read("!!el('.standing-card')"), true, 'the card stays under the pointer');
  await point(await read('[innerWidth-20,120]'));
  await until("el('.standing').dataset.leaving==='true'", 'outlined before it folds');
  await until("!!el('.standing-pill')", 'folded');
  await alone('0 false');
  await click('.team li[data-role=vfx] button');
  await until("el('.standing .review-card')?.offsetHeight>0", 'the robot row opens its review');
  await read('host.jobs=[]');
  await decide('Reject');
  await until("!host.reviews.some(({title})=>title)&&!el('.standing')", 'rejected');
  await read("stream.show({data:JSON.stringify({build:'idle',jobs:[]})})");
  await until("!el('.team li')", 'rejected work sends the robot home');
  await scene('none');

  const quiet = await read('lives');
  await wait(4500);
  assert.equal(await read('lives'), quiet, 'nothing polls while the robots rest');

  const [act, start, scope] = questions.split('\n\n').map((text) => text.split('\n')[0]);
  const step = () =>
    read(
      "[rows(),els('.idea-choices .answer').map(({innerText})=>innerText),el('.step')?.innerText]",
    );
  await say('Plan a trench war');
  await until("el('.step')?.innerText==='1/3'", 'the first of three questions');
  await until('rows().length===1', 'asked in the chat');
  const sent = "requests.filter(({action})=>action==='omnibox').length";
  const paid = await read(sent);
  assert.deepEqual(await step(), [
    [act],
    [
      'Capture and hold trench points',
      'Defend the city against waves',
      'Push a front line forward',
    ],
    '1/3',
  ]);
  await press('Defend the city against waves');
  await until("el('.step')?.innerText==='2/3'", 'the next question');
  assert.deepEqual((await step())[0], [act, 'Defend the city against waves', start]);
  await wait(400);
  await tab.keep('omnibox-steps');
  await click('.idea-actions [aria-label=Back]');
  await until("el('.step')?.innerText==='1/3'", 'back to change an answer');
  assert.equal(await read("el('.prompt textarea').value"), 'Defend the city against waves');
  await say('Hold a bridge');
  await until("el('.step')?.innerText==='2/3'", 'a typed answer moves on too');
  await press('Pick a side, then fight');
  await until("el('.step')?.innerText==='3/3'", 'the last question');
  assert.equal(await read(sent), paid, 'nothing is sent before the last answer');
  await press('Computer soldiers only');
  await until(
    "rows()[0]==='Ready to review Computer soldiers only'",
    'one request for all answers',
  );
  assert.equal(await read(sent), paid + 1);
  assert.equal(
    (await last()).message,
    [
      [act, 'Hold a bridge'],
      [start, 'Pick a side, then fight'],
      [scope, 'Computer soldiers only'],
    ]
      .map((pair) => pair.join('\n'))
      .join('\n\n'),
  );
  await decide('Reject');
  await until("rows()[0]==='Removed Computer soldiers only'", 'discarded');

  const closeQuestion = '.idea-actions [aria-label="Close question"]';
  await say('Plan a trench war');
  await until("el('.step')?.innerText==='1/3'", 'a new interview');
  const [pending, requestCount] = await read('[host.pending.id, requests.length]');
  await press('Defend the city against waves');
  await until("el('.step')?.innerText==='2/3'", 'one local answer');
  await read("el('.prompt textarea').focus()");
  await send('Input.insertText', { text: 'A partial answer' });
  assert.equal(await read("el('.prompt textarea').value"), 'A partial answer');
  const history = await read('rows()');
  assert.ok(await read(`el('${closeQuestion}')?.offsetHeight>0`), 'a visible X beside Back');
  const [closeX, closeY] = await middle(closeQuestion);
  const target = { x: closeX, y: closeY, button: 'left', clickCount: 1 };
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', { type, ...target });
  await until("!host.pending && !el('.step') && !el('.idea-choices .answer')", 'closed');
  assert.equal(await read("el('.prompt textarea').value"), '');
  assert.deepEqual(await read('rows()'), history, 'the conversation stays');
  assert.deepEqual(await read(`requests.slice(${requestCount}).filter(r=>r.action!=='status')`), [
    { action: 'dismiss', id: pending },
  ]);
  const to = () => read("el('.recipient').innerText.trim()");
  const type = async (text) => {
    await read("el('.prompt textarea').select()");
    await send('Input.insertText', { text });
  };
  const listed = () => read("els('.specialists button').map(row=>row.innerText.trim())");
  assert.deepEqual(await read("[el('.recipient').tagName,el('.recipient').innerText]"), [
    'SPAN',
    'Auto',
  ]);
  await type('@vf');
  await wait(100);
  assert.deepEqual(await listed(), [], 'an older adapter offers no specialists');
  await read(
    "host.specialists=order.filter(([role])=>['models','map','ui','vfx','sfx','animation'].includes(role)).map(([role,label])=>({role,label}));stream.show({data:JSON.stringify({build:'idle',jobs:[]})})",
  );
  await until("el('.recipient')?.tagName==='BUTTON'", 'specialists can be chosen');
  await click('.recipient');
  await until("els('.specialists button').length===6", 'every specialist');
  await wait(300);
  await tab.keep('omnibox-specialists');
  await click('.recipient');
  await until("!el('.specialists')", 'the same button closes the list');
  await type('Break it @vf');
  await until("els('.specialists button').length===1", 'filtered');
  assert.deepEqual(await listed(), ['VFX']);
  for (const type of ['rawKeyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', {
      type,
      key: 'Enter',
      code: 'Enter',
      windowsVirtualKeyCode: 13,
    });
  await until("el('.recipient').innerText.trim()==='VFX'", 'chosen from the message');
  assert.equal(await read("el('.prompt textarea').value"), 'Break it ');
  await pressEscape();
  await until("el('.recipient').innerText.trim()==='Auto'", 'Escape returns to Auto');
  assert.equal(await read("el('.prompt textarea').value"), 'Break it ');
  await click('.recipient');
  await click('.specialists button:nth-child(4)');
  await say('Break it');
  await until(`!!el('${retry}')`, 'retry for the specialist');
  assert.equal(await to(), 'Auto');
  await click(retry);
  await until(`!!el('${retry}')`, 'specialist failed again');
  await click('.recipient');
  await click('.specialists button:nth-child(4)');
  assert.equal((await last()).specialist, 'vfx');
  await click('.idea-picker');
  await click('.add-menu button');
  await pick(1, 'white');
  await carded('At Post', 'an object beside the specialist');
  assert.deepEqual(
    await read("els('.chat-drag > :is(.directed, .chat-tag)').map(item=>item.innerText.trim())"),
    ['VFX', 'Post'],
  );
  await tab.keep('omnibox-specialist-object');
  await say('Paint this blue');
  await until("rows()[0]==='Ready to review Paint this blue'", 'sent to the specialist');
  assert.deepEqual(await last(), {
    action: 'omnibox',
    message: 'Paint this blue',
    chip: null,
    target: 'Workspace/B1a2b3c_Post',
    specialist: 'vfx',
  });
  assert.equal(await to(), 'Auto', 'a specialist covers one message');
  await decide('Reject');
  await until("rows()[0].startsWith('Removed')", 'discarded');
  await say('Make it harder');
  await until("els('.idea-choices button').length===2", 'question');
  assert.equal(await to(), 'Replying to Gameplay Engineer');
  await click('.recipient');
  await until("!host.pending&&el('.recipient').innerText.trim()==='Auto'", 'question dismissed');
  await say('Make it harder');
  await until("els('.idea-choices button').length===2", 'question');
  assert.notEqual(await read('host.pending.id'), pending, 'the next prompt starts a fresh request');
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
        const close=el('${closeQuestion}'), rect=close.getBoundingClientRect();
        close.contains(document.elementFromPoint(rect.x+rect.width/2,rect.y+rect.height/2)) &&
        box.left>=0 && box.right<=innerWidth && box.top>=0 && box.bottom<=innerHeight &&
          form.scrollWidth<=form.clientWidth && chip.right<=grip.left && grip.right<=box.right &&
          el('.idea-heading').getBoundingClientRect().bottom<=el('.idea-choices').getBoundingClientRect().top
      }`),
      'composer fits at ' + width,
    );
    assert.equal(
      await read("{const name=el('.chat-model b');name.scrollWidth<=name.clientWidth}"),
      true,
      'the whole model name shows at ' + width,
    );
    assert.ok(
      width === 1280 ||
        (await read("{const name=el('.recipient span');name.scrollWidth<=name.clientWidth}")),
      'the whole recipient shows at ' + width,
    );
    await tab.keep('omnibox-' + width);
  }
  await click('.recipient');
  await until('!host.pending', 'dismiss the last question');
  await read('host.offline=true');
  await say('Coin counter');
  await until(`!!el('${retry}')`, 'interrupted before reload');
  await tab.keep('omnibox-retry');
  const interrupted = await read("requests.findLast(r=>r.action==='omnibox').id");
  await send('Page.reload');
  await until(
    `!!window.stream && !!el('${retry}') && !requests.some(r=>r.action==='omnibox')`,
    'failed request survives reload',
  );
  assert.equal(
    await read("el('.chat-turn:last-child .creator-message p').innerText"),
    'Coin counter',
  );
  assert.equal(await read("el('.prompt textarea').value"), '');
  await read(
    `host.reviews=[{job:${JSON.stringify(interrupted)},label:'Coin counter',approval:'digest'}]`,
  );
  await click(retry);
  await until("rows()[0]==='Ready to review Coin counter'", 'recover the lost reply');
  assert.equal(await read("requests.some(r=>r.action==='omnibox')"), false);
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS images, chips, picked object, robots, routes, queue, question, pointing, approval, undo, brief, failure, stop and widths',
  );
} finally {
  await tab?.close();
  rmSync(folder, { recursive: true, force: true });
}
