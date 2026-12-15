// Injected before the renderer creates its pipelines in a disposable tab.
// Keep the same buffers, vertex stage, face culling, depth and blending.
// The flat-color diagnostic is never used for image comparisons.
import assert from 'node:assert/strict';
import { describe } from '../perf.js';

export const pipelines = {
  tiled: 'rook transparent tiled',
  opaque: 'rook opaque part',
  mapless: 'rook transparent without material maps',
  uv: 'rook transparent mesh UV',
};
export const materials = {
  opaque: 'rook opaque',
  transparent: 'rook transparent',
  tiled: 'rook transparent tiled',
};

export function shaderControls(device, label, flat = false) {
  const fragment = flat
    ? {
        module: device.createShaderModule({
          code: '@fragment fn flat_color() -> @location(0) vec4f { return vec4f(0.5); }',
        }),
        entryPoint: 'flat_color',
      }
    : { entryPoint: 'fs_main' };
  const replacements = new WeakMap();
  const create = device.createRenderPipeline.bind(device);
  device.createRenderPipeline = (descriptor) => {
    const pipeline = create(descriptor);
    if (descriptor.label === label) {
      replacements.set(
        pipeline,
        create({
          ...descriptor,
          fragment: { ...descriptor.fragment, ...fragment },
        }),
      );
    }
    return pipeline;
  };
  return { label, replacements };
}

export function shaderSchedule(variant) {
  if (variant === 'materials') {
    // Bracket each treatment by its own control. Reverse order every pair.
    return Array.from({ length: 6 }, () =>
      Object.keys(materials).flatMap((key) => ['general', key, key, 'general']),
    )
      .flat()
      .map((shader) => ({ mode: 'intact', shader }));
  }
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
  const labels = variant === 'materials' ? materials : { [variant]: pipelines[variant] };
  const groups = Object.fromEntries(
    Object.keys(labels).map((key) => [key, { general: [], treatment: [], differences: [] }]),
  );
  for (const [i, row] of rows.entries()) {
    assert.equal(row.shader, schedule[i].shader);
    assert.equal(row.mode, 'intact');
    assert.equal(row.camera.length, 3);
    assert.deepEqual(row.camera, rows[0].camera, 'camera moved');
    assert.deepEqual(stats(row.stats), view, 'render settings changed');
    const partner = schedule[i ^ 1];
    const key = row.shader === 'general' ? partner.shader : row.shader;
    const draws = Object.keys(row.counts).filter((k) => k.startsWith(`${labels[key]} draw`));
    assert(
      draws.some((k) => row.counts[k] > 0),
      'no specialized draws',
    );
    if (variant === 'materials') {
      for (const name of draws)
        assert.equal(row.counts[name], rows[i ^ 1].counts[name], 'material draw count changed');
    }
    assert(Number.isFinite(row.passes.main) && row.passes.main > 0, 'missing main timestamp');
    const { general, treatment, differences } = groups[key];
    (row.shader === 'general' ? general : treatment).push(row.passes.main);
    if (i % 2) differences.push(general.at(-1) - treatment.at(-1));
  }
  const summarize = (key) => {
    const { general, treatment, differences } = groups[key];
    return {
      generalMs: describe(general),
      [variant === 'materials' ? 'flatMs' : key + 'Ms']: describe(treatment),
      pairedSavingMs: describe(differences),
      fasterPairs: differences.filter((n) => n > 0).length,
      pairs: differences.length,
    };
  };
  return variant === 'materials'
    ? Object.fromEntries(Object.keys(labels).map((key) => [key, summarize(key)]))
    : summarize(variant);
}
