// Match frame indices before timing the voxel pass. A moving volume can
// skip the pass on different frames when CPU work spills across frames.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { matchingPassProbe, median } from './gate.mjs';

export function lightingEvidence(runs) {
  assert(runs.length >= 3, 'bracket candidates with two control tabs');
  const first = runs[0];
  assert.equal(first.binary, runs.at(-1).binary);
  const indices = Array.from({ length: 72 }, (_, i) => i).filter((i) => ![0, 35, 71].includes(i));
  assert(
    runs.some((r) => r.binary !== first.binary),
    'need a distinct candidate',
  );
  for (const r of runs) {
    assert(matchingPassProbe(first, r), 'need matching full-resolution intact pass probes');
    assert.deepEqual(
      r.rows.map((row) => row.index),
      indices,
    );
    for (const row of r.rows) {
      const duration = row.passes.lightVolume;
      assert(
        duration === null || duration === undefined || (Number.isFinite(duration) && duration > 0),
      );
    }
  }
  const common = indices
    .map((_, i) => i)
    .filter((i) => runs.every((r) => r.rows[i].passes.lightVolume > 0));
  assert(common.length > 0, 'no shared light-volume timestamps');
  return {
    decision: 'diagnostic',
    indices: common.map((i) => indices[i]),
    tabs: runs.map(({ build, rows }) => ({
      build,
      fills: rows.filter((r) => 'lightVolume' in r.passes).length,
      rebuilds: rows.reduce((n, r) => n + (r.counts.lightRebuilds ?? 0), 0),
      lightMs: median(common.map((i) => rows[i].passes.lightVolume)),
    })),
  };
}

if (import.meta.main) {
  const runs = process.argv.slice(2).map((file) => {
    const report = JSON.parse(readFileSync(file));
    assert.equal(report.runs.length, 1);
    return report.runs[0];
  });
  console.log(JSON.stringify(lightingEvidence(runs), null, 2));
}
