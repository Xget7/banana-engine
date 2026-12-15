import assert from 'node:assert/strict';
import test from 'node:test';
import { collectFailures } from './failures.js';
import { passProbe, passTimes } from './passes.js';
import { preload } from './preload.js';
import {
  materials,
  pipelines,
  shaderControls,
  shaderSchedule,
  verifyPairs,
} from './shader-pairs.mjs';
import { verdict } from './verdict.mjs';

test('read ahead is bounded and preserves application order and bytes', async () => {
  const pending = [];
  const entries = [4, 4, 2, 11, 1].map((n) => ['', n]);
  const read = (i) =>
    new Promise((done) => pending.push(() => done(new Uint8Array(entries[i][1]).fill(i))));
  const iter = preload(entries, 0, 5, read, 3, 8);
  const next = iter.next();
  assert.equal(pending.length, 2);
  pending[1]();
  pending[0]();
  assert.deepEqual((await next).value, new Uint8Array(4));
  for (let i = 1; i < 5; i++) {
    const item = iter.next();
    assert.equal(pending.length, [0, 3, 3, 4, 5][i]);
    pending[i]();
    assert.deepEqual((await item).value, new Uint8Array(entries[i][1]).fill(i));
  }
  assert.equal((await iter.next()).done, true);
});
test('later corruption cannot be skipped or applied out of order', async () => {
  const read = async (i) => {
    if (i === 2) throw Error('corrupt packet');
    return new Uint8Array([i]);
  };
  const seen = [];
  await assert.rejects(async () => {
    for await (const bytes of preload(Array(5).fill(['', 1]), 0, 5, read, 2)) seen.push(bytes[0]);
  }, /corrupt packet/);
  assert.deepEqual(seen, [0, 1]);
});
test('job attribution rejects gaps and never counts a relay request as a job', () => {
  const key = 'a'.repeat(64);
  const jobs = [];
  collectFailures(
    jobs,
    ['[host] request failed: GET', '[lab-job] ' + key + ' Texture(0) resolve network true'],
    7,
    1,
  );
  assert.deepEqual(jobs, [
    { frame: 7, key, want: 'Texture(0)', stage: 'resolve', kind: 'network', replayMiss: true },
  ]);
  collectFailures(jobs, ['[lab-job] ' + key + ' Mesh decode invalid false'], 8, 2);
  assert.equal(jobs[1].stage, 'decode');
  assert.throws(() => collectFailures(jobs, [], 9, 3), /disagrees/);
  assert.throws(() => collectFailures(jobs, ['[lab-job] unexpected'], 10, 3), /invalid/);
});
test('suite rejects missing, duplicate, skipped, failed and wrong-tier cases', () => {
  const stdout = 'PASS look: ok\nPASS perf: ok\nPASS sound: ok\nPASS load: ok\n4 of 4 PASS\n';
  const run = (s, status = 0) => verdict('timed', { status, stdout: s }).passed;
  assert(run(stdout));
  assert(!run(stdout, 1));
  assert(!run(stdout.replace('look', 'perf')));
  assert(!run(stdout.replace('look', 'walk')));
  assert(!run(stdout.replace('ok', 'skipped: missing fixture')));
  assert(!run(stdout.replace('PASS', 'FAIL')));
  assert(!run(stdout.replace('PASS sound: ok\n', '').replace('4 of 4', '3 of 3')));
  assert(!run('PASS sound: ok\n' + stdout));
});

test('GPU spans preserve overlap and missing queries without rounding raw timestamps', () => {
  const t = 1n << 60n;
  const row = passTimes(
    ['shadow', 'main', 'end', 'missing'],
    [t, t + 4000000n, t + 1n, t + 8000000n, t, t, 0n, 1n],
  );
  assert.deepEqual(row.spans, { shadow: [0, 4], main: [0.000001, 8], end: null, missing: null });
  assert.deepEqual(row.passes, { shadow: 4, main: 7.999999, end: null, missing: null });
});

test('throughput bounds outstanding frames and times the final drain', async () => {
  const { throughput } = await import('./throughput.js');
  let t = 0;
  let outstanding = 0;
  let peak = 0;
  const done = [];
  const measurement = throughput(
    5,
    (i) => {
      assert.equal(i, done.length);
      peak = Math.max(peak, ++outstanding);
      t++;
    },
    () => new Promise((resolve) => done.push(resolve)),
    () => t,
  );
  for (let i = 0; i < 5; i++) {
    assert.equal(done.length, Math.min(5, i + 2));
    t += 9;
    outstanding--;
    done[i]();
    await new Promise(setImmediate);
  }
  const r = await measurement;
  assert.equal(peak, 2);
  assert.equal(r.elapsed, 50);
  assert.equal(r.framesPerSecond, 100);
  assert.equal(r.rows.length, 5);
  assert.equal(r.rows[4].latency, 19);
});

for (const [variant, entryPoint] of [
  ['tiled', 'fs_organic'],
  ['mapless', 'fs_mapless'],
  ['uv', 'fs_mesh_uv'],
  ['opaque', 'fs_opaque_part'],
]) {
  test(`${variant} changes only the fragment entry and keeps both culling modes`, () => {
    const device = { createRenderPipeline: (d) => ({ ...d }) };
    const { replacements } = shaderControls(device, pipelines[variant]);
    for (const cullMode of ['back', 'none']) {
      const desc = {
        label: pipelines[variant],
        primitive: { cullMode },
        fragment: { entryPoint, targets: [{ blend: {} }] },
      };
      const pipeline = device.createRenderPipeline(desc);
      assert.deepEqual(replacements.get(pipeline), {
        ...desc,
        fragment: { ...desc.fragment, entryPoint: 'fs_main' },
      });
      assert.equal(pipeline.fragment.entryPoint, entryPoint);
      assert(
        !replacements.has(device.createRenderPipeline({ ...desc, label: 'rook transparent' })),
      );
    }
  });

  test(`${variant} pairs both orders and rejects changed views and missing draws`, () => {
    const rows = shaderSchedule(variant).map((arm, i) => ({
      ...arm,
      camera: [1, 2, 3],
      stats: 'samples 4 renderScale 1.00 lodScale 1.00 sceneSize 1280x812',
      counts: { [`${pipelines[variant]} drawIndexedIndirect`]: 3 },
      passes: { main: (arm.shader === variant ? 8 : 12) + Math.floor(i / 2) },
    }));
    const result = verifyPairs(rows, variant);
    assert.equal(result.fasterPairs, 24);
    assert.equal(result.pairedSavingMs.mean, 4);
    const changed = (delta) =>
      verifyPairs([...rows.slice(0, -1), { ...rows.at(-1), ...delta }], variant);
    assert.throws(() => changed({ camera: [0, 1, 2] }), /camera moved/);
    assert.throws(() => changed({ stats: rows[0].stats.replace('1.00', '0.50') }), /settings/);
    assert.throws(() => changed({ counts: {} }), /no specialized/);
    assert.throws(() => changed({ passes: {} }), /missing main/);
  });
}

test('live omission skips only matching main draws while keeping every state change', (t) => {
  const events = [];
  class Encoder {
    beginRenderPass({ label }) {
      return {
        setPipeline({ label: name }) {
          events.push(name);
        },
        drawIndexedIndirect() {
          events.push(label);
        },
        end() {},
      };
    }
  }
  for (const [name, value] of Object.entries({ GPUCommandEncoder: Encoder, GPUBufferUsage: {} })) {
    const old = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { value, configurable: true });
    t.after(() => {
      if (old) Object.defineProperty(globalThis, name, old);
      else delete globalThis[name];
    });
  }
  const device = {
    features: new Set(['timestamp-query']),
    createQuerySet() {},
    createBuffer() {},
  };
  passProbe(device, 'intact', 'transparent');
  for (const label of ['rook shadow map', 'rook parts']) {
    const pass = new Encoder().beginRenderPass({ label, depthStencilAttachment: {} });
    pass.setPipeline({ label: 'rook transparent' });
    pass.drawIndexedIndirect();
    pass.setPipeline({ label: 'rook transparent without material maps' });
    pass.drawIndexedIndirect();
    pass.end();
  }
  assert.deepEqual(events, [
    'rook transparent',
    'rook shadow map',
    'rook transparent without material maps',
    'rook shadow map',
    'rook transparent',
    'rook transparent without material maps',
    'rook parts',
  ]);
});

test('material probes keep blend, depth and vertex state and isolate one pipeline', () => {
  const device = {
    createShaderModule: ({ code }) => ({ code }),
    createRenderPipeline: (descriptor) => descriptor,
  };
  const { replacements } = shaderControls(device, materials.transparent, true);
  const descriptor = {
    label: materials.transparent,
    vertex: { entryPoint: 'vs_main' },
    fragment: { module: {}, entryPoint: 'fs_main', targets: [{ blend: {} }] },
    depthStencil: { depthCompare: 'greater', depthWriteEnabled: false },
  };
  const pipeline = device.createRenderPipeline(descriptor);
  const replacement = replacements.get(pipeline);
  assert.equal(replacement.fragment.entryPoint, 'flat_color');
  assert.match(replacement.fragment.module.code, /fn flat_color/);
  assert.equal(replacement.fragment.targets, pipeline.fragment.targets);
  assert.equal(replacement.vertex, pipeline.vertex);
  assert.equal(replacement.depthStencil, pipeline.depthStencil);
  assert(!replacements.has(device.createRenderPipeline({ ...descriptor, label: materials.tiled })));
});

test('material baselines pair with their own shader in both orders', () => {
  const delta = { opaque: 2, transparent: 3, tiled: 5 };
  const rows = shaderSchedule('materials').map((arm, i) => ({
    ...arm,
    camera: [0, 1, 2],
    stats: 'samples 4 renderScale 0.50 lodScale 0.70 sceneSize 640x407',
    counts: Object.fromEntries(
      Object.values(materials).map((label) => [`${label} drawIndexed`, 3]),
    ),
    passes: { main: 20 + Math.floor(i / 2) - (delta[arm.shader] ?? 0) },
  }));
  const results = verifyPairs(rows, 'materials');
  for (const [key, expected] of Object.entries(delta)) {
    assert.equal(results[key].pairs, 12);
    assert.equal(results[key].pairedSavingMs.mean, expected);
    assert.equal(results[key].fasterPairs, 12);
  }
  rows[0].counts['rook opaque drawIndexed']++;
  assert.throws(() => verifyPairs(rows, 'materials'), /material draw count changed/);
  delete rows[0].counts['rook opaque drawIndexed'];
  assert.throws(() => verifyPairs(rows, 'materials'), /no specialized/);
});
