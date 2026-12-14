// Re-evaluate complete historical trials. A prefix can estimate saved work,
// but only measurements including browser teardown report real elapsed time.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { calibrate, compare, median } from './gate.mjs';
import { rejection } from './stop.mjs';

function summary(runs) {
  const mid = (fn) => median(runs.map(fn));
  const medians = runs.map((r) => r.wall.p50);
  return {
    build: runs[0].build,
    width: runs[0].width,
    firstMs: runs[0].elapsedMs,
    repeatMs: median(runs.slice(1).map((r) => r.elapsedMs)),
    phaseMs: Object.fromEntries(
      Object.keys(runs[0].phases).map((k) => [k, mid((r) => r.phases[k])]),
    ),
    wall: median(medians),
    p95: mid((r) => r.wall.p95),
    submit: mid((r) => r.submit.p50),
    wait: mid((r) => r.wait.p50),
    peakMiB: Math.max(...runs.map((r) => r.peakKiB)) / 1024,
    spread: Math.max(...medians) / Math.min(...medians),
  };
}
function inspect(file) {
  const report = JSON.parse(readFileSync(file));
  const { runs, totalMs, result } = report;
  assert([3, 12].includes(runs.length), 'need complete calibration or comparison');
  const paired = runs.length === 12;
  const pairs = [];
  let prefix;
  for (let i = 0; i < runs.length; i += paired ? 2 : 1) {
    if (paired) pairs.push(i % 4 ? [runs[i + 1], runs[i]] : [runs[i], runs[i + 1]]);
    const n = i + (paired ? 2 : 1);
    if (n === runs.length) break;
    const seen = runs.slice(0, n);
    const reason = rejection(seen, pairs);
    if (!prefix && reason)
      prefix = { reason, tabs: n, tabMs: seen.reduce((sum, r) => sum + r.elapsedMs, 0) };
  }
  const decision = paired ? compare(pairs) : calibrate(runs);
  assert.deepEqual(decision, result);
  assert.notEqual(decision.decision, 'invalid');
  if (prefix) assert.equal(decision.decision, 'hold');
  const arms = paired ? [0, 1].map((i) => summary(pairs.map((p) => p[i]))) : [summary(runs)];
  return { file, totalMs, arms, prefix, decision };
}
console.log(JSON.stringify(process.argv.slice(2).map(inspect), null, 2));
