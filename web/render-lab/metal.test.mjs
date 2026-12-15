import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import test from 'node:test';
import { compareMetal } from './metal.mjs';

test('Metal requires matching inputs and verifies actual checkpoint bytes', () => {
  const a = Buffer.alloc(1280 * 812 * 4);
  const b = Buffer.from(a);
  b[4] = 2;
  const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
  const rows = Array.from({ length: 72 }, (_, index) => ({ index, passes: { main: 12 } })).filter(
    (r) => ![0, 35, 71].includes(r.index),
  );
  const checkpoints = [0, 35, 71].map((index) => ({
    index,
    camera: [1, 2, 3],
    sceneSize: '1280x812',
    mainTriangles: 100,
    shadowTriangles: 40,
    samples: '4',
    renderScale: '1.00',
    lodScale: '1.00',
    rgba: hash(a),
  }));
  const web = {
    tape: 'test',
    mode: 'full',
    profile: 'intact',
    competing: false,
    content: { failed: 5 },
    checkpoints,
    rows,
  };
  const native = {
    ...web,
    gpu: 'GPU (Metal)',
    size: [1280, 812],
    samples: 4,
    checkpoints: checkpoints.map((c) => ({ ...c, rgba: hash(b) })),
  };
  const compare = (change, data = () => [a, b]) =>
    compareMetal(web, { ...native, ...change }, data);
  const report = compare({});
  assert.equal(report.decision, 'diagnostic');
  assert.equal(report.failedJobs, 5);
  assert.equal(report.checkpoints[0].changed, 1);
  assert.equal(report.checkpoints[0].max, 2);
  assert.throws(() => compare({ tape: 'different' }));
  assert.throws(() => compare({ competing: true }), /competing browser/);
  assert.throws(() => compare({ rows: rows.slice(1) }), /window/);
  assert.throws(() => compare({}, () => [a, a]));
  native.checkpoints[0].mainTriangles++;
  assert.throws(() => compare({}));
});
