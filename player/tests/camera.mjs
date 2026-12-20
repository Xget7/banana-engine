import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const tab = await openTab({
  env: { ADDON: '../player', WORLD: resolve('baseplate.rbxlx'), RELAY_REPLAY: '1' },
  early: [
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
      if (data?.advance && ++advances === 1)
        this.addEventListener('message', ({data}) => {
          for (const line of data.logs || []) {
            const prefix = 'server Output CITY_PLAN ';
            if (line.startsWith(prefix)) {
              const job = JSON.parse(line.slice(prefix.length));
              if (job.id === 1) window.site = job.site;
            }
          }
        });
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
  await read("el('form input').value='tree'; el('form').requestSubmit()");
  await until("!!el('[data-do=select]') && !!window.site", 'local build site');
  await click('[data-do=select]');
  await click('[data-do=teleport]');
  await until(
    'position.every((v, i) => Math.abs(v - site[i] - [8, 7, 12][i]) < 0.001)',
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
  const { x, y } = await read('({x: innerWidth / 2, y: innerHeight / 2})');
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
    'PASS local and worker teleport, detached camera movement, input isolation, draft and freeze restoration',
  );
} finally {
  await tab.close();
}
