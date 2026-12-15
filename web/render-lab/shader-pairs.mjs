// Injected before the renderer creates its pipelines in a disposable tab.
// Keep the same buffers, vertex stage, face culling, depth and blending.
// Only the fragment entry point changes for the control frames.
import assert from 'node:assert/strict';
import { describe } from '../perf.js';

export const pipelines = { tiled: 'rook transparent tiled', opaque: 'rook opaque part' };
export function shaderControls(device, label) {
  const replacements = new WeakMap();
  const create = device.createRenderPipeline.bind(device);
  device.createRenderPipeline = (descriptor) => {
    const pipeline = create(descriptor);
    if (descriptor.label === label) {
      replacements.set(
        pipeline,
        create({
          ...descriptor,
          fragment: { ...descriptor.fragment, entryPoint: 'fs_main' },
        }),
      );
    }
    return pipeline;
  };
  return { label, replacements };
}

export function shaderSchedule(variant) {
  return Array.from({ length: 12 }, () => ['general', variant, variant, 'general'])
    .flat()
    .map((shader) => ({ mode: 'intact', shader }));
}

// This measures shader cost within one live view. Scripts still animate, so
// inspect the draw counts in each row and gate image equality on fixed replay.
export function verifyPairs(rows, variant) {
  const schedule = shaderSchedule(variant);
  assert.equal(rows.length, schedule.length);
  const stats = (s) =>
    ['samples', 'renderScale', 'lodScale', 'sceneSize'].map((key) => {
      const value = s.match(new RegExp(key + ' ([0-9.x]+)'))?.[1];
      assert(value, 'missing ' + key);
      return value;
    });
  const view = stats(rows[0].stats);
  const times = { general: [], [variant]: [] };
  const differences = [];
  for (const [i, row] of rows.entries()) {
    assert.equal(row.shader, schedule[i].shader);
    assert.equal(row.mode, 'intact');
    assert.equal(row.camera.length, 3);
    assert.deepEqual(row.camera, rows[0].camera, 'camera moved');
    assert.deepEqual(stats(row.stats), view, 'render settings changed');
    assert(
      Object.keys(row.counts).some(
        (k) => k.startsWith(pipelines[variant] + ' draw') && row.counts[k] > 0,
      ),
      'no specialized draws',
    );
    assert(Number.isFinite(row.passes.main) && row.passes.main > 0, 'missing main timestamp');
    times[row.shader].push(row.passes.main);
    if (i % 2) differences.push(times.general.at(-1) - times[variant].at(-1));
  }
  return {
    generalMs: describe(times.general),
    [variant + 'Ms']: describe(times[variant]),
    pairedSavingMs: describe(differences),
    fasterPairs: differences.filter((n) => n > 0).length,
    pairs: differences.length,
  };
}
