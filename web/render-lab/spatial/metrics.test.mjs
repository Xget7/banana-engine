import assert from 'node:assert/strict';
import test from 'node:test';
import { metrics } from './metrics.mjs';

const gray = (...values) => Uint8Array.from(values.flatMap((v) => [v, v, v, 255]));

test('measure native edges once and respect the row boundary', () => {
  const image = gray(0, 255, 0, 255);
  const m = metrics(image, image, 2);
  assert.equal(m.edges, 2);
  assert.equal(m.edgeError, 0);
  assert.equal(m.meanRgbError, 0);
  assert.equal(m.edgeContrastRatio, 1);
});

test('inverted edges keep contrast but incur a signed gradient error', () => {
  const image = gray(0, 100, 0, 100);
  const inverted = metrics(image, gray(100, 0, 100, 0), 2);
  assert.equal(inverted.edgeContrastRatio, 1);
  assert(Math.abs(inverted.edgeError - 200) < 1e-6);
  const blurred = metrics(image, gray(25, 75, 25, 75), 2);
  assert(Math.abs(blurred.edgeContrastRatio - 0.5) < 1e-6);
  assert.equal(blurred.meanRgbError, 25);
});

test('blank reference has no edge score, malformed frames are rejected', () => {
  const image = gray(42, 42);
  assert.equal(metrics(image, gray(0, 255), 2).edgeError, null);
  assert.throws(() => metrics(image, image, 3));
  assert.throws(() => metrics(image, gray(0), 2));
});
