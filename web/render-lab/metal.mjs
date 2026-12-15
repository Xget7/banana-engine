// Cross-backend diagnostics only. A change of shader compiler, texture binding
// or lighting schedule can change pixels even with an identical camera path.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe } from '../perf.js';
import { pixelDiff } from './gate.mjs';

function timings(rows) {
  const indices = Array.from({ length: 72 }, (_, i) => i).filter((i) => ![0, 35, 71].includes(i));
  assert.deepEqual(
    rows.map((r) => r.index),
    indices,
    'wrong measurement window',
  );
  const ms = rows.map((r) => r.passes.main);
  assert(
    ms.every((n) => Number.isFinite(n) && n > 0),
    'missing main pass timestamp',
  );
  return describe(ms);
}

export function compareMetal(web, native, pixels) {
  assert.equal(web.competing, false);
  assert(!native.competing, 'competing browser during native replay');
  assert.equal(web.profile, 'intact');
  assert.equal(web.mode, 'full');
  assert.match(native.gpu, /\bMetal\b/);
  assert.equal(native.tape, web.tape);
  assert.deepEqual(native.size, [1280, 812]);
  assert.equal(native.samples, 4);
  assert.deepEqual(native.content, web.content);
  const checkpoints = [0, 35, 71].map((index, i) => {
    const a = web.checkpoints[i];
    const b = native.checkpoints[i];
    assert.equal(a.index, index);
    assert.equal(b.index, index);
    assert.equal(a.sceneSize, native.size.join('x'));
    assert.equal(Number(a.samples), native.samples);
    assert.equal(Number(a.renderScale), 1);
    assert.equal(Number(a.lodScale), 1);
    assert.deepEqual(a.camera, b.camera);
    assert.equal(Number(a.mainTriangles), b.mainTriangles);
    assert.equal(Number(a.shadowTriangles), b.shadowTriangles);
    const pair = pixels(index);
    for (const [j, frame] of [a, b].entries()) {
      assert.equal(pair[j].length, 1280 * 812 * 4);
      assert.equal(createHash('sha256').update(pair[j]).digest('hex'), frame.rgba);
    }
    return { index, ...pixelDiff(...pair) };
  });
  return {
    decision: 'diagnostic',
    failedJobs: web.content.failed,
    webMainMs: timings(web.rows),
    nativeMainMs: timings(native.rows),
    checkpoints,
  };
}

if (import.meta.main) {
  const [browser, metal] = process.argv.slice(2);
  for (const name of [browser, metal])
    assert(name && /^[a-z0-9_-]+$/.test(name), 'usage: metal.mjs <browser-report> <metal-report>');
  const root = resolve(import.meta.dirname, '../../out/render-lab');
  const load = (name) => JSON.parse(readFileSync(resolve(root, name + '.json')));
  const { runs } = load(browser);
  assert.equal(runs.length, 1);
  const [web] = runs;
  assert(/^[a-z0-9_-]+$/.test(web.build));
  const { rgba } = await import('../tab.mjs');
  const result = compareMetal(web, load(metal), (index) => [
    rgba(readFileSync(resolve(root, `${browser}-0-${web.build}-${index}.png`))),
    readFileSync(resolve(root, `${metal}-shots/${index}.rgba`)),
  ]);
  console.log(JSON.stringify(result, null, 2));
}
