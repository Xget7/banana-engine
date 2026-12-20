import assert from 'node:assert/strict';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const tab = await openTab({
  early: ["sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { ADDON: '../player', WORLD: world },
});
const { read, keep, send, until } = tab;
const box = (selector) =>
  read('document.querySelector(' + JSON.stringify(selector) + ').getBoundingClientRect().toJSON()');
const key = async (code, k, number) => {
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code, key: k, windowsVirtualKeyCode: number });
};
const mouse = (type, x, y, buttons) =>
  send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons, clickCount: 1 });
try {
  console.log('playable', await tab.playable());
  async function centered() {
    const width = await read('innerWidth');
    for (const selector of ['#planner form', '#planner input']) {
      const bounds = await box(selector);
      assert(
        Math.abs(bounds.x + bounds.width / 2 - width / 2) < 1,
        selector + ' should be centered at ' + width + ', got ' + (bounds.x + bounds.width / 2),
      );
    }
  }
  await centered();
  const grip = await box('#planner .emblem');
  await mouse('mousePressed', grip.x + 16, grip.y + 16, 1);
  await mouse('mouseMoved', 850, 180, 1);
  await mouse('mouseReleased', 850, 180, 0);
  await wait(180);
  const moved = await box('#planner form');
  console.log('moved', moved.x, moved.y);
  assert(moved.y < 220 && moved.y > 145);
  const handle = await box('#planner .emblem');
  const floor = await read('innerHeight - 1');
  await mouse('mousePressed', handle.x + 16, handle.y + 16, 1);
  const target = (await read('innerWidth')) / 2 - moved.width / 2 + 24;
  await mouse('mouseMoved', target, floor, 1);
  await mouse('mouseReleased', target, floor, 0);
  const dropped = await box('#planner form');
  assert(dropped.bottom > floor - 35, 'the composer overlaps the equipped slot');
  assert(
    await read(`{
      const hit = dx => document.elementFromPoint(innerWidth/2+dx, innerHeight-35);
      hit(0)===document.querySelector('canvas') && !!hit(40)?.closest('#planner form')
    }`),
    'the native slot is in front of the HUD and the rest of the composer remains clickable',
  );

  await read('document.querySelector("#planner .immerse").click()');
  await until('document.body.classList.contains("immersive")', 'immersive');
  assert.equal((await box('#planner form')).width, 0);
  assert.equal((await box('#models')).width, 0);
  await keep('editor-immersive');
  await key('Escape', 'Escape', 27);
  await until('!document.body.classList.contains("immersive")', 'restore');
  await key('F8', 'F8', 119);
  assert.equal((await box('#planner aside')).width, 0);
  await key('F8', 'F8', 119);
  assert.equal((await box('#planner form')).y, dropped.y);
  await send('Page.reload', {});
  await wait(900);
  await until('!!document.querySelector("#planner form")', 'planner ready');
  await centered();
  await read('document.querySelector("#planner .emblem").focus()');
  const originX = (await box('#planner form')).x;
  await key('ArrowLeft', 'ArrowLeft', 37);
  assert.equal(originX - (await box('#planner form')).x, 12);
  await key('Home', 'Home', 36);
  await centered();
  assert((await box('#planner form')).y > 350);
  await tab.playable();
  await keep('editor-ready');
  assert.deepEqual(tab.complaints, []);
  for (const width of [1024, 768, 390, 320]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 820,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(150);
    await centered();
    assert(
      await read(
        'document.querySelector("#planner form").scrollWidth <= document.querySelector("#planner form").clientWidth',
      ),
      'toolbar fits at ' + width,
    );
  }
  console.log('PASS centered spawn, drag, hide, restore, reset, resize');
} finally {
  await tab.close();
}
