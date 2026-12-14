import assert from 'node:assert/strict';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const tab = await openTab({ env: { ADDON: '../player', WORLD: world } });
const { read, keep, until } = tab;
const control = (action) => 'document.querySelector(\'#planner [data-do="' + action + '"]\')';
const press = async (action) => {
  await until(control(action) + '!==null', action);
  await read(control(action) + '.click()');
};
const count = async (text) =>
  until(
    'document.querySelector("#planner .count")?.textContent.includes(' + JSON.stringify(text) + ')',
    text,
  );
try {
  console.log('first frame ms', await tab.firstFrame());
  console.log(await read('document.querySelector("#planner")?.innerText.slice(0,240)'));
  await count('1 of 2');
  assert.equal(
    await read('getComputedStyle(document.querySelector("#planner .options")).display'),
    'none',
  );
  await press('menu');
  assert.equal(
    await read('getComputedStyle(document.querySelector("#planner .options")).display'),
    'grid',
  );
  await press('menu');
  await press('all');
  await count('paused');
  await press('all');
  await count('1 of 2');
  await read(
    'document.querySelector("#planner input").value="Build a tree";document.querySelector("#planner form").requestSubmit()',
  );
  await count('2 of 2');
  await until(
    'document.querySelector("#planner .roster")?.innerText.includes("25%")',
    'first step',
    30000,
  );
  await press('toggle');
  await keep('crew-working');
  await press('toggle');
  await until(
    'document.querySelectorAll("#planner .roster .review").length===2',
    'two reviews',
    60000,
  );
  // The first frame can still have a loading screen intercepting pointer events.
  console.log('playable ms', await tab.playable());
  assert(await read('document.querySelector(".task").hidden'));
  await wait(400);
  await keep('crew-miniatures');
  await press('select');
  await wait(400);
  await keep('crew-review');
  const info = 'document.querySelector(".overhead:not([hidden])")';
  const card = () =>
    read(`(()=>{
    const el=${info}, b=el.getBoundingClientRect();
    return {headX:+el.dataset.headX,headY:+el.dataset.headY,owner:el.dataset.owner,x:b.left,y:b.top,w:b.width,h:b.height};
  })()`);
  const tap = async (action) => {
    const at = await read(`(()=>{
      const box=${info}.querySelector('[data-do="${action}"]').getBoundingClientRect();
      return {x:box.x+box.width/2,y:box.y+box.height/2};
    })()`);
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased'])
      await tab.send('Input.dispatchMouseEvent', { type, ...at, button: 'left', clickCount: 1 });
  };
  assert(await read(`${info}.offsetHeight<=108 && ${info}.querySelector('#plan-notes').hidden`));
  assert(
    await read(
      `['backgroundColor','borderRadius','boxShadow','fontFamily'].every(k=>getComputedStyle(${info})[k]===getComputedStyle(document.querySelector('#planner form'))[k])`,
    ),
  );
  const { headX: x, headY: y } = await card();
  console.log('head', x, y);
  assert(x && y);
  assert(await read('document.querySelector(".task").hidden'));
  await tab.send('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await tab.send('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await until('!' + info, 'close review');
  const move = (x, y) => tab.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await wait(180);
  await move(x, y - 125);
  for (const type of ['mousePressed', 'mouseReleased']) {
    await tab.send('Input.dispatchMouseEvent', {
      type,
      x,
      y: y - 125,
      button: 'left',
      clickCount: 1,
    });
  }
  await until(info, 'clicking the miniature opens its plan', 3000);
  assert.equal((await card()).owner, 'Pip');
  await wait(240);
  await tap('close');
  await until('!' + info, 'close button', 3000);
  await move(x, y);
  await until(info, 'hover opens', 3000);
  await move(20, 20);
  await until('!' + info, 'leave closes', 3000);
  await press('toggle');
  await move(x, y);
  await until(info, 'folded hover', 3000);
  const box = await card();
  console.log('CARD', JSON.stringify(box));
  assert(box.y + box.h < box.headY && Math.abs(box.x + box.w / 2 - box.headX) < 1);
  await move(x, box.y + box.h / 2);
  await wait(600);
  assert(await read('!!' + info));
  await keep('crew-hover');
  await tap('test');
  await until(info + '.querySelector(".passed")', 'test parts', 3500);
  await tap('edit');
  await until(info + '.querySelector(".replacements")', 'edit over builder', 3500);
  await tap('back');
  await until(info + '.querySelector(".tools")', 'back', 3500);
  await press('toggle');
  await press('select');
  // The engine uses the last pointer position to decide whether UI consumes a wheel event.
  await move(800, 400);
  await tab.send('Input.dispatchMouseEvent', {
    type: 'mouseWheel',
    x: 800,
    y: 400,
    deltaX: 0,
    deltaY: 150,
  });
  await until('Math.abs(' + info + '.dataset.headX-' + x + ')>3', 'camera projection', 5000);
  await wait(800);
  await keep('crew-zoom');
  await tap('accept');
  await until(
    'document.querySelector("#planner [data-do=builds] span").textContent==="1"',
    'accepted',
  );
  await read('document.querySelector(".roster .review").closest("button").click()');
  await until(info, 'second review');
  await wait(300);
  await tap('details');
  await wait(200);
  await keep('crew-details');
  await tap('remove');
  await until('document.querySelectorAll("#planner .roster .idle").length===2', 'free workers');
  assert.deepEqual(tab.complaints, []);
  console.log('PASS pause, resume, assign, build, review, accept, reject');
} finally {
  console.log(tab.complaints.slice(-3));
  await tab.close();
}
