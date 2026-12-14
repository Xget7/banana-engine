import assert from 'node:assert/strict';
import test from 'node:test';
import { describe } from '../perf.js';
import { calibrate, compare, diagnose, pixelDiff, visibilityEvidence } from './gate.mjs';
import { summarizeLive } from './live.mjs';
import { rejection } from './stop.mjs';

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
  });
  assert.throws(() => pixelDiff([], [0]));
});
test('match each stall to the draw in that same interval', () => {
  const rows = Array.from({ length: 31 }, (_, i) => ({
    at: 4000 + i * 200,
    gap: i < 2 ? 150 : 15,
    draw: i === 1 ? 140 : 5,
    bytes: 100,
    submit: 1,
    acquire: 1,
    buffer: 0,
    texture: 0,
  }));
  const result = summarizeLive(rows, 500, describe);
  assert.equal(result.stalls, 2);
  assert.equal(result.drawDominated, 1);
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
