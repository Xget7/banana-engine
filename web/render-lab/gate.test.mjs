import assert from 'node:assert/strict';
import test from 'node:test';
import { describe } from '../perf.js';
import {
  calibrate,
  compare,
  diagnose,
  imageEvidence,
  pixelDiff,
  stabilityEvidence,
  visibilityEvidence,
} from './gate.mjs';
import { lightingEvidence } from './lighting.mjs';
import { summarizeLive } from './live.mjs';
import { rejection } from './stop.mjs';
import { summarizeStrategies } from './strategies.mjs';
import { summarizeOcclusion } from './visibility/occlusion.mjs';

function trial(time = 20, mode = 'full', binary = 'a') {
  const content = { pending: 0, failed: 0, cancelled: 0, requested: 3 };
  const frames = Array(69).fill(time);
  return {
    mode,
    binary: binary.repeat(64),
    tape: 'c'.repeat(64),
    machine: ['arm64'],
    adapter: ['metal'],
    threads: 12,
    browser: 'test',
    peakKiB: 1024,
    inputBytes: 40,
    tapeBytes: 30,
    reads: 0,
    content,
    atStart: { ...content },
    frames,
    wall: describe(frames),
    gpuMs: time / 2,
    submit: describe([1]),
    checkpoints: [0, 35, 71].map((index) => ({
      index,
      rgba: '0'.repeat(64),
      camera: [0, 1, 2],
      scene: 'parts 1 meshes 2 lights 3',
      samples: 4,
      lodScale: 1,
      renderScale: 1,
      mainTriangles: 50,
      shadowTriangles: 21,
      particles: 0,
      sceneSize: mode === 'half' ? '640x406' : '1280x812',
    })),
  };
}
const pairs = () => Array.from({ length: 6 }, () => [trial(), trial(16, 'full', 'b')]);
test('only a reproducible gain advances to real gameplay', () => {
  assert.equal(compare(pairs()).decision, 'verify-live');
  assert.equal(compare(pairs().slice(1)).decision, 'invalid');
  assert.equal(calibrate([trial(), trial(), trial()]).decision, 'calibrated');
  assert.equal(calibrate([trial(), trial(15), trial()]).decision, 'hold');
});
for (const [name, change] of Object.entries({
  instrumented: (r) => {
    r.profile = 'split';
  },
  competing: (r) => {
    r.competing = true;
  },
  preload: (r) => {
    r.width = 4;
  },
  pixels: (r) => {
    r.checkpoints[1].rgba = 'f'.repeat(64);
  },
  inventory: (r) => {
    r.checkpoints[0].scene = 'parts 1 meshes 2 lights 2';
  },
  scale: (r) => {
    r.checkpoints[0].renderScale = 0.5;
  },
  camera: (r) => {
    r.checkpoints[2].camera[1] = 5;
  },
  input: (r) => {
    r.tape = 'd'.repeat(64);
  },
  adapter: (r) => {
    r.adapter = ['other'];
  },
  degraded: (r) => {
    r.content.failed = 1;
  },
  streaming: (r) => {
    r.content.pending = 2;
  },
  memory: (r) => {
    r.peakKiB *= 2;
  },
  network: (r) => {
    r.reads = 1;
  },
  missing: (r) => {
    r.frames.pop();
  },
  tail: (r) => {
    r.frames.fill(40, 64);
    r.wall = describe(r.frames);
  },
  noise: (r) => {
    r.frames.fill(13);
    r.wall = describe(r.frames);
  },
  duplicate: (r) => {
    r.binary = 'a'.repeat(64);
  },
  slower: (r) => {
    r.frames.fill(21);
    r.wall = describe(r.frames);
  },
})) {
  test('block ' + name, () => {
    const data = pairs();
    change(data[3][1]);
    const full = compare(data).decision;
    assert.notEqual(full, 'verify-live');
    const stopped = prefix(data);
    assert.notEqual(stopped ?? full, 'verify-live');
    if (['pixels', 'inventory', 'camera', 'noise', 'tail', 'slower'].includes(name))
      assert.equal(stopped, 'hold');
    if (name === 'memory') assert.equal(stopped, undefined);
  });
}
test('a broken baseline never certifies a candidate', () => {
  const data = pairs();
  for (const r of data.flat()) r.atStart.failed = 1;
  assert.equal(compare(data).checks.completeWorld, false);
  assert.equal(compare(data).decision, 'hold');
});
test('diagnose pixel pressure only on repeated and matched controls', () => {
  const data = Array.from({ length: 3 }, () => [trial(), trial(2, 'apply'), trial(12, 'half')]);
  assert.equal(diagnose(data).decision, 'probe-pixel-cost');
  data[0][2].gpuMs = null;
  assert.equal(diagnose(data).decision, 'probe-draw-and-queue');
  data[1][0].checkpoints[2].rgba = 'f'.repeat(64);
  assert.equal(diagnose(data).decision, 'repeat');
  data[0][1].checkpoints[0].scene = 'parts 2 meshes 2 lights 3';
  assert.equal(diagnose(data).decision, 'invalid');
});
test('count changed pixels once per pixel and include alpha', () => {
  assert.deepEqual(pixelDiff([0, 0, 0, 0, 1, 1, 1, 1], [0, 0, 0, 1, 1, 2, 3, 1]), {
    changed: 2,
    max: 2,
    pixels: 2,
    meanRgbError: 0.5,
  });
  assert.throws(() => pixelDiff([], [0]));
});
test('match each stall to the draw in that same interval', () => {
  const rows = Array.from({ length: 31 }, (_, i) => ({
    at: 4000 + i * 200,
    gap: i < 2 ? 150 : 1000 / 60,
    draw: i === 1 ? 140 : 5,
    bytes: 100,
    transparentBytes: i < 2 ? 400 : 80,
    submit: 1,
    acquire: 1,
    buffer: 0,
    texture: 0,
  }));
  const result = summarizeLive(rows, 500, describe);
  assert.equal(result.stalls, 2);
  assert.equal(result.within60FpsBudget, 29);
  assert.equal(result.drawDominated, 1);
  assert.equal(result.steady.transparentBytes.p50, 80);
  assert.equal(result.slow.transparentBytes.p50, 400);
});

test('live summaries exclude gaps crossing the end of the content warmup', () => {
  const rows = Array.from({ length: 32 }, (_, i) => ({
    at: 10500 + i * 10,
    gap: 10,
    lost: i < 2,
  }));
  const result = summarizeLive(rows, 500, describe, 10000);
  assert.equal(result.frames, 30);
  assert.equal(result.rows[0].at, 10520);
  assert.throws(() => summarizeLive(rows.slice(0, -1), 500, describe, 10000), /insufficient/);
  assert.throws(() => summarizeLive(rows, 500, describe), /queue completion/);
});

function prefix(data) {
  for (let n = 1; n < 6; n++) {
    const partial = data.slice(0, n);
    if (rejection(partial.flat(), partial)) return 'hold';
  }
}
test('a possible success must finish even when the first pair misses aggregate budgets', () => {
  const data = pairs();
  const [a, b] = data[0];
  b.frames.fill(17);
  b.frames.fill(22, 64);
  b.wall = describe(b.frames);
  b.peakKiB = 1400;
  data[5][0].peakKiB = 1400;
  a.frames.fill(18.5);
  a.frames.fill(20, 64);
  a.wall = describe(a.frames);
  assert.equal(prefix(data), undefined);
  assert.equal(compare(data).decision, 'verify-live');
  assert.equal(rejection([trial(20), trial(23)], []), undefined);
  assert.equal(rejection([trial(20), trial(24)], []), 'stableMedians');
});

test('visibility evidence isolates saved work and never relaxes promotion', () => {
  const suite = pairs();
  const [a, b] = suite[0];
  b.checkpoints[0].mainTriangles--;
  assert.deepEqual(visibilityEvidence(a, b).frames[0], {
    index: 0,
    identical: true,
    nonIncreasing: true,
    mainRemoved: 1,
    shadowRemoved: 0,
  });
  assert.equal(compare(suite).decision, 'hold');
  b.checkpoints[1].shadowTriangles++;
  assert.equal(visibilityEvidence(a, b).frames[1].nonIncreasing, false);
  b.checkpoints[2].rgba = 'f'.repeat(64);
  assert.equal(visibilityEvidence(a, b).frames[2].identical, false);
  b.checkpoints[0].camera[0]++;
  assert.equal(visibilityEvidence(a, b).frames[0].identical, false);
  b.tape = 'd'.repeat(64);
  assert.match(visibilityEvidence(a, b).error, /matching/);
});

test('strategy screens use bookend controls and reject mixed or missing evidence', () => {
  const runs = [
    'base',
    'flat',
    'hierarchy',
    'indirect',
    'hlod',
    'clusters',
    'shadows',
    'shader',
    'combined',
    'base',
  ].map((key, i) => {
    const run = trial(12 + i, 'full', String(i % 9));
    const stats =
      'occludedInstances 0 gpuDrivenDraws 1 hlodGroups 2 lightReferences 3 shadowHits 4 shadowMisses 5 maplessDraws 6';
    return {
      ...run,
      build: 'test-' + key,
      rows: run.frames.map(() => ({ submit: 1 })),
      counters: run.checkpoints.map(({ index }) => ({ index, stats })),
    };
  });
  const screen = { runs, result: { decision: 'diagnostic' } };
  runs[1].checkpoints[1].rgba = 'a'.repeat(64);
  const { decision, summary } = summarizeStrategies([screen]);
  assert.equal(decision, 'diagnostic');
  assert.equal(summary[0].p50, 16.5);
  assert.deepEqual(summary[1].mismatches, [[35]]);
  assert.equal(summary[2].counters[0][0].shadowHits, 4);
  const reverse = { ...screen, runs: runs.toReversed() };
  assert.equal(summarizeStrategies([screen, reverse]).summary[1].tabs.length, 2);
  const unstable = structuredClone(screen);
  unstable.runs.at(-1).checkpoints[2].rgba = 'f'.repeat(64);
  assert.equal(summarizeStrategies([screen, unstable]).stableControlImages, false);
  const duo = { ...runs[1], build: 'test-duo' };
  const shorter = { ...screen, runs: [runs[0], duo, runs[8], runs[8], duo, runs[9]] };
  assert.deepEqual(
    summarizeStrategies([shorter]).summary.map((r) => r.p50),
    [16.5, 13, 20],
  );
  assert.throws(() => summarizeStrategies([screen, shorter]));
  for (const change of [
    (rs) => rs.pop(),
    (rs) => (rs[2].adapter = ['other']),
    (rs) => (rs[3].binary = rs[0].binary),
    (rs) => (rs[4].counters[1].stats = ''),
    (rs) => (rs[5].competing = true),
    (rs) => (rs[6].rows[0].submit = null),
  ]) {
    const next = structuredClone(screen);
    change(next.runs);
    assert.throws(() => summarizeStrategies([screen, next]));
  }
});

function images(binary) {
  const r = trial(20, 'images', binary);
  r.frames = [];
  r.wall = describe([]);
  r.checkpoints = Array.from({ length: 72 }, (_, index) => ({ ...r.checkpoints[0], index }));
  return r;
}

test('untimed image comparisons catch differences between normal checkpoints', () => {
  const runs = [images('a'), images('b'), images('a')];
  const candidate = runs[1];
  const evidence = () => imageEvidence(runs).candidates[0];
  assert.equal(evidence().exactImages, true);
  candidate.checkpoints[17].mainTriangles = 39;
  assert.deepEqual(evidence().geometry, [17]);
  assert.equal(evidence().exactImages, true);
  candidate.checkpoints[17].rgba = '1'.repeat(64);
  assert.deepEqual(evidence().changedOnStableFrames, [17]);
  runs[2].checkpoints[17].rgba = '2'.repeat(64);
  assert.deepEqual(imageEvidence(runs).control.pixels, [17]);
  assert.deepEqual(evidence().changedOnStableFrames, []);
  assert.equal(evidence().exactImages, false);
  candidate.checkpoints[17].rgba = '0'.repeat(64);
  assert.equal(evidence().exactImages, false);
  assert.equal(compare([[runs[0], candidate]]).decision, 'invalid');
});

test('image evidence rejects partial runs, changed conditions and malformed hashes', () => {
  const runs = [images('a'), images('b'), images('a')];
  for (const invalidate of [
    (rs) => rs.pop(),
    (rs) => rs[1].checkpoints.pop(),
    (rs) => rs[1].checkpoints[4].index++,
    (rs) => (rs[1].checkpoints[4].rgba = null),
    (rs) => (rs[1].checkpoints[4].renderScale = 0.5),
    (rs) => (rs[1].adapter = ['other']),
    (rs) => (rs[1].binary = rs[0].binary),
    (rs) => (rs[2].binary = rs[1].binary),
  ]) {
    const invalid = structuredClone(runs);
    invalidate(invalid);
    assert.equal(imageEvidence(invalid).decision, 'invalid');
  }
  runs[1].checkpoints[10].camera = [1, 2, 3];
  const result = imageEvidence(runs);
  assert.equal(result.candidates[0].exactImages, false);
  assert.deepEqual(result.candidates[0].settings, [10]);
});

test('light probes compare the same active frames without turning missing work into zero', () => {
  const runs = ['a', 'b', 'a'].map((binary) => {
    const rows = Array.from({ length: 72 }, (_, index) => ({
      index,
      passes: {},
      counts: {},
    })).filter((r) => ![0, 35, 71].includes(r.index));
    return { ...trial(20, 'full', binary), profile: 'intact', build: binary, rows };
  });
  for (const run of runs) run.rows[2].passes.lightVolume = 3;
  runs[1].rows[2].passes.lightVolume = 2;
  runs[1].rows[4].passes.lightVolume = 10;
  runs[1].rows[4].counts.lightRebuilds = 1;
  runs[0].rows[4].passes.lightVolume = null;
  const result = lightingEvidence(runs);
  assert.deepEqual(result.indices, [3]);
  assert.deepEqual(result.tabs[1], { build: 'b', lightMs: 2, fills: 2, rebuilds: 1 });
  runs[1].adapter = ['other'];
  assert.throws(() => lightingEvidence(runs));
  runs[1].adapter = runs[0].adapter;
  runs[2].rows[2].passes.lightVolume = null;
  assert.throws(() => lightingEvidence(runs), /no shared/);
});

test('occlusion requires stable pixels, unchanged shadows and attributable camera savings', () => {
  const runs = [images('a'), images('b'), images('a')];
  for (const run of runs)
    run.counters = run.checkpoints.map(({ index }) => ({ index, stats: 'occludedInstances 0' }));
  const candidate = runs[1];
  const frame = candidate.checkpoints[37];
  frame.mainTriangles = 14;
  assert.throws(() => summarizeOcclusion(runs), /occlusion/);
  candidate.counters[37].stats = 'occludedInstances 3';
  const result = summarizeOcclusion(runs);
  assert.equal(result.framesWithOcclusion, 1);
  assert.equal(result.meanTrianglesRemoved, 0.5);
  assert.equal(result.fractionRemoved, 0.01);
  frame.shadowTriangles--;
  assert.throws(() => summarizeOcclusion(runs), /shadow/);
  frame.shadowTriangles++;
  frame.rgba = 'e'.repeat(64);
  assert.throws(() => summarizeOcclusion(runs), /RGBA/);
});

test('repeated images must match at every frame independently of asset completeness', () => {
  const pair = [images('a'), images('a')];
  assert.equal(stabilityEvidence(pair).decision, 'invalid', 'a frozen view cannot prove stability');
  for (const run of pair) run.checkpoints[35].rgba = '3'.repeat(64);
  assert.equal(stabilityEvidence(pair).decision, 'stable');
  assert.equal(stabilityEvidence(pair).completeWorld, true);
  const streaming = structuredClone(pair);
  for (const run of streaming) run.content.requested++;
  assert.equal(stabilityEvidence(streaming).decision, 'invalid');
  const pending = structuredClone(pair);
  for (const run of pending) run.content.pending++;
  assert.equal(stabilityEvidence(pending).decision, 'invalid');
  for (const run of pair) run.content.failed = 1;
  assert.equal(stabilityEvidence(pair).completeWorld, false);
  assert.equal(stabilityEvidence(pair).decision, 'stable');
  const changed = pair[1].checkpoints;
  changed[17].rgba = 'f'.repeat(64);
  changed[34].mainTriangles++;
  changed[55].camera = [1, 2, 3];
  assert.deepEqual(stabilityEvidence(pair).changedFrames, [17, 34, 55]);
  assert.equal(stabilityEvidence(pair).decision, 'hold');
  changed.pop();
  assert.equal(stabilityEvidence(pair).decision, 'invalid');
  assert.equal(stabilityEvidence([images('a'), images('b')]).decision, 'invalid');
});
