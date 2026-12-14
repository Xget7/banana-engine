// Optional integration test for a world that streams for more than 15 seconds.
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
  await tab.until(
    'document.querySelector("#joining>button")?.hidden===false && !joining.hidden',
    'partial entry offered',
    90000,
  );
  const before = await tab.read('({...rookLoad,visible:!joining.hidden})');
  assert(before.visible && before.pending > 0 && !before.readyMs);
  await tab.keep('loading-partial');
  const entered = await tab.read(
    '(()=>{document.querySelector("#joining>button").click();return {...rookLoad,hidden:joining.hidden}})()',
  );
  assert(entered.hidden && entered.state === 'partial' && !entered.readyMs);
  assert(entered.enteredMs - entered.firstFrameMs >= 15000);
  await tab.playable();
  const done = await tab.read(
    '({...rookLoad.atReady,hidden:joining.hidden,warning:!document.getElementById("load-warning").hidden})',
  );
  assert(done.hidden && done.pending === 0 && done.readyMs > entered.enteredMs);
  assert.equal(done.warning, !!(done.failed || done.cancelled));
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
