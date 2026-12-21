import assert from 'node:assert/strict';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';
import { confirmBuild, reviewBuild, watchWorkerCard } from './build-plan.mjs';

const tab = await openTab({
  early: [watchWorkerCard, "sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { WORKER_CARD_TEST: '1', ADDON: '../player', WORLD: world },
});
const { read, keep, send, until } = tab;
const click = (op) => read('document.querySelector("#planner [data-do=' + op + ']").click()');
const key = async (code) => {
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code, key: code.slice(-1).toLowerCase() });
};
const pin = async (x, y, expected) => {
  const rect = await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', {
      type,
      x: rect.left + rect.width * x,
      y: rect.top + rect.height * y,
      button: 'left',
      clickCount: 1,
    });
  await until(
    'document.querySelector(".sites span").textContent.includes(' + JSON.stringify(expected) + ')',
    'pin ' + expected,
    10000,
  );
};
try {
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
  });
  await until(
    'document.querySelector("#joining.city .mascot") && document.querySelector("#joining").offsetWidth===innerWidth && document.querySelector("#joining").offsetHeight===innerHeight',
    'full-screen city loading',
  );
  const animated = 'document.querySelector("#joining").getAnimations({subtree:true}).length';
  await until(animated + '>0', 'animated loader');
  await keep('city-loading');
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  await until('!document.querySelector("#joining").hidden && ' + animated + '===0', 'quiet loader');
  await send('Emulation.setEmulatedMedia', { features: [] });
  console.log('first frame', await tab.firstFrame());
  assert.equal(await read('document.querySelectorAll(".roster button").length'), 0);
  await tab.playable();
  assert(await read('document.querySelector("#joining").hidden'));
  assert.equal(await read(animated), 0);
  await key('KeyQ');
  await pin(0.71, 0.54, '1 point selected');
  await reviewBuild(tab, 'tree', ['tree'], true);
  await click('clear');
  await until('!workerCard.rect', 'clearing the pin retires its plan', 3000);
  await key('KeyM');
  await pin(0.35, 0.54, '1/2');
  await pin(0.71, 0.54, '2 points');
  await keep('city-points');
  await reviewBuild(tab, 'bench and tree', ['bench', 'tree'], true);
  await confirmBuild(tab);
  await until(
    'document.querySelector(".sites").hidden&&document.querySelectorAll(".roster .building").length===2',
    'two jobs',
  );
  assert(await read('document.querySelector(".sites").offsetHeight===0'));
  assert(
    await read('!performance.getEntriesByType("resource").some(r=>r.name.endsWith("/opening"))'),
  );
  await click('all');
  await until('document.querySelector(".count").textContent.includes("paused")', 'pause');
  await click('toggle');
  await wait(500);
  await keep('city-blueprints');
  assert.deepEqual(tab.complaints, []);
  console.log('PASS loading, Q, clear, M, 2 pins, batch assignment, blueprints');
} finally {
  console.log(
    await read(
      'document.querySelector(".sites")?.innerText+" "+document.querySelector("#planner output")?.innerText',
    ),
    tab.complaints.slice(-3),
  );
  await tab.close();
}
