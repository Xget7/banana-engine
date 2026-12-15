// A settled content queue can still contain a different scene. Compare counts
// and the simulation binary before attributing timing differences to drawing.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const trials = process.argv.slice(2);
assert(trials.length, 'provide the control trial label, then any candidate labels');
let reference;
for (const trial of trials) {
  assert.match(trial, /^[a-z0-9_-]+$/);
  const path = new URL(`../../../out/load-lab/clearview-spatial-${trial}-1.json`, import.meta.url);
  const run = JSON.parse(readFileSync(path, 'utf8'));
  assert.deepEqual(run.walk.renderScale, [0.5, 0.5]);
  assert.deepEqual(run.walk.lodScale, [1, 1]);
  assert.equal(run.relay.forwarded, 0);
  assert.equal(run.end.pending, 0);
  assert(run.focus && run.walk.zSpan > 1);
  assert.deepEqual(run.complaints, []);
  const {
    build,
    worldId,
    query,
    agent,
    canvas,
    scene,
    end: { requested, failed, cancelled },
  } = run;
  const inputs = { build, worldId, query, agent, canvas, scene, requested, failed, cancelled };
  reference ??= inputs;
  assert.deepEqual(inputs, reference, `${trial} has different walk inputs from ${trials[0]}`);
  console.log(trial, inputs.scene, run.steady, run.gpuFrameMs);
}
