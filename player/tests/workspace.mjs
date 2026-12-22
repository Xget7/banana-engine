import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const world = resolve('baseplate.rbxlx');
const tab = await openTab({
  env: { ADDON: '../player', WORLD: world, RELAY_REPLAY: '1' },
  early: [
    `
    const post=Worker.prototype.postMessage;
    window.advances=0;
    Worker.prototype.postMessage=function(data,...args){
      if(data?.advance)advances++;
      return post.call(this,data,...args);
    };
    const nativeFetch=window.fetch;
    window.moves=[];
    window.response='offline';
    window.work=[{
      id:'Station', state:'running', tasks:[
        {id:'walls', role:'models', state:'running', goal:'Build a glass station', attempt:1},
        {id:'train', role:'gameplay', state:'verified', goal:'Stop at each platform', attempt:1, location:[10,4,20]},
        {id:'light', role:'vfx', state:'waiting', goal:'Light the path', attempt:0, requests:['Which light color?', '<em>When should it turn on?</em>']}
      ]
    }];
    window.fetch=async(url,opts)=>{
      if(url!=='/api/turn')return nativeFetch(url,opts);
      const data=JSON.parse(opts.body);
      moves.push({data,header:opts.headers['X-Banana-Workflow'],method:opts.method});
      if(window.response==='offline') return Response.json({},{status:503});
      if(window.response==='empty') return Response.json({jobs:[]});
      if(window.response==='bad') return Response.json({jobs:[...work,...work]});
      const job=work.find(j=>j.id===data.job);
      if(data.action==='correct') {
        const task=job.tasks.find(t=>t.id===data.task);
        Object.assign(task,{state:'pending',attempt:0,goal:data.goal});
      }
      if(data.action==='cancel') {
        if(data.task)job.tasks.find(t=>t.id===data.task).state='cancelled';
        else job.state='cancelled';
      }
      return Response.json({jobs:work});
    };
    window.el=s=>document.querySelector('#planner '+s);
  `,
  ],
});
const { read, send, until, keep } = tab;
const click = (selector) => read('el(' + JSON.stringify(selector) + ').click()');
const observe = (text) =>
  until("el('.worker-status').textContent.includes(" + JSON.stringify(text) + ')', text);
async function key(code, windowsVirtualKeyCode) {
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code, key: code, windowsVirtualKeyCode });
}
async function tryIntro() {
  const start = '.first-game [data-do=interview]';
  const focused = "document.activeElement===el('form textarea')";
  assert(
    await read(`{
      const box=s=>el(s).getBoundingClientRect();
      const actionAt=s=>{
        const b=box(s);
        return document.elementFromPoint(b.x+b.width/2,b.y+b.height/2)?.closest('button')
      };
      box('.intro-body h2').top >= box('.first-game img').bottom+8 &&
        box('.intro-body button').top >= box('.intro-body h2').bottom &&
        ['.first-game img','.intro-body h2','.intro-body > svg'].every(s=>actionAt(s)===el('${start}')) &&
        actionAt('.intro-dismiss')===el('.intro-dismiss')
    }`),
    'the title clears the artwork and the image, text and arrow open chat independently of dismiss',
  );
  const art = await center('.first-game img');
  await mouse('mousePressed', art, 1);
  await mouse('mouseReleased', art, 0);
  await until("!!el('.starters') && " + focused, 'starter ideas beside a focused composer');
  assert.equal(await read("el('.starters').childElementCount"), 3);
  assert.equal(await read("el('.intro-body button').offsetWidth"), 0);
  await click('.starters button');
  await until("!el('.starters') && !el('.go').disabled && " + focused, 'unsent idea');
  const draft = await read("el('form textarea').value");
  assert.match(draft, /floating islands/);
  await click(start);
  assert.equal(await read("el('form textarea').value"), draft);
  assert.equal(await read("el('.starters')"), null);
  await read("el('form textarea').select()");
  await key('Backspace', 8);
  await click(start);
  await until("!!el('.starters')", 'ideas after clearing draft');
  await send('Input.insertText', { text: 'A roller coaster on Mars' });
  await until("!el('.starters')", 'own idea closes suggestions');
  await click('.intro-dismiss');
  await until("!el('.first-game')", 'dismissed tutorial');
  assert.equal(await read("el('form textarea').value"), 'A roller coaster on Mars');
  assert.equal(await read("sessionStorage.getItem('banana.first-game.v1')"), 'closed');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  assert.equal(await read('moves.length'), 0);
  await read("el('form textarea').select()");
  await key('Backspace', 8);
}
async function center(selector) {
  const box = await read('el(' + JSON.stringify(selector) + ').getBoundingClientRect().toJSON()');
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}
const mouse = (type, point, buttons) =>
  send('Input.dispatchMouseEvent', { type, ...point, button: 'left', buttons, clickCount: 1 });
async function quickAction(task, action) {
  const row = `[data-task=${task}]`;
  await read(`el('${row} summary').scrollIntoView({block:'nearest'})`);
  await mouse('mouseMoved', await center(row + ' summary'), 0);
  const menu = `.worker-row:has(${row}) .worker-hover`;
  await until(`!!el('${menu} button')`, 'worker actions on hover', 3000);
  const actions = await read(
    `Array.from(el('${menu}').querySelectorAll('button'),b=>b.textContent.trim())`,
  );
  assert.deepEqual(
    actions.toSorted(),
    task === 'train' ? ['Check logs', 'Open card', 'Teleport'] : ['Check logs', 'Open card'],
  );
  assert.equal(await read(`!!el('${menu} .teleport')`), task === 'train');
  const target = await center(`${menu} button:nth-of-type(${actions.indexOf(action) + 1})`);
  await mouse('mouseMoved', target, 0);
  await mouse('mousePressed', target, 1);
  await mouse('mouseReleased', target, 0);
  await until(`el('${row}').open && !el('.worker-hover')`, task + ' opened', 3000);
}
async function keyboardActions() {
  await read("el('.worker-status button').focus()");
  await key('Tab', 9);
  await until("!!el('.worker-hover')", 'worker actions on focus', 3000);
  await key('Tab', 9);
  assert(await read("document.activeElement===el('.worker-hover button')"));
  await key('Escape', 27);
  await until(
    "document.activeElement===el('.worker summary') && !el('.worker-hover')",
    'Escape returns focus to the worker',
    3000,
  );
}
async function moveToolbar() {
  const position = () => read("[el('.game-actions').offsetLeft,el('.game-actions').offsetTop]");
  const [left, top] = await position();
  const bottom = await read("innerHeight-el('.game-actions').offsetHeight-8");
  const grip = await center('.toolbar-grip');
  const target = { x: grip.x - 80, y: grip.y + bottom - top };
  await mouse('mousePressed', grip, 1);
  await mouse('mouseMoved', target, 1);
  await mouse('mouseReleased', target, 0);
  assert.deepEqual(await position(), [left - 80, bottom]);
  await key('ArrowRight', 39);
  assert.deepEqual(await position(), [left - 68, bottom]);
  const place = await fetch(tab.origin + '/world', { method: 'HEAD' });
  assert.match(
    place.headers.get('content-disposition'),
    /^attachment; filename="original-place\.rbxlx"$/,
  );
  await exportFile('.export-menu a[href="/world"]', 'original-place.rbxlx', readFileSync(world));
  await read("el('.toolbar-grip').focus()");
  await key('Home', 36);
  assert.deepEqual(await position(), [left, top]);
}
async function exportFile(selector, name, expected) {
  await click('.export-menu summary');
  await until(
    `{
    const box=el('.export-menu > div').getBoundingClientRect();
    box.width>0 && box.left>=0 && box.right<=innerWidth && box.top>=0 && box.bottom<=innerHeight
  }`,
    'export menu fits the viewport',
    3000,
  );
  const downloadPath = mkdtempSync(resolve(tmpdir(), 'banana-workspace-'));
  try {
    await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath });
    await click(selector);
    const file = resolve(downloadPath, name);
    for (let i = 0; i < 100 && !existsSync(file); i++) await wait(50);
    assert.deepEqual(readFileSync(file), expected);
  } finally {
    rmSync(downloadPath, { recursive: true, force: true });
  }
  assert.equal(await read("el('.export-menu').open"), false);
}
async function freezeGame() {
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  await until('advances > 1', 'game advancing');
  await until(
    "document.getElementById('planner').getAnimations({subtree:true}).every(a=>a.playState==='finished')",
    'workspace honors reduced motion',
    3000,
  );
  await read(`{
    window.motion=[];
    for(const event of ['animationstart','transitionrun'])
      el('.game-actions').addEventListener(event,e=>motion.push(e.animationName||e.propertyName));
  }`);
  const frozen = await read("el('.freeze').click(); advances");
  await until("el('.freeze').ariaPressed==='true'", 'game frozen');
  await moveToolbar();
  assert.equal(await read('advances'), frozen, 'game stayed frozen during export and drag');
  await click('.freeze');
  await until("el('.freeze').ariaPressed==='false' && advances>" + frozen, 'game resumed');
  assert.deepEqual(await read('motion'), [], 'game controls honor reduced motion');
  await send('Emulation.setEmulatedMedia', { features: [] });
}
async function resize(width, height) {
  await send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await wait(180);
}
try {
  await tab.playable();
  await resize(1280, 800);
  assert.equal(await read("el('.profile-row').textContent"), 'Creator');
  assert.equal(await read("el('.interview-state').textContent"), 'Ready');
  assert.equal(await read('moves.length'), 0);
  assert(await read("!el('aside .versions, aside .revision, aside .brief-link')"));
  assert.equal(await read("el('aside [data-do=models]').textContent.trim()"), 'Import 3D');
  assert.equal(await read("el('aside .tickets').textContent.trim()"), 'To-do');
  assert(
    await read(
      "el('aside').getBoundingClientRect().left===0 && el('aside').getBoundingClientRect().height===innerHeight",
    ),
  );
  assert(
    await read(
      "el('aside').getBoundingClientRect().right<=el('form').getBoundingClientRect().left",
    ),
  );
  await click('.interviewer');
  assert(await read("document.activeElement===el('form textarea')"));
  await click('[data-do=point]');
  assert(!(await read("document.querySelector('#planner').classList.contains('placing')")));
  assert.equal(await read('moves.length'), 0);
  await keep('workspace');
  await tryIntro();
  await click('[data-do=models]');
  await until("document.querySelector('#models').open", 'Import 3D');
  await click('[data-do=models]');
  await click('.worker-toggle');
  await observe('Coordinator offline');
  await read("window.response='empty'");
  await click('.worker-status button');
  await observe('No jobs');
  await read("window.response='bad'");
  await click('.worker-status button');
  await observe('Status unavailable');
  await read("window.response='live'");
  await click('.worker-status button');
  await observe('1 job');
  await read('work[0].tasks[1].location=[10,4,null]');
  await click('.worker-status button');
  await observe('Status unavailable');
  assert(await read("el('#worker-list fieldset').disabled"));
  await read('work[0].tasks[1].location=[10,4,20]');
  await click('.worker-status button');
  await observe('1 job');
  assert.equal(await read("document.querySelectorAll('.worker').length"), 3);
  assert(await read("el('.job-robots').scrollHeight>el('.job-robots').clientHeight"));
  assert.equal(await read("el('.builds, .roster')"), null);
  assert(await read("!el('.job > .cancel-work') && !el('.job-menu').open"));
  await keyboardActions();
  await quickAction('train', 'Check logs');
  await until(
    "el('[data-task=train] .worker-log [data-state=verified]')?.offsetWidth>0",
    'train logs',
    3000,
  );
  assert.equal(
    await read("el('[data-task=train] .worker-log p').textContent"),
    'Stop at each platform',
  );
  await click('[data-task=train] summary');
  await quickAction('light', 'Open card');
  assert.equal(
    await read("el('.worker-requests').textContent"),
    'Which light color?\n<em>When should it turn on?</em>',
  );
  assert(
    await read("!el('.worker-requests em') && !!el('[data-task=light] .work-actions button')"),
  );
  await click('[data-task=light] summary');
  await click('.worker summary');
  await keep('workspace-workers');
  await click('.worker summary');
  await quickAction('walls', 'Open card');
  await read(`Array.from(el('[data-task=walls]').querySelectorAll('button'))
    .find(button=>button.textContent.trim()==='Edit goal').click()`);
  await until("document.activeElement===el('.worker textarea')", 'task field focused');
  await key('End', 35);
  await send('Input.insertText', { text: ' with stairs' });
  await click('.save-goal');
  await until(
    "el('.worker-detail p')?.textContent==='Build a glass station with stairs'",
    'saved goal',
  );
  assert.deepEqual(await read('moves.find(m=>m.data.action==="correct").data'), {
    action: 'correct',
    job: 'Station',
    task: 'walls',
    goal: 'Build a glass station with stairs',
  });
  await click('.worker .cancel-work');
  assert(!(await read('moves.some(m=>m.data.action==="cancel")')));
  await click('.worker .work-confirm button');
  assert(!(await read('moves.some(m=>m.data.action==="cancel")')));
  await click('.worker .cancel-work');
  await click('.worker .danger');
  await until("!!el('.worker [data-state=cancelled]')", 'task cancelled');
  assert.deepEqual(await read('moves.find(m=>m.data.action==="cancel").data'), {
    action: 'cancel',
    job: 'Station',
    task: 'walls',
  });
  await click('[data-task=walls] .work-actions [aria-expanded=false]');
  assert.deepEqual(
    await read(
      `Array.from(el('[data-task=walls] .worker-log').querySelectorAll('[data-state]'), e=>e.dataset.state)`,
    ),
    ['running', 'pending', 'cancelled'],
  );
  await read("delete work[0].tasks[2].requests; work[0].tasks[2].state='running'");
  await until("!!el('[data-task=light] [data-state=running]')", 'live update', 6500);
  await click('.job-menu summary');
  await until("el('.job-menu .cancel-work').offsetWidth>0", 'job menu');
  await click('.job-menu .cancel-work');
  assert.equal(await read('moves.filter(m=>m.data.action==="cancel").length'), 1);
  await click('.job-menu .work-confirm .danger');
  await until("!!el('.job h3 [data-state=cancelled]')", 'job cancelled');
  assert(
    await read(
      "!el('.job-menu, .job .cancel-work') && !el('.job').textContent.includes('Edit goal')",
    ),
  );
  assert(await read("moves.every(m=>m.header==='1' && m.method==='POST')"));
  assert.deepEqual(await read('moves.filter(m=>m.data.action==="cancel").at(-1).data'), {
    action: 'cancel',
    job: 'Station',
  });
  await freezeGame();
  for (const width of [921, 768, 390, 320]) {
    await resize(width, 570);
    assert(
      await read(`{
        const box=el('.game-actions').getBoundingClientRect();
        box.left>=0 && box.right<=innerWidth && box.width>0
      }`),
      'game controls fit ' + width,
    );
    if (width <= 920) {
      assert.equal(await read("el('aside').offsetWidth"), 0);
      await click('[data-do=toggle]');
      await wait(300);
      assert.equal(await read("el('.game-actions').offsetWidth"), 0);
    }
    assert(
      await read(
        "el('aside').offsetHeight===innerHeight && el('.rail-scroll').scrollWidth===el('.rail-scroll').clientWidth",
      ),
      'workspace fits ' + width,
    );
    if (width <= 920) await click('[data-do=toggle]');
  }
  await click('.idea-picker');
  await until("!!el('.add-menu')", 'add menu on a narrow screen');
  await wait(300);
  assert(
    await read(`[...el('.add-menu').children].every(item=>{
      const r=item.getBoundingClientRect();
      return r.left>=0 && r.right<=innerWidth && r.top>=0 && r.bottom<=el('form').getBoundingClientRect().top
    })`),
  );
  await tab.keep('add-menu-narrow');
  await click('.add-menu button:nth-child(3)');
  await until("!!el('.starters')", 'starter ideas on a narrow screen');
  await wait(300);
  assert(
    await read(`[...el('.starters').children].every(item=>{
      const r=item.getBoundingClientRect();
      return r.left>=0 && r.right<=innerWidth && r.top>=0 && r.bottom<=el('form').getBoundingClientRect().top
    })`),
  );
  await key('Escape', 27);
  await until("!el('.starters') && document.activeElement===el('form textarea')", 'back to draft');
  await click('[data-do=toggle]');
  await click('.interviewer');
  await until(
    "document.activeElement===el('form textarea')",
    'interview focus after narrow drawer',
  );
  assert.equal(await read("el('aside').offsetWidth"), 0);
  const brief = 'Race through glass stations & tunnels';
  await read("window.response='offline'");
  await send('Input.insertText', { text: brief });
  await key('Enter', 13);
  const notes = '.export-menu a[download="game-brief.txt"]';
  await until(`!!el('${notes}')`, 'game notes available');
  assert.equal(await read(`el('${notes}').textContent.trim()`), 'Game notes');
  assert.equal(await read("el('aside .brief-link, .idea-toggle')"), null);
  assert.doesNotMatch(await read("document.querySelector('#planner').textContent"), /\bbrief\b/i);
  await exportFile(notes, 'game-brief.txt', Buffer.from(brief));
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS freeze, resume, export, toolbar movement, reduced motion, worker hover and keyboard actions, location, logs, correction, cancellation, offline recovery and responsive layout',
  );
} finally {
  await tab.close();
}
