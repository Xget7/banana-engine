// Evaluate the locked promotion criteria against actual benchmark output.

import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const folder = fileURLToPath(new URL('../../../out/load-lab/', import.meta.url));
const [control = 'replay', candidate = 'full'] = process.argv.slice(2);
assert.notEqual(control, candidate);
const runs = (label) =>
  [1, 2, 3].map((n) => {
    const id = 'clearview-' + label + '-' + n;
    const r = JSON.parse(readFileSync(resolve(folder, id + '.json')));
    assert.equal(r.id, id);
    assert(
      r.replay &&
        r.focus &&
        r.hidden &&
        !r.early &&
        r.submitsAtReady > 0 &&
        r.fence >= r.atReady.readyMs,
      id,
    );
    assert(r.steady.n >= 30 && r.steady.p95 > 0 && r.picture[0] > 1000 && r.scene, id);
    assert.equal(r.atReady.pending, 0);
    assert.equal(r.atReady.requested, r.atReady.completed + r.atReady.cancelled);
    assert(r.atReady.firstFrameMs < r.atReady.readyMs);
    assert.equal(r.relay.forwarded, 0, 'relay cold on ' + id);
    assert.deepEqual(r.complaints, []);
    return r;
  });
const a = runs(control),
  b = runs(candidate);
const identical = (xs, field) =>
  assert.equal(new Set(xs.map((r) => JSON.stringify(r[field]))).size, 1, field);
for (const field of ['agent', 'worldId', 'canvas', 'cores', 'draw']) identical([...a, ...b], field);
for (const field of ['build', 'query']) for (const group of [a, b]) identical(group, field);
assert(a[0].query !== b[0].query || a[0].build !== b[0].build, 'same mode');
const median = (values) => values.sort((x, y) => x - y)[1];
function summarize(xs) {
  return {
    readyMs: median(xs.map((r) => r.atReady.readyMs)),
    p95: median(xs.map((r) => r.steady.p95)),
    initialFailures: Math.max(...xs.map((r) => r.atReady.failed + r.atReady.cancelled)),
    initialCompleted: Math.min(...xs.map((r) => r.atReady.completed - r.atReady.failed)),
    failures: Math.max(...xs.map((r) => r.end.failed + r.end.cancelled)),
    completed: Math.min(...xs.map((r) => r.end.completed - r.end.failed)),
  };
}
const before = summarize(a),
  after = summarize(b);
const gain = 1 - after.readyMs / before.readyMs,
  tail = after.p95 / before.p95 - 1;
// A changing scene can be perfectly valid gameplay. Without a stable
// reference it cannot prove that all objects survived, so fail closed.
const scenes = [...new Set([...a, ...b].map((r) => r.scene))];
const checks = {
  enoughGain: gain >= 0.2,
  stableFrames: tail <= 0.1,
  comparableScene: scenes.length === 1,
  noNewFailures:
    after.failures <= before.failures && after.initialFailures <= before.initialFailures,
  noLostCompletions:
    after.completed >= before.completed && after.initialCompleted >= before.initialCompleted,
  workers: b.every((r) => r.atReady.pool?.overlap && r.atReady.pool.failedWorkers === 0),
  warmBlocks: b.every((r) => r.atReady.packs?.hits > 0 && r.atReady.packs.failures === 0),
  covered: b.every((r) => r.atReady.staged > 0),
};
const pass = Object.values(checks).every(Boolean);
console.log(
  JSON.stringify({ control, candidate, before, after, gain, tail, scenes, checks, pass }, null, 2),
);
if (!pass) process.exitCode = 1;
