import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const tab = await openTab({
  early: ["sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { ADDON: '../player', WORLD: world },
});
const { read, keep, until } = tab;
const control = (action) => 'document.querySelector(\'#planner [data-do="' + action + '"]\')';
const press = async (action) => {
  await until(control(action) + '!==null', action);
  await read(control(action) + '.click()');
};
const count = async (status, n) =>
  until(
    'document.querySelectorAll("#planner .roster .' + status + '").length===' + n,
    status + ' ' + n,
    60000,
  );
try {
  await tab.playable();
  assert.equal(await read('document.querySelectorAll("#planner .roster button").length'), 0);
  assert.equal(await read('document.querySelector("#planner select")'), null);
  assert.equal(await read('document.querySelector("#planner .ai")'), null);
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
  await read(
    'document.querySelector("#planner input").value="Build a tree and a bench";document.querySelector("#planner form").requestSubmit()',
  );
  await count('building', 2);
  assert.deepEqual(
    await read(
      `Array.from(document.querySelectorAll('#planner aside .game-stages li[aria-current="step"]'), item=>item.dataset.stage)`,
    ),
    ['build'],
  );
  await press('all');
  await until('document.querySelector(".count").textContent==="All paused"', 'paused');
  await press('all');
  await until('document.querySelector(".count").textContent==="2 building"', 'resumed');
  await keep('builds-working');
  await count('review', 2);
  await press('select');
  await press('test');
  await until('document.querySelector(".task").innerText.includes("All parts verified")', 'test');
  await keep('builds-review');
  await press('edit');
  await press('replace');
  await count('building', 1);
  await count('review', 2);
  await press('select');
  await press('accept');
  await until('document.querySelector("[data-do=builds] span").textContent==="1"', 'accepted');
  await press('select');
  await press('remove');
  await count('review', 0);
  await press('builds');
  await count('kept', 1);
  await press('select');
  await press('remove');
  await count('kept', 0);
  assert(await read('document.querySelector("#planner .builds").hidden'));
  assert.equal(
    await read(
      'performance.getEntriesByType("resource").filter(e=>e.name.includes("/api/")).length',
    ),
    0,
  );
  assert.deepEqual(tab.complaints, []);
  console.log('PASS empty start, local builds, pause, review, edit, accept, reject, undo');
} finally {
  await tab.close();
}
