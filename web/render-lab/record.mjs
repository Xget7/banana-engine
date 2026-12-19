// Run once per fixture. Directory creation is exclusive to preserve the baseline.

import { strict as assert } from 'node:assert';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { observeContent } from '../checks/loading/steady.mjs';
import { openTab } from '../tab.mjs';

const [world, name = world] = process.argv.slice(2);
assert(['small', 'clearview'].includes(world) && /^[a-z0-9_-]+$/.test(name));
const root = resolve('../out/render-lab');
mkdirSync(root, { recursive: true });
const dir = resolve(root, name);
mkdirSync(dir, { mode: 0o700 });
const tab = await openTab({
  pagePath: 'bench',
  query: 'record',
  focused: true,
  early: [
    ...(process.env.TRACE_FAILURES === '1' ? ['window.traceFailures=true'] : []),
    ...(process.env.STABLE_CONTENT === '1' ? [`window.observeContent=${observeContent}`] : []),
  ],
  env: {
    ADDON: './render-lab',
    CAPTURE: '1',
    TAPE: dir,
    WORLD_PACKS: '',
    RELAY_REPLAY: '1',
    CITY: world === 'clearview' ? '1' : '0',
    WORLD: resolve('../fixtures', world === 'small' ? 'xget.rbxl' : 'clearview.rbxl'),
  },
});
try {
  await tab.until('!!window.result', 'recording', 480000);
  const r = await tab.read('result');
  if (r.error) throw Error(r.error + ' ' + r.stack);
  assert.deepEqual(tab.complaints, []);
  const { jobs, ...summary } = r;
  const counts = {};
  for (const job of jobs || []) {
    const key = [job.stage, job.want, job.kind, job.replayMiss ? 'replay-miss' : 'other'].join('/');
    counts[key] = (counts[key] || 0) + 1;
  }
  console.log(dir, summary, counts);
} finally {
  await tab.close();
}
