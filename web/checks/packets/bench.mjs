// Run against the recorded deltas without starting a browser or contacting Roblox.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { describe } from '../../perf.js';

const root = resolve(import.meta.dirname, '../../../out');
const lab = resolve(root, 'packet-lab');
const [tape, label] = process.argv.slice(2);
for (const name of [tape, label])
  assert(name && /^[a-z0-9_-]+$/.test(name), 'bench.mjs tape new-report-name');
const report = resolve(lab, label + '.json');
assert(!existsSync(report), 'choose an unused report name');
const { Trial, exercise } = createRequire(import.meta.url)(resolve(lab, 'packets.js'));
exercise();
const trial = new Trial();
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const dir = resolve(root, 'render-lab', tape);
const raw = readFileSync(resolve(dir, 'manifest.json'));
const m = JSON.parse(raw);
assert(
  m.version === 1 &&
    m.frames === m.entries.length &&
    m.frames === m.prelude + m.warm + m.samples &&
    m.samples > 0,
);
const start = m.frames - m.samples;
const samples = [];
const totals = [0, 0];
const began = performance.now();

function measure(data, sparse, last, testReplay) {
  trial.load(data);
  const t = performance.now();
  const bytes = trial.encode(sparse);
  const sent = performance.now();
  trial.decode(sparse);
  const end = performance.now();
  if (sparse && testReplay) assert(trial.reject_replay(), 'duplicate accepted');
  trial.verify(last);
  return { bytes, encode: sent - t, decode: end - sent, total: end - t };
}

try {
  for (const [i, [hash, len]] of m.entries.entries()) {
    try {
      const data = gunzipSync(readFileSync(resolve(dir, String(i))), {
        maxOutputLength: 128 * 1024 * 1024,
      });
      assert.equal(data.length, len);
      assert.equal(sha(data), hash);
      const pair = [];
      const first = i % 2;
      for (const arm of [first, 1 - first]) {
        pair[arm] = measure(data, !!arm, arm !== first, i === 0 || i === start);
        totals[arm] += pair[arm].bytes;
      }
      if (i >= start) samples.push(pair);
    } catch (e) {
      throw Error('packet ' + i + ': ' + String(e), { cause: e });
    }
  }
} finally {
  trial.free();
}
function summary(arm) {
  const metrics = Object.fromEntries(
    ['bytes', 'encode', 'decode', 'total'].map((key) => [
      key,
      describe(samples.map((pair) => pair[arm][key])),
    ]),
  );
  return {
    ...metrics,
    allBytes: totals[arm],
    windowBytes: samples.reduce((sum, pair) => sum + pair[arm].bytes, 0),
  };
}
const control = summary(0),
  candidate = summary(1);
// A screening result only. End-to-end and visual approval stay in the render lab.
const checks = {
  allPackets: totals[0] === m.entries.reduce((n, entry) => n + entry[1], 0),
  smallerWindow: candidate.windowBytes < control.windowBytes,
  fasterMedian: candidate.total.p50 < control.total.p50,
  tail: candidate.total.p95 <= control.total.p95 * 1.05,
};
const results = {
  screening: Object.values(checks).every(Boolean) ? 'profile-in-game' : 'inspect',
  checks,
  tape,
  manifest: sha(raw),
  wasm: sha(readFileSync(resolve(lab, 'packets_bg.wasm'))),
  node: process.version,
  arch: process.arch,
  checked: m.frames,
  window: m.samples,
  content: m.content,
  control,
  candidate,
  elapsedMs: performance.now() - began,
};
writeFileSync(report, JSON.stringify({ ...results, samples }, null, 2), { flag: 'wx' });
console.log(results);
if (results.screening === 'inspect') process.exitCode = 1;
