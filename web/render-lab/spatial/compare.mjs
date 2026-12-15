import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { rgba } from '../../tab.mjs';
import { metrics } from './metrics.mjs';

const [native, ...others] = process.argv.slice(2);
assert(others.length >= 2, 'pass the native, control and candidate labels');
function load(name) {
  assert(/^[a-z0-9_-]+$/.test(name));
  const dir = resolve('../out/render-lab/spatial-' + name, 'sample');
  const report = JSON.parse(readFileSync(resolve(dir, 'report.json'), 'utf8'));
  const images = report.checkpoints.map((c) => {
    const png = readFileSync(resolve(dir, c.index + '.png'));
    assert.equal(png.readUInt32BE(16), 1280);
    assert.equal(png.readUInt32BE(20), 812);
    const data = rgba(png);
    assert.equal(createHash('sha256').update(data).digest('hex'), c.rgba);
    return data;
  });
  return { report, images };
}
const { report: base, images: truth } = load(native);
assert.equal(base.mode, 'native replay');
assert.deepEqual(
  base.checkpoints.map((c) => c.index),
  [0, 35, 71],
);
const results = {};
for (const name of others) {
  const { report, images } = load(name);
  for (const key of ['tape', 'revision', 'adapter', 'browser'])
    assert.deepEqual(report[key], base[key], key);
  assert.equal(images.length, truth.length);
  const frames = report.checkpoints.map((c, i) => {
    const original = base.checkpoints[i];
    for (const key of [
      'index',
      'camera',
      'scene',
      'samples',
      'lodScale',
      'mainTriangles',
      'shadowTriangles',
    ])
      assert.deepEqual(c[key], original[key], key);
    assert.equal(c.sceneSize, '640x406');
    assert.equal(original.sceneSize, '1280x812');
    const ref = truth[i],
      image = images[i];
    const half = ref.length / 2;
    return {
      index: c.index,
      full: metrics(ref, image, 1280),
      top: metrics(ref.subarray(0, half), image.subarray(0, half), 1280),
      bottom: metrics(ref.subarray(half), image.subarray(half), 1280),
    };
  });
  results[name] = { mode: report.mode, frames };
}
console.log(JSON.stringify({ native, results }, null, 2));
