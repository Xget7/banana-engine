// Enter Clearview during streaming and verify that the scene accepts input.
// Replay existing lab data and use the real city overlay.
import { strict as assert } from 'node:assert';
import { resolve } from 'node:path';
import { openTab } from '../../tab.mjs';

const tab = await openTab({
  focused: true,
  env: { ADDON: '../player', WORLD: resolve('../fixtures/clearview.rbxl'), RELAY_REPLAY: '1' },
});
try {
  await tab.firstFrame();
  await tab.until('rookLoad.state==="partial" && joining.hidden', 'automatic entry', 90000);
  const entered = await tab.read(`(()=>{
    const bar=document.querySelector('#world-progress progress');
    return {...rookLoad, percent:bar.value, visible:bar.offsetWidth>0,
      interactive:getComputedStyle(bar).pointerEvents==='none'};
  })()`);
  assert(entered.visible && entered.interactive && entered.pending > 0 && !entered.readyMs);
  assert(entered.loadedAtEntry >= 440);
  assert.equal(
    entered.percent,
    Math.min(99, Math.floor((100 * (entered.requested - entered.pending)) / entered.requested)),
  );
  await tab.keep('loading-partial');
  for (const type of ['keyDown', 'keyUp'])
    await tab.send('Input.dispatchKeyEvent', {
      type,
      key: 'q',
      code: 'KeyQ',
      windowsVirtualKeyCode: 81,
    });
  await tab.until(
    'document.querySelector("canvas").classList.contains("pointing")',
    'placement during streaming',
  );
  await tab.read('document.querySelector("[data-do=clear]").click()');
  await tab.until(
    '!document.querySelector("#world-progress") || document.querySelector("#world-progress progress").value > ' +
      entered.percent,
    'progress advances',
    90000,
  );
  await tab.playable();
  const done = await tab.read(
    '({...rookLoad.atReady,hidden:joining.hidden,warned:!!document.getElementById("load-warning").textContent})',
  );
  assert(done.hidden && done.pending === 0 && done.readyMs > entered.enteredMs);
  assert.equal(await tab.read('!!document.querySelector("#world-progress")'), false);
  assert.equal(done.warned, !!(done.failed || done.cancelled));
  assert.deepEqual(tab.complaints, []);
  console.log(
    JSON.stringify({
      pendingAtEntry: entered.pending,
      enteredMs: entered.enteredMs,
      readyMs: done.readyMs,
      state: done.state,
      failed: done.failed,
    }),
  );
} finally {
  await tab.close();
}
