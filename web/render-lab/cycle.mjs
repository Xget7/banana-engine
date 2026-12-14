// One agent proposal at a time. No shared build, baseline, or deployment is written here.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const [label, base, candidate, small = 'small', large = 'clearview'] = process.argv.slice(2);
for (const name of [label, base, candidate, small, large])
  assert(
    name && /^[a-z0-9_-]+$/.test(name),
    'cycle.mjs label base candidate [small-tape city-tape]',
  );
assert.notEqual(base, candidate);
const root = fileURLToPath(new URL('../../out/render-lab/', import.meta.url));
const bench = fileURLToPath(new URL('./bench.mjs', import.meta.url));
const report = resolve(root, label + '.cycle.json');
const start = performance.now();
const log = { base, candidate, checks: [], decision: 'hold' };
writeFileSync(report, JSON.stringify(log), { flag: 'wx' });
function run() {
  const tapes = [small, large].map((name) =>
    JSON.parse(readFileSync(resolve(root, name, 'manifest.json'))),
  );
  assert.notEqual(tapes[0].world, tapes[1].world, 'two distinct worlds required');
  const incomplete = tapes.flatMap((m, i) =>
    [m.atStart, m.content].some((c) => c.failed !== 0 || c.pending !== 0 || c.cancelled !== 0)
      ? [[small, large][i]]
      : [],
  );
  if (incomplete.length)
    return 'resolve content failures, then capture new tapes for ' + incomplete.join(', ');
  const seal = (name) => readFileSync(resolve(root, name, 'replay.sha256'), 'utf8');
  const a = seal(base),
    b = seal(candidate);
  assert.notEqual(a, b, 'same binary');
  for (const phase of ['calibrate', 'compare']) {
    for (const fixture of [small, large]) {
      const id = [label, phase, fixture].join('-');
      const child = spawnSync(
        process.execPath,
        [bench, fixture, id, base, phase === 'calibrate' ? base : candidate],
        { stdio: 'inherit', env: { ...process.env, REJECT_EARLY: '1' } },
      );
      if (child.error || child.signal || ![0, 1].includes(child.status))
        throw Error('benchmark failed ' + id);
      const { runs, result, totalMs } = JSON.parse(readFileSync(resolve(root, id + '.json')));
      if (child.status !== 0) {
        log.checks.push({ phase, fixture, id, passed: false, result, totalMs });
        return 'inspect ' + id + ' and fix the first failed check before another proposal';
      }
      assert.equal(result.decision, phase === 'calibrate' ? 'calibrated' : 'verify-live');
      assert(runs.every((r) => r.binary === (r.build === base ? a : b)));
      log.checks.push({ phase, fixture, id, passed: true, totalMs, tape: runs[0].tape, result });
      const control = log.checks.find((c) => c.fixture === fixture);
      assert.equal(control.tape, runs[0].tape, 'tape changed during cycle');
    }
  }
  log.decision = 'verify-live';
  return 'run the ordinary build with the live probe and gameplay checks before considering promotion';
}
try {
  log.next = run();
} catch (e) {
  log.next = String(e);
}
log.totalMs = performance.now() - start;
writeFileSync(report, JSON.stringify(log, null, 2));
console.log(log);
if (log.decision !== 'verify-live') process.exitCode = 1;
