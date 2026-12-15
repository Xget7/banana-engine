// Compare the camera pass after identical frustum and LOD selection.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { imageEvidence } from '../gate.mjs';

function hidden(run, index) {
  const row = run.counters[index];
  assert.equal(row.index, index);
  const count = Number(/\boccludedInstances (\d+)\b/.exec(row.stats)?.[1]);
  assert(Number.isSafeInteger(count), 'missing occlusion counter');
  return count;
}

export function summarizeOcclusion(runs) {
  assert.equal(runs.length, 3);
  const [control, candidate, repeat] = runs;
  const evidence = imageEvidence(runs);
  assert.equal(evidence.decision, 'diagnostic', evidence.reason);
  assert(evidence.candidates[0].exactImages, 'unstable control, changed settings or changed RGBA');
  assert.deepEqual(evidence.control.geometry, [], 'unstable control geometry');
  let submitted = 0;
  let removed = 0;
  let rejected = 0;
  let affected = 0;
  for (const [i, frame] of control.checkpoints.entries()) {
    const next = candidate.checkpoints[i];
    assert.equal(next.shadowTriangles, frame.shadowTriangles, 'shadow submission changed');
    assert.equal(hidden(control, i), 0);
    assert.equal(hidden(repeat, i), 0);
    const count = hidden(candidate, i);
    const before = Number(frame.mainTriangles);
    const after = Number(next.mainTriangles);
    assert(Number.isSafeInteger(before) && Number.isSafeInteger(after) && before >= after);
    const saved = before - after;
    assert.equal(saved > 0, count > 0, 'triangle reduction must come from occlusion');
    submitted += before;
    removed += saved;
    rejected += count;
    if (count) affected++;
  }
  const frames = control.checkpoints.length;
  return {
    completeWorld: evidence.completeWorld,
    frames,
    framesWithOcclusion: affected,
    meanRejectedSlots: rejected / frames,
    meanTrianglesBefore: submitted / frames,
    meanTrianglesRemoved: removed / frames,
    fractionRemoved: removed / submitted,
  };
}

if (import.meta.main) {
  const { runs } = JSON.parse(readFileSync(process.argv[2], 'utf8'));
  console.log(JSON.stringify(summarizeOcclusion(runs), null, 2));
}
