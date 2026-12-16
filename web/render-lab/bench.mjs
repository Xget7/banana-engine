import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { cpus, release, totalmem } from 'node:os';
import { resolve } from 'node:path';
import { openTab, rgba } from '../tab.mjs';
import {
  calibrate,
  compare,
  diagnose,
  imageEvidence,
  pixelDiff,
  stabilityEvidence,
  visibilityEvidence,
} from './gate.mjs';

import { monitor, quiet } from './host.mjs';
import { rejection } from './stop.mjs';

const early = process.env.REJECT_EARLY === '1';
const started = performance.now();
const profile = process.env.PASS_PROBE;
const width = process.env.SERIAL_PACKETS === '1' ? 1 : 4;
if (profile)
  assert(
    ['intact', 'split', 'detail'].includes(profile) && !process.argv[5],
    'pass probes are single-run diagnostics',
  );
const root = resolve('../out/render-lab');
const [fixture, label, base, ...variants] = process.argv.slice(2);
const [candidate] = variants;
const stability = process.env.STABILITY === '1';
const images = process.env.IMAGES === '1';
const screen = process.env.SCREEN === '1';
const upscale = process.env.UPSCALE === '1';
if (upscale)
  assert(screen && candidate, 'upscale needs SCREEN=1, a native control and a candidate');
const throughput = process.env.THROUGHPUT === '1';
if (stability)
  assert(
    !throughput && !images && !screen && !candidate && !profile && !early,
    'STABILITY=1 needs one renderer and no other modes',
  );
if (throughput) assert(!screen && !profile && !images && !early, 'throughput is diagnostic only');
assert(
  throughput ||
    (images
      ? candidate && !screen && !profile && !early
      : screen
        ? !profile && !early
        : variants.length <= 1),
  'use IMAGES=1 with a control and candidates, or SCREEN=1 for a timed series',
);
for (const name of [fixture, label, base, ...variants])
  assert(name && /^[a-z0-9_-]+$/.test(name), 'usage: bench.mjs fixture report base [candidate]');
const tape = resolve(root, fixture);
const report = resolve(root, label + '.json');
assert(!existsSync(report), 'choose a fresh report name');
const hash = (...paths) =>
  paths.reduce((sha, path) => sha.update(readFileSync(path)), createHash('sha256')).digest('hex');
const machine = [process.arch, release(), cpus()[0].model, totalmem()];
const manifest = hash(resolve(tape, 'manifest.json'));
function paging() {
  if (process.platform !== 'darwin') return;
  const stat = execFileSync('vm_stat', { encoding: 'utf8' });
  return Object.fromEntries(
    Array.from(
      stat.matchAll(/^(Swapins|Swapouts|Pageins|Pageouts):\s+(\d+)/gm),
      ([, name, count]) => [name, +count],
    ),
  );
}
const reference = [];
async function run(build, mode) {
  const quietMs = await quiet();
  const before = performance.now();
  const pagingStart = paging();
  const resources = [];
  const draw = resolve(root, build);
  const fingerprint = () => hash(resolve(draw, 'draw.js'), resolve(draw, 'draw_bg.wasm'));
  const binary = fingerprint();
  assert.equal(
    readFileSync(resolve(draw, 'replay.sha256'), 'utf8'),
    binary,
    'unverified replay build',
  );
  const tab = await openTab({
    pagePath: 'bench',
    query: mode,
    early: [
      'window.packetWidth=' + width,
      ...(upscale && runs.length ? ['window.halfScene=true'] : []),
      ...(profile ? ['window.profilePasses=' + JSON.stringify(profile)] : []),
    ],
    focused: true,
    env: {
      ADDON: './render-lab',
      TAPE: tape,
      CAPTURE: '0',
      DRAW: draw,
      RELAY_REPLAY: '1',
      WORLD_PACKS: '',
    },
  });
  let peakKiB = 0,
    peakCpuPct = 0;
  const sample = () => {
    const { rssKiB: rss, cpuPct: cpu, competing } = monitor(tab.chromePid);
    resources.push({ ms: performance.now() - before, rssKiB: rss, cpuPct: cpu, competing });
    peakKiB = Math.max(peakKiB, rss);
    peakCpuPct = Math.max(peakCpuPct, cpu);
  };
  const timer = setInterval(sample, 500);
  try {
    await tab.until('!!window.result', 'replay', 480000);
    const r = await tab.read('window.result');
    if (r.error) throw Error(r.error + ' ' + r.stack);
    sample();
    assert.deepEqual(tab.complaints, []);
    assert.equal(binary, fingerprint());
    assert.equal(r.tape, manifest);
    assert.equal(r.reads, 0);
    if (images) console.log(build, mode, r.checkpoints.length);
    else if (throughput)
      console.log(build, mode, r.pipeline.framesPerSecond, r.submit.p50, r.pipeline.latency.p95);
    else console.log(build, mode, r.wall.p50, r.wall.p95, r.submit.p50, r.gpuMs, peakKiB);
    if (mode === 'full') {
      r.differences = [];
      for (const [i, c] of r.checkpoints.entries()) {
        const png = await tab.read('shots[' + i + '].toDataURL().split(",")[1]');
        const bytes = Buffer.from(png, 'base64');
        const pixels = rgba(bytes);
        assert.equal(createHash('sha256').update(pixels).digest('hex'), c.rgba);
        if ((screen || profile === 'intact') && process.env.SAVE_SHOTS === '1') {
          writeFileSync(resolve(root, `${label}-${runs.length}-${build}-${c.index}.png`), bytes);
        }
        reference[i] ??= pixels;
        r.differences.push(pixelDiff(reference[i], pixels));
      }
    }
    return {
      ...r,
      build,
      binary,
      machine,
      peakKiB,
      peakCpuPct,
      resources,
      quietMs,
      competing: resources.some((s) => s.competing),
      pagingStart,
      pagingEnd: paging(),
      elapsedMs: performance.now() - before,
    };
  } finally {
    clearInterval(timer);
    await tab.close();
  }
}

const runs = [],
  pairs = [];
// Finish the current tab on interruption, including teardown. A cancelled
// comparison is invalid and keeps the completed trials for diagnosis.
let interrupted = false;
const cancel = () => {
  interrupted = true;
};
if (candidate) {
  process.once('SIGINT', cancel);
  process.once('SIGTERM', cancel);
}
let result;
if (stability) {
  for (let i = 0; i < 2; i++) runs.push(await run(base, 'images'));
  result = stabilityEvidence(runs);
} else if (throughput) {
  for (const build of [base, ...variants]) {
    runs.push(await run(build, 'throughput'));
    if (interrupted) break;
  }
  result = { decision: 'diagnostic', outstanding: 2 };
} else if (images) {
  // A second control identifies changes in the unchanged renderer itself.
  for (const build of [base, ...variants, base]) {
    runs.push(await run(build, 'images'));
    if (interrupted) break;
  }
  if (!interrupted) result = imageEvidence(runs);
} else if (screen) {
  // One fresh tab per arm. Every image is compared to the first control
  // on this adapter. Diagnostics cannot bypass the six-pair gate.
  for (const build of [base, ...variants]) {
    const trial = await run(build, 'full');
    runs.push(trial);
    if (interrupted) break;
  }
  result = {
    decision: 'diagnostic',
    comparisons: runs.slice(1).map((r) => {
      if (!upscale) return visibilityEvidence(runs[0], r);
      const control = runs[0];
      assert(!control.competing && !r.competing, 'competing browser during upscale comparison');
      assert.deepEqual(r.adapter, control.adapter);
      assert.equal(r.checkpoints.length, 3);
      for (const [i, c] of r.checkpoints.entries()) {
        const a = control.checkpoints[i];
        assert.equal(a.sceneSize, '1280x812');
        assert.equal(c.sceneSize, '640x406');
        assert.equal(+c.renderScale, 0.5);
        for (const field of [
          'index',
          'camera',
          'scene',
          'samples',
          'lodScale',
          'mainTriangles',
          'shadowTriangles',
        ])
          assert.deepEqual(c[field], a[field], 'upscale mismatch in ' + field);
      }
      return { build: r.build, meanRgbError: r.differences.map((d) => d.meanRgbError) };
    }),
  };
} else if (profile) {
  runs.push(await run(base, 'full'));
  result = { decision: 'diagnostic', profile };
} else if (candidate === base) {
  for (let i = 0; i < 3; i++) {
    runs.push(await run(base, 'full'));
    if (interrupted) break;
    if (early && i < 2 && rejection(runs, pairs)) break;
  }
  if (runs.length === 3) result = calibrate(runs);
} else if (candidate) {
  series: for (let i = 0; i < 6; i++) {
    // AB, BA, AB, BA, AB, BA. Store the two arms in canonical order.
    const pair = [];
    for (const arm of i % 2 ? [1, 0] : [0, 1]) {
      pair[arm] = await run([base, candidate][arm], 'full');
      runs.push(pair[arm]);
      if (interrupted) break series;
    }
    pairs.push(pair);
    if (early && i < 5 && rejection(runs, pairs)) break;
  }
  if (pairs.length === 6) result = compare(pairs);
} else {
  for (const mode of ['full', 'apply', 'half']) runs.push(await run(base, mode));
  result = diagnose([runs]);
}
if (interrupted)
  result = { decision: 'invalid', reason: 'interrupted', partial: true, completed: runs.length };
result ??= {
  decision: 'hold',
  reason: rejection(runs, pairs),
  partial: true,
  completed: runs.length,
};
writeFileSync(
  report,
  JSON.stringify(
    {
      runs,
      result,
      visibility:
        process.env.VISIBILITY === '1'
          ? pairs.map(([control, test]) => visibilityEvidence(control, test))
          : undefined,
      totalMs: performance.now() - started,
    },
    null,
    2,
  ),
  { flag: 'wx' },
);
console.log(result);
if (['invalid', 'hold'].includes(result.decision)) process.exitCode = 1;
