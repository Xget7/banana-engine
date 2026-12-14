// Verify full coverage against the actual snapshots, independent of completion order.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { verdict, verifyWorkers } from './verdict.mjs';

const root = fileURLToPath(new URL('../../out/render-lab/', import.meta.url));
const labels = process.argv.slice(2);
assert(
  labels.length > 1 &&
    labels.every((s) => /^[a-z0-9_-]+$/.test(s)) &&
    new Set(labels).size === labels.length,
  'suite-report.mjs control repeat [...]',
);
const read = (label, path) => readFileSync(resolve(root, label, path));
const [control] = labels;
const inputs = (label) =>
  readdirSync(resolve(root, label, 'web'), { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => resolve(f.parentPath, f.name).slice(resolve(root, label).length + 1))
    .filter(
      (path) =>
        /^web\/(addon-check|scenarios|server|tests)\//.test(path) ||
        /^web\/[^/]+\.(?:m?js|luau|rbxlx|html|wasm|wasm\.gz)$/.test(path),
    )
    .sort();
const files = inputs(control);
const shots = (label) =>
  readdirSync(resolve(root, label, 'out/tab'))
    .filter((f) => f.endsWith('.png'))
    .sort();
const screenshots = shots(control);
assert(screenshots.length > 0);
let fixtures, referenceErrors;
const rows = [];
let rejectedMutations = 0;
for (const label of labels) {
  const report = JSON.parse(read(label, 'suite.json'));
  const { stages, totalMs, setupMs, jobs } = report;
  assert(report.passed, label + ' did not pass');
  assert.deepEqual(inputs(label), files);
  assert.deepEqual(shots(label), screenshots);
  if (report.fixtures) {
    fixtures ??= report.fixtures;
    assert.deepEqual(report.fixtures, fixtures);
  }
  if (label !== control)
    for (const file of files)
      assert(read(control, file).equals(read(label, file)), file + ' changed in ' + label);
  const errors = [];
  for (const tier of ['correct', 'timed']) {
    const run = stages[tier];
    assert(!run.competing && run.passed);
    const stdout = read(label, tier + '.log').toString();
    const result = verdict(tier, { status: 0, stdout });
    assert(result.passed, label + ' incomplete ' + tier);
    assert.deepEqual(result.cases, run.cases);
    let details = stdout;
    if (tier === 'correct' && jobs > 1) {
      assert(verifyWorkers((name) => read(label, 'case-' + name + '.json'), stdout));
      details = Object.keys(result.cases)
        .map((name) => {
          const worker = JSON.parse(read(label, 'case-' + name + '.json'));
          return worker.stdout;
        })
        .join('\n');
    }
    errors.push(...details.split('\n').filter((s) => s.trimStart().startsWith('known:')));
    if (tier === 'correct') {
      for (const ext of ['.rbxm', '.rbxmx']) {
        const partial = stdout.replace('.rbxm and .rbxmx', ext);
        assert(!verdict(tier, { status: 0, stdout: partial }).passed, 'missing model variant');
        rejectedMutations++;
      }
    }
    // Exercise every case on the real log, even with a misleading positive tally and exit.
    for (const name of Object.keys(result.cases)) {
      for (const replacement of [
        '',
        'FAIL ' + name + ': regression',
        'PASS ' + name + ': skipped: missing fixture',
      ]) {
        const broken = stdout.replace(new RegExp('^PASS ' + name + ': .*', 'm'), replacement);
        assert(
          !verdict(tier, { status: 0, stdout: broken }).passed,
          'accepted ' + name + ' regression',
        );
        rejectedMutations++;
      }
    }
  }
  errors.sort();
  referenceErrors ??= errors;
  assert.deepEqual(errors, referenceErrors, 'known script diagnostics changed for ' + label);
  const elapsed = stages.correct.ms + stages.timed.ms;
  rows.push({
    label,
    jobs,
    totalMs,
    setupMs,
    correctMs: stages.correct.ms,
    timedMs: stages.timed.ms,
    otherMs: totalMs - setupMs - elapsed,
    reduction: 1 - totalMs / (rows[0]?.totalMs ?? totalMs),
  });
}
console.log(
  JSON.stringify(
    {
      files: files.length,
      screenshots: screenshots.length,
      known: referenceErrors.length,
      rejectedMutations,
      rows,
    },
    null,
    2,
  ),
);
