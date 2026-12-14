// Run the original suite in a disposable lab. Only correctness cases can share time.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { monitor, quiet } from './host.mjs';
import { verdict, verifyWorkers } from './verdict.mjs';

const [label, jobs = '4', reference] = process.argv.slice(2);
assert(label && /^[a-z0-9_-]+$/.test(label) && /^[1-9]\d*$/.test(jobs), 'suite.mjs label [jobs]');
if (reference) assert(/^[a-z0-9_-]+$/.test(reference), 'invalid snapshot label');
const start = performance.now();
const root = fileURLToPath(new URL('../../', import.meta.url));
const dir = resolve(root, 'out/render-lab', label);
mkdirSync(dir, { mode: 0o700 });
mkdirSync(resolve(dir, 'out/tab'), { recursive: true });
for (const path of ['fixtures', 'out/compare', 'out/models', 'out/relay-cache'])
  symlinkSync(resolve(root, path), resolve(dir, path));
const cwd = resolve(dir, 'web');
mkdirSync(cwd);
const source = reference ? resolve(root, 'out/render-lab', reference, 'web') : resolve(root, 'web');
const hash = createHash('sha256');
for (const f of readdirSync(source, { withFileTypes: true })) {
  if (
    f.isFile()
      ? !reference && !/\.(?:m?js|luau|rbxlx|html|wasm|wasm\.gz)$/.test(f.name)
      : !['addon-check', 'scenarios', 'server', 'tests'].includes(f.name)
  )
    continue;
  const copy = resolve(cwd, f.name);
  cpSync(resolve(source, f.name), copy, { recursive: true });
  const names = f.isFile()
    ? ['']
    : readdirSync(copy, { recursive: true, withFileTypes: true })
        .filter((file) => file.isFile())
        .map((file) => resolve(file.parentPath, file.name).slice(copy.length + 1))
        .sort();
  for (const name of names)
    hash.update(f.name + '/' + name).update(readFileSync(resolve(copy, name)));
}
const fixtureIds = () => {
  const model = process.env.CAR_MODEL || '../out/models/car.rbxm';
  const files = [
    process.env.WORLD || '../fixtures/xget.rbxl',
    process.env.CAR || '../out/compare/place-348095058-v2.rbxl',
    model,
    model + 'x',
  ];
  return files.map((path) => {
    const file = resolve(cwd, path);
    return existsSync(file) ? createHash('sha256').update(readFileSync(file)).digest('hex') : null;
  });
};
const report = {
  fixtures: fixtureIds(),
  jobs: +jobs,
  reference,
  source: hash.digest('hex'),
  setupMs: performance.now() - start,
  stages: {},
};
if (reference) {
  const prior = JSON.parse(readFileSync(resolve(source, '../suite.json')));
  assert.equal(report.source, prior.source, 'snapshot changed');
  if (prior.fixtures) assert.deepEqual(report.fixtures, prior.fixtures, 'fixture changed');
}
const { ROBLOX_OPEN_CLOUD_API_KEY: _, ...env } = process.env;
for (const tier of ['correct', 'timed']) {
  const quietMs = await quiet();
  const t = performance.now();
  const parallel = tier === 'correct' && +jobs > 1;
  const observe = parallel ? ['--import', new URL('./case-logs.mjs', import.meta.url).href] : [];
  const child = spawn(process.execPath, [...observe, 'check.mjs', '--tier', tier], {
    cwd,
    env: { ...env, JOBS: tier === 'correct' ? jobs : '1' },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const result = { stdout: '', stderr: '' };
  for (const key of ['stdout', 'stderr'])
    child[key].setEncoding('utf8').on('data', (chunk) => {
      result[key] += chunk;
    });
  const overlaps = [];
  const timer = setInterval(() => {
    const { otherBrowsers } = monitor(child.pid);
    if (otherBrowsers.length) overlaps.push({ ms: performance.now() - t, otherBrowsers });
  }, 500);
  try {
    result.status = await new Promise((done, fail) => {
      child.once('error', fail);
      child.once('close', done);
    });
  } finally {
    clearInterval(timer);
  }
  const ms = performance.now() - t;
  writeFileSync(resolve(dir, tier + '.log'), result.stdout + result.stderr);
  report.stages[tier] = {
    ms,
    quietMs,
    competing: overlaps.length > 0,
    overlaps,
    ...verdict(tier, result),
  };
  if (parallel) {
    const valid = verifyWorkers(
      (name) => readFileSync(resolve(dir, 'case-' + name + '.json')),
      result.stdout,
    );
    report.stages[tier].workers = valid;
    report.stages[tier].passed &&= valid;
  }
  console.log(tier, ms, result.stdout.trimEnd().split('\n').at(-1));
}
assert.deepEqual(fixtureIds(), report.fixtures, 'fixtures changed during suite');
report.totalMs = performance.now() - start;
report.passed = Object.values(report.stages).every((s) => s.passed && !s.competing);
writeFileSync(resolve(dir, 'suite.json'), JSON.stringify(report, null, 2));
console.log(report.totalMs, report.passed);
if (!report.passed) process.exitCode = 1;
