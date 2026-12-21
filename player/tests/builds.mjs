import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';
import {
  confirmBuild,
  inspectShots,
  inspectWorkerCard,
  pressWorkerAction,
  reviewBuild,
  watchWorkerCard,
} from './build-plan.mjs';

const tab = await openTab({
  early: [watchWorkerCard, "sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { WORKER_CARD_TEST: '1', ADDON: '../player', WORLD: world },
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
const chatStates = (...states) =>
  until(
    `Array.from(document.querySelectorAll('#planner .chat-history .build-message'),
      row=>row.offsetHeight && row.innerText.includes(row.dataset.state) && row.dataset.state)
      .sort().join(',')===${JSON.stringify(states.sort().join(','))}`,
    `build replies show ${states.join(' and ')}`,
    3000,
  );
async function narrow() {
  await tab.send('Emulation.setDeviceMetricsOverride', {
    width: 320,
    height: 568,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await until("document.querySelector('canvas').width===320", 'narrow scene');
}
async function desktop() {
  await tab.send('Emulation.clearDeviceMetricsOverride');
  await until(
    "!document.querySelector('#planner').classList.contains('folded')",
    'desktop workspace',
  );
}
async function previewShot(n) {
  const shot = (await inspectShots(tab))['Shot' + n];
  const before = await read('buildCommands.length');
  await pressWorkerAction(tab, 'Shot' + n);
  await until(
    "workerCard.buttons?.['close-shot'] && workerCard.shots?.Preview && workerCard.loaded===1",
    'open preview ' + n,
    5000,
  );
  const {
    shots: { Preview: large },
  } = await inspectWorkerCard(tab);
  assert.equal(large.image, shot.image);
  assert.deepEqual(large.rect, shot.rect);
  assert(large.width > shot.width && large.height > shot.height);
  await pressWorkerAction(tab, 'close-shot');
  await until(
    "!workerCard.buttons?.['close-shot'] && workerCard.buttons?.Shot1",
    'return to the worker plan',
    3000,
  );
  assert.equal(await read('buildCommands.length'), before);
}
async function inspectResult(kind) {
  await until(
    `workerCard.id>0 && workerJobs[workerCard.id]?.status==='review' && workerCard.buttons?.['check-result']`,
    'review opens on the finished worker',
    5000,
  );
  const card = await inspectWorkerCard(tab);
  if (kind) assert.equal(card.kind, kind);
  assert.equal(card.cost, '0 credits');
  for (const action of ['dismiss', 'edit', 'accept', 'reject'])
    assert(card.buttons[action + '-result']);
  const job = await read('window.beforeCheck=workerJobs[workerCard.id]');
  assert.equal(job.kind, card.kind);
  assert.equal(job.turn, card.turn);
  assert.equal(job.anchor.length, 3);
  assert(job.anchor.every(Number.isFinite));
  await pressWorkerAction(tab, 'check-result');
  await until(
    `workerJobs[${job.id}]!==beforeCheck && workerJobs[${job.id}]?.checked===true &&
      workerCard.id===${job.id} && workerCard.checked===true`,
    'the server verifies this worker’s parts and the card reports success',
    5000,
  );
  assert.equal(await read('workerCard.checkText'), 'All parts verified');
  return job.id;
}

async function reviewResults() {
  await reviewBuild(tab, 'Plant a tree', ['tree']);
  await confirmBuild(tab);
  await count('review', 1);
  const tree = await inspectResult('tree');
  await pressWorkerAction(tab, 'edit-result');
  await pressWorkerAction(tab, 'choose-bench');
  await until(
    "workerCard.buttons?.['replace-result'] && workerCard.title==='Park bench'",
    'review bench replacement',
  );
  await previewShot(4);
  assert.equal(await read(`workerJobs[${tree}].status`), 'review');
  await pressWorkerAction(tab, 'replace-result');
  await count('building', 1);
  assert.equal(await read(`workerJobs[${tree}].status`), 'removed');
  await count('review', 1);
  const bench = await inspectResult('bench');
  await pressWorkerAction(tab, 'accept-result');
  await until(`workerJobs[${bench}].status==='kept' && !workerCard.rect`, 'accept from the worker');
  await press('builds');
  await count('kept', 1);
  await press('select');
  await press('remove');
  await count('kept', 0);

  await reviewBuild(tab, 'Street lights', ['lights']);
  await confirmBuild(tab);
  await count('review', 1);
  const lights = await inspectResult('lights');
  await pressWorkerAction(tab, 'reject-result');
  await until(
    `workerJobs[${lights}].status==='removed' && !workerCard.rect`,
    'reject from the worker',
  );
  await count('review', 0);
}
try {
  await tab.playable();
  assert.equal(await read('document.querySelector("#planner .first-game")'), null);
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
  await reviewBuild(tab, 'Build a path', ['path']);
  for (let n = 1; n <= 4; n++) await previewShot(n);
  assert(await read("document.querySelector('#planner .go').disabled"));
  for (const type of ['keyDown', 'keyUp'])
    await tab.send('Input.dispatchKeyEvent', {
      type,
      key: 'Enter',
      code: 'Enter',
      windowsVirtualKeyCode: 13,
    });
  assert.deepEqual(await read('buildCommands'), []);
  await pressWorkerAction(tab, 'edit-plan');
  await until(
    `{
      const field=document.querySelector('#planner input');
      !workerCard.rect && document.activeElement===field &&
        field.value==='Build a path' && field.selectionStart===0 && field.selectionEnd===field.value.length
    }`,
    'edit selects the unsubmitted command',
    3000,
  );
  await reviewBuild(tab, 'Street lights', ['lights']);
  await pressWorkerAction(tab, 'dismiss-plan');
  await until('!workerCard.rect', 'cancel the second proposal', 3000);
  assert.equal(await read("document.querySelector('#planner input').value"), 'Street lights');
  await reviewBuild(tab, 'Build a bench', ['bench']);
  for (const type of ['keyDown', 'keyUp'])
    await tab.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape' });
  await until('!workerCard.rect', 'escape leaves the proposal', 3000);
  assert.equal(await read("document.querySelector('#planner input').value"), 'Build a bench');
  await reviewBuild(tab, 'Build a tree', ['tree']);
  await read("document.querySelector('#planner input').select()");
  await tab.send('Input.insertText', { text: 'Build a bench' });
  await until('!workerCard.rect', 'changing the draft retires the plan', 3000);
  await reviewBuild(tab, 'Build a tree and a bench', ['tree', 'bench']);
  assert.deepEqual(await read('buildCommands'), []);
  const turn = await read('proposed[2]');
  assert(Number.isSafeInteger(turn) && turn > 0);
  assert.deepEqual(await read('proposed'), ['propose', 'tree,bench', turn]);
  await narrow();
  await inspectWorkerCard(tab);
  await previewShot(1);
  await confirmBuild(tab);
  await desktop();
  await count('building', 2);
  assert.deepEqual(await read('buildCommands'), [['build', 'tree,bench', turn]]);
  await chatStates('Building', 'Building');
  assert.deepEqual(
    await read("Array.from(document.querySelectorAll('.creator-message p'),p=>p.innerText)"),
    ['Build a tree and a bench'],
  );
  assert(
    await read(`Array.from(document.querySelectorAll('.build-message')).every(row =>
      row.offsetWidth===document.querySelector('.creator-message').offsetWidth)`),
    'each build reply spans the width of the creator message',
  );
  assert.deepEqual(
    await read("Array.from(document.querySelectorAll('.build-message strong'),b=>b.innerText)"),
    ['Potted tree', 'Park bench'],
  );
  assert.equal(await read("document.querySelector('.chat-target')"), null);
  assert.equal(await read('document.querySelector("#planner .first-game")'), null);
  await press('all');
  await until('document.querySelector(".count").textContent==="All paused"', 'paused');
  await chatStates('Paused', 'Paused');
  await read("document.querySelector('.lift').click()");
  await until("!document.querySelector('.chat-history')", 'collapse build activity');
  await press('all');
  await until('document.querySelector(".count").textContent==="2 building"', 'resumed');
  assert.equal(await read("document.querySelector('.lift').ariaExpanded"), 'false');
  await read("document.querySelector('.lift').click()");
  await chatStates('Building', 'Building');
  await keep('builds-working');
  await narrow();
  await count('review', 2);
  await inspectResult();
  await pressWorkerAction(tab, 'dismiss-result');
  await until('!workerCard.rect', 'close worker review without removing a build');
  await desktop();
  await count('review', 2);
  await read("document.querySelector('.lift[aria-expanded=false]')?.click()");
  await chatStates('Ready', 'Ready');
  await press('select');
  await press('test');
  await until('document.querySelector(".task").innerText.includes("All parts verified")', 'test');
  await keep('builds-review');
  await press('edit');
  await press('replace');
  await count('building', 1);
  await chatStates('Building', 'Ready');
  await count('review', 2);
  await press('select');
  await press('accept');
  await until('document.querySelector("[data-do=builds] span").textContent==="1"', 'accepted');
  await chatStates('Accepted', 'Ready');
  await press('select');
  await press('remove');
  await count('review', 0);
  await press('builds');
  await count('kept', 1);
  await press('select');
  await press('remove');
  await count('kept', 0);
  await chatStates('Removed', 'Removed');
  assert(await read('document.querySelector("#planner .builds").hidden'));
  await reviewResults();
  assert.equal(
    await read(
      'performance.getEntriesByType("resource").filter(e=>e.name.includes("/api/")).length',
    ),
    0,
  );
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS edit and cancel before confirmation, local builds, pause, in-game and sidebar review, edit, accept, reject, undo',
  );
} finally {
  await tab.close();
}
