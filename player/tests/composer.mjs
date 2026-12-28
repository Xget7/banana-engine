import assert from 'node:assert/strict';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const tab = await openTab({
  early: [
    `
    const post=Worker.prototype.postMessage;
    Worker.prototype.postMessage=function(data,...args) {
      const result=post.call(this,data,...args);
      if (data?.view) window.lastView=data.view;
      if (data?.query) {
        if (sessionStorage.getItem('fold-on-load')) {
          sessionStorage.removeItem('fold-on-load');
          document.querySelector('#planner [data-do=toggle]').click();
        }
        window.loadingBounds=['#joining > span','canvas'].map(selector=>
          document.querySelector(selector).getBoundingClientRect().toJSON()
        );
      }
      return result;
    };
  `,
  ],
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
  async function loadingCentered() {
    const [loader, canvas] = await read('window.loadingBounds');
    assert(loader.width > 0, 'loading indicator visible during startup');
    const expected = canvas.left + canvas.width / 2;
    const actual = loader.left + loader.width / 2;
    assert(Math.abs(actual - expected) < 1, `loader center expected ${expected}, got ${actual}`);
    assert(await read('document.querySelector("#joining").hidden'), 'loader dismissed on entry');
  }
  console.log('playable', await tab.playable());
  await loadingCentered();
  async function gameCenter(mode = 'expanded') {
    await until(
      "!document.querySelector('#planner aside').getAnimations().length",
      'sidebar slide complete',
    );
    const [width, height] = await read('[innerWidth, innerHeight]');
    const sidebar = await box('#planner aside');
    const canvas = await box('canvas');
    assert.equal(sidebar.left, 0);
    if (mode === 'immersive') assert.equal(sidebar.width, 0);
    else if (mode === 'folded') assert.equal(sidebar.width, width > 920 ? 56 : 0);
    else if (width === 1280) assert.equal(sidebar.width, 288);
    else assert(sidebar.width > 56, 'expanded sidebar');
    assert(
      Math.abs(canvas.left - sidebar.right) < 1,
      `canvas left expected ${sidebar.right}, got ${canvas.left}`,
    );
    assert(Math.abs(canvas.right - width) < 1, 'the game reaches the right edge');
    assert.equal(canvas.top, 0);
    assert.equal(canvas.bottom, height);
    return canvas.left + canvas.width / 2;
  }
  async function shortcuts() {
    assert(
      await read(`{
        const rail=document.querySelector('#planner aside');
        const buttons=['.project .tickets','.project [data-do=models]','.sound','.hide-editor'];
        rail.scrollWidth<=rail.clientWidth && rail.scrollHeight<=rail.clientHeight &&
          buttons.every(selector=>{
            const button=rail.querySelector(selector);
            if (!button?.ariaLabel?.trim() || button.disabled || button.tabIndex<0) return false;
            const bounds=button.getBoundingClientRect();
            return bounds.width>0 && bounds.height>0 && bounds.left>=0 &&
              bounds.right<=rail.getBoundingClientRect().right &&
              button.contains(document.elementFromPoint(bounds.left+bounds.width/2,bounds.top+bounds.height/2));
          })
      }`),
      'compact shortcuts fit and are named, focusable and reachable',
    );
  }
  async function centered(folded = false) {
    const expected = await gameCenter(folded ? 'folded' : 'expanded');
    const selectors = ['#planner form', '#planner .prompt'];
    if (await read("!!document.querySelector('#planner .prompt input:not([hidden])')"))
      selectors.push('#planner .prompt input');
    for (const selector of selectors) {
      const bounds = await box(selector);
      const actual = bounds.x + bounds.width / 2;
      assert(
        Math.abs(actual - expected) < 1,
        `${selector} center expected ${expected}, got ${actual}`,
      );
    }
  }
  await centered();
  const opening = await box('#planner form');
  assert.deepEqual([opening.width, opening.height], [512, 92]);
  assert.equal((await box('#planner .prompt textarea')).height, 40);
  assert.equal((await box('#planner .go')).height, 30);
  assert.equal((await box('#planner .chat-drag .visuals')).height, 28);
  await until("document.querySelector('#planner form').style.clipPath", 'hotbar bounds');
  const slotCenter = () =>
    read(`{
      const canvas=document.querySelector('canvas').getBoundingClientRect();
      const offset=parseFloat(document.querySelector('#planner form').style.getPropertyValue('--slot-shift')) || 0;
      canvas.left+canvas.width/2+offset
    }`);
  assert.equal((await read('innerHeight')) - opening.bottom, 8);
  assert.ok((await slotCenter()) - 30 >= opening.right + 14, 'the Lantern clears the composer');
  const sendStyle = () =>
    read(`{
      const button=document.querySelector('#planner .go');
      const {backgroundColor,color}=getComputedStyle(button);
      [button.disabled,backgroundColor,color]
    }`);
  const idle = await sendStyle();
  assert.ok(idle[0]);
  await read("document.querySelector('#planner .prompt textarea').focus()");
  for (const letter of ['a', ' ', 'b']) {
    const code = letter === ' ' ? 'Space' : 'Key' + letter.toUpperCase();
    const press = { code, key: letter, windowsVirtualKeyCode: letter.toUpperCase().charCodeAt() };
    await send('Input.dispatchKeyEvent', { type: 'keyDown', text: letter, ...press });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...press });
  }
  assert.equal(await read("document.querySelector('#planner .prompt textarea').value"), 'a b');
  await until("!document.querySelector('#planner .go').disabled", 'ready to send');
  await until("!document.querySelector('#planner .go').getAnimations().length", 'send transition');
  const active = await sendStyle();
  assert.notEqual(active[1], idle[1], 'typing visibly activates Send');
  for (const [, fill, ink] of [idle, active]) {
    const luminance = (color) =>
      color
        .match(/\d+/g)
        .slice(0, 3)
        .reduce((sum, value, i) => {
          const c = value / 255;
          return (
            sum +
            [0.2126, 0.7152, 0.0722][i] * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
          );
        }, 0);
    const [dark, light] = [fill, ink].map(luminance).sort((a, b) => a - b);
    assert.ok((light + 0.05) / (dark + 0.05) >= 4.5, 'the arrow contrasts with its fill');
  }
  await send('Input.dispatchKeyEvent', {
    type: 'keyDown',
    code: 'KeyA',
    key: 'a',
    modifiers: 4,
    commands: ['selectAll'],
  });
  await key('Backspace', 'Backspace', 8);
  await read('document.activeElement.blur()');
  for (const folded of [true, false]) {
    const toggle = await box('#planner [data-do=toggle]');
    const x = toggle.left + toggle.width / 2;
    const y = toggle.top + toggle.height / 2;
    await mouse('mousePressed', x, y, 1);
    await mouse('mouseReleased', x, y, 0);
    await until(
      `document.querySelector('#planner').classList.contains('folded')===${folded}`,
      'toggle desktop sidebar',
    );
    await centered(folded);
    if (folded) await shortcuts();
  }
  await read(
    "sessionStorage.setItem('banana.game-brief.v1','A shared park'); sessionStorage.setItem('fold-on-load','1')",
  );
  await send('Page.reload');
  await until("!!document.querySelector('#planner .prompt input:not([hidden])')", 'build input');
  await tab.playable();
  await loadingCentered();
  await centered(true);
  assert.deepEqual(
    await read('window.lastView'),
    await read("[document.querySelector('canvas').clientWidth,innerHeight]"),
    'camera receives the width selected during startup',
  );
  await read("document.querySelector('#planner [data-do=toggle]').click()");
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
  const midpoint = await slotCenter();
  await mouse('mousePressed', handle.x + 16, handle.y + 16, 1);
  const target = midpoint - moved.width / 2 + 24;
  await mouse('mouseMoved', target, floor, 1);
  await mouse('mouseReleased', target, floor, 0);
  const dropped = await box('#planner form');
  assert(dropped.bottom > floor - 35, 'the composer overlaps the equipped slot');
  assert(
    await read(`{
      const hit = dx => document.elementFromPoint(${midpoint}+dx, innerHeight-35);
      hit(0)===document.querySelector('canvas') && !!hit(40)?.closest('#planner form')
    }`),
    'the native slot is in front of the HUD and the rest of the composer remains clickable',
  );

  await read('document.querySelector("#planner .immerse").click()');
  await until('document.body.classList.contains("immersive")', 'immersive');
  assert.equal((await box('#planner form')).width, 0);
  assert.equal((await box('#models')).width, 0);
  await gameCenter('immersive');
  await keep('editor-immersive');
  await key('F8', 'F8', 119);
  await until('!document.body.classList.contains("immersive")', 'restore');
  await gameCenter();
  await key('F8', 'F8', 119);
  await gameCenter('immersive');
  await key('F8', 'F8', 119);
  await gameCenter();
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
  for (const width of [1024, 921, 920, 768, 390, 320]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 820,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(150);
    await centered(width <= 920);
    const form = await box('#planner form');
    const slot = await slotCenter();
    assert(
      (slot - 30 >= form.right + 14 && slot + 30 <= width) || 820 - form.bottom >= 79,
      'the Lantern and composer fit at ' + width,
    );
    assert(
      await read(
        'document.querySelector("#planner form").scrollWidth <= document.querySelector("#planner form").clientWidth',
      ),
      'toolbar fits at ' + width,
    );
  }
  console.log(
    'PASS canvas, loader and composer centering, sidebar, drag, hotbar, immersive, reset, resize',
  );
} finally {
  await tab.close();
}
