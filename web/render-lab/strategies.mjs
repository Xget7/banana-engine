// A screen ranks hypotheses. Only gate.mjs can qualify a build for live trials.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe } from '../perf.js';
import { median, visibilityEvidence } from './gate.mjs';

const arms = [
  'base',
  'flat',
  'hierarchy',
  'indirect',
  'hlod',
  'clusters',
  'shadows',
  'shader',
  'combined',
];
const counters = [
  'occludedInstances',
  'gpuDrivenDraws',
  'hlodGroups',
  'lightReferences',
  'shadowHits',
  'shadowMisses',
  'maplessDraws',
];

function signals(run) {
  assert.equal(run.counters.length, 3);
  return run.counters.map(({ index, stats }, i) => {
    assert.equal(index, run.checkpoints[i].index);
    return Object.fromEntries(
      counters.map((key) => {
        const value = Number(new RegExp(`\\b${key} (\\d+)\\b`).exec(stats)?.[1]);
        assert(Number.isSafeInteger(value), `missing ${key}`);
        return [key, value];
      }),
    );
  });
}

export function summarizeStrategies(reports) {
  const reference = reports[0].runs[0];
  const prefix = reference.build.replace(/-base$/, '');
  const subset = reports[0].runs.length === 6;
  const order = subset ? ['base', 'duo', 'combined', 'combined', 'duo', 'base'] : [...arms, 'base'];
  const expected = order.map((key) => `${prefix}-${key}`);
  const binaries = new Map();
  const samples = new Map(order.map((key) => [key, []]));
  let completeWorld = true;
  for (const { runs, result } of reports) {
    assert.equal(result.decision, 'diagnostic');
    const names = runs.map((r) => r.build);
    assert.deepEqual(names, names[1] === expected[1] ? expected : expected.toReversed());
    for (const run of runs) {
      const key = run.build.slice(prefix.length + 1);
      const evidence = visibilityEvidence(reference, run);
      assert(!evidence.error, evidence.error);
      assert.equal(run.rows.length, run.frames.length);
      const submit = run.rows.map((row) => row.submit);
      assert(submit.every((value) => Number.isFinite(value) && value >= 0));
      assert.deepEqual(describe(submit), run.submit);
      completeWorld &&= evidence.completeWorld;
      if (binaries.has(key))
        assert.equal(binaries.get(key), run.binary, 'binary changed between runs');
      binaries.set(key, run.binary);
      samples.get(key).push({ run, evidence, counters: signals(run) });
    }
  }
  assert.equal(new Set(binaries.values()).size, samples.size, 'each arm needs a distinct build');
  // Collapse repeated tabs within each screen before combining screens.
  const summary = Array.from(samples, ([key, group]) => {
    const mid = (field) => {
      const values = group.map(({ run }) => field(run));
      const count = group.length / reports.length;
      return median(reports.map((_, i) => median(values.slice(i * count, (i + 1) * count))));
    };
    return {
      key,
      binary: binaries.get(key),
      p50: mid((r) => r.wall.p50),
      p95: mid((r) => r.wall.p95),
      submit: mid((r) => r.submit.p50),
      tabs: group.map(({ run }) => run.wall.p50),
      // Compare every tab with the same opening control, even across screens.
      // A disagreement between controls rules out an image stability claim.
      mismatches: group.map(({ evidence }) =>
        evidence.frames.filter((f) => !f.identical).map((f) => f.index),
      ),
      removed: group.map(({ evidence }) =>
        evidence.frames.map((f) => [f.mainRemoved, f.shadowRemoved]),
      ),
      counters: group.map((s) => s.counters),
    };
  });
  return {
    decision: 'diagnostic',
    adapter: reference.adapter,
    tape: reference.tape,
    failed: reference.content.failed,
    completeWorld,
    stableControlImages: summary[0].mismatches.every((indices) => indices.length === 0),
    summary,
  };
}

if (import.meta.main) {
  const files = process.argv.slice(2);
  assert(
    files.length && files.length === new Set(files).size,
    'supply independent screen reports for one adapter',
  );
  console.log(
    JSON.stringify(
      summarizeStrategies(files.map((file) => JSON.parse(readFileSync(file)))),
      null,
      2,
    ),
  );
}
