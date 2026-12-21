import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';
import { confirmBuild, reviewBuild, watchWorkerCard } from './build-plan.mjs';

const tab = await openTab({
  env: {
    WORKER_CARD_TEST: '1',
    ADDON: '../player',
    WORLD: resolve('baseplate.rbxlx'),
    RELAY_REPLAY: '1',
  },
  early: [
    watchWorkerCard,
    `
    sessionStorage.setItem('banana.game-brief.v1', 'A shared park');
    window.el = selector => document.querySelector('#planner ' + selector);
    const fetchOriginal = window.fetch;
    window.fetch = (url, opts) => {
      if (url !== '/api/turn') return fetchOriginal(url, opts);
      const task = {id:'tree', role:'models', state:'running', goal:'Plant a tree', attempt:1, location:[2,3,4]};
      return Response.json({jobs:[{id:'Park',state:'running',tasks:[task]}]});
    };
    window.inputs = [];
    window.advances = 0;
    window.draws = 0;
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (data, ...rest) {
      if (data?.advance) advances++;
      if (data?.key || data?.button || data?.wheel || data?.motion || data?.fire)
        inputs.push(data);
      return post.call(this, data, ...rest);
    };
    import(new URL('/draw.js', location.href).href).then(({ View }) => {
      const frame = View.prototype.frame;
      View.prototype.frame = function(...args) {
        const result = frame.apply(this, args);
        window.position = Array.from(this.camera());
        draws++;
        return result;
      };
    });
    `,
  ],
});
const { read, send, until } = tab;
const click = (selector) => read('el(' + JSON.stringify(selector) + ').click()');
const key = (code, type) =>
  send('Input.dispatchKeyEvent', {
    type,
    code,
    key: code === 'Escape' ? code : code.at(-1).toLowerCase(),
  });
const pressEscape = async () => {
  await key('Escape', 'keyDown');
  await key('Escape', 'keyUp');
};
const state = () => read("[el('.chat-avatar').ariaPressed, el('.freeze').ariaPressed]");
async function followWorker() {
  const anchors = await read('workerProposal.anchors');
  assert.equal(anchors.length, 1);
  assert.equal(anchors[0].length, 3);
  assert(anchors[0].every(Number.isFinite));
  const start = await read('workerCard.rect');
  const eye = await read('position');
  const point = await read(`{
    const canvas=document.querySelector('canvas'), box=canvas.getBoundingClientRect();
    const x=box.left+box.width*0.75, y=box.top+box.height*0.6;
    document.elementFromPoint(x,y)===canvas && {x,y}
  }`);
  assert(point, 'the scene is reachable beside the worker');
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', ...point, deltaX: 0, deltaY: 300 });
  await until(
    `position.some((v,i)=>v!==${JSON.stringify(eye)}[i])`,
    'zoom the player camera',
    5000,
  );
  await until(
    `Math.hypot(workerCard.rect[0]-${start[0]},workerCard.rect[1]-${start[1]})>2`,
    'the plan follows the worker as the camera zooms',
    5000,
  );
}
async function toggleCamera() {
  const box = await read("el('.chat-avatar').getBoundingClientRect().toJSON()");
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', {
      type,
      button: 'left',
      clickCount: 1,
      x: box.x + box.width / 2,
      y: box.y + box.height / 2,
    });
}
try {
  await tab.playable();
  await reviewBuild(tab, 'tree', ['tree']);
  await followWorker();
  await confirmBuild(tab);
  await until("!!el('[data-do=select]') && !!workerJobs[1]?.site", 'local build site');
  await pressEscape();
  await until("!el('.chat-history')", 'close build conversation');
  await click('[data-do=select]');
  await click('[data-do=teleport]');
  await until(
    'position.every((v, i) => Math.abs(v - workerJobs[1].site[i] - [8, 7, 12][i]) < 0.001)',
    'build location',
  );
  assert.deepEqual(await state(), ['true', 'true']);
  const stopped = await read('advances');
  await read("el('.worker-toggle[aria-expanded=false]')?.click()");
  await until("!!el('[data-task=tree] .teleport')", 'worker teleport');
  await click('[data-task=tree] summary');
  await click('[data-task=tree] .teleport');
  await until("position.join(',')==='10,10,16'", 'worker location');
  await read(
    "el('form').dispatchEvent(new CustomEvent('banana-teleport',{bubbles:true,detail:[2,NaN,4]}))",
  );
  await wait(100);
  assert.deepEqual(await read('position'), [10, 10, 16]);
  await pressEscape();
  await until('advances>' + stopped, 'simulation resumed');
  assert.deepEqual(await state(), ['false', 'false']);

  await click('.freeze');
  await wait(250);
  const before = await read('({position, advances, step: rookLoad.step})');
  await read("el('form input').value = 'new draft'; inputs.length = 0");
  await toggleCamera();
  assert.deepEqual(await state(), ['true', 'true']);
  await key('KeyE', 'keyDown');
  await until('position[1] > ' + (before.position[1] + 1), 'ascend');
  await key('KeyE', 'keyUp');
  await key('KeyW', 'keyDown');
  await until(
    'Math.hypot(position[0] - ' +
      before.position[0] +
      ',position[2] - ' +
      before.position[2] +
      ') > 1',
    'forward',
  );
  await key('KeyW', 'keyUp');
  const eye = await read('position');
  const frames = await read('draws');
  const image = await tab.picture();
  const { x, y } = await read(`{
    const box=document.querySelector('canvas').getBoundingClientRect();
    ({x:box.left+box.width/2, y:box.top+box.height/2})
  }`);
  for (const [type, delta, buttons] of [
    ['mousePressed', 0, 2],
    ['mouseMoved', 140, 2],
    ['mouseReleased', 140, 0],
  ])
    await send('Input.dispatchMouseEvent', {
      type,
      x: x + delta,
      y,
      button: 'right',
      buttons,
      clickCount: 1,
    });
  await until('draws>' + frames, 'camera turned');
  assert.notDeepEqual(await tab.picture(), image);
  assert.deepEqual(await read('position'), eye);
  await read("el('form input').focus()");
  await key('KeyQ', 'keyDown');
  await wait(150);
  await key('KeyQ', 'keyUp');
  assert.deepEqual(await read('position'), eye);
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY: -100 });
  await until('position.some((v,i) => v !== ' + JSON.stringify(eye) + '[i])', 'wheel');
  assert.deepEqual(await read('inputs'), []);
  await pressEscape();
  assert.deepEqual(await state(), ['false', 'true']);
  assert.deepEqual(await read('({position, advances, step: rookLoad.step})'), before);
  assert.equal(await read("el('form input').value"), 'new draft');
  await toggleCamera();
  await toggleCamera();
  assert.deepEqual(await state(), ['false', 'true']);
  await toggleCamera();
  await click('.freeze');
  assert.deepEqual(await state(), ['false', 'false']);
  await until('advances>' + before.advances, 'manual resume');
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS worker plan follows camera zoom, local and worker teleport, detached camera movement, input isolation, draft and freeze restoration',
  );
} finally {
  await tab.close();
}
