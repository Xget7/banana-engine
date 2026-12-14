// Exercise focus changes on a real tab in a separate run from timed samples.
import { strict as assert } from 'node:assert';
import { openTab } from '../../tab.mjs';

const tab = await openTab({
  focused: true,
  env: { RELAY_REPLAY: '1' },
  query: 'play&workers=auto&covered=stage',
});
try {
  const pool = () => tab.read('window.rookLoad.pool');
  const focus = (enabled) => tab.send('Emulation.setFocusEmulationEnabled', { enabled });
  await tab.until('window.rookLoad?.pool?.completed > 0', 'a worker result', 30000);
  const active = await pool();
  assert(active.focused && active.capacity >= 2);
  await focus(false);
  await tab.until('!document.hasFocus() && window.rookLoad.pool.focused===false', 'reduced budget');
  const reduced = await pool();
  assert.equal(reduced.limit, 1);
  await focus(true);
  await tab.until(
    'document.hasFocus() && window.rookLoad.pool.focused && window.rookLoad.pool.limit>=2',
    'foreground budget',
  );
  await tab.until('window.rookLoad.readyMs!=null', 'settled');
  const resumed = await pool();
  assert.equal(resumed.active, 0);
  assert.equal(resumed.failedWorkers, 0);
  assert(resumed.completed >= 2 && resumed.workersUsed >= 2);
  assert.deepEqual(tab.complaints, []);
  console.log(JSON.stringify({ active, reduced, resumed }));
} finally {
  await tab.close();
}
