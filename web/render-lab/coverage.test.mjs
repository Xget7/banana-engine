import assert from 'node:assert/strict';
import test from 'node:test';
import { coverage } from './visibility/coverage.mjs';

test('separates stable pixels, both detail thresholds, reversals and noisy controls', () => {
  const full = new Uint8Array(20).fill(100);
  const normal = full.slice();
  const low = full.slice();
  const repeat = full.slice();
  low[0] += 8;
  low[5] -= 9;
  normal[10] += 9;
  normal[15] -= 9;
  low[12] += 10;
  repeat[16] += 1;
  const result = coverage(full, normal, low, repeat, 8);
  assert.deepEqual([...result.mask], [0, 1, 2, 3, 4]);
  assert.deepEqual(Object.values(result.counts), [1, 1, 1, 1, 1]);
  assert.equal(coverage(full, normal, low, repeat, 0).counts.unchanged, 0);
});

test('rejects truncated or mismatched frames and invalid tolerances', () => {
  const a = new Uint8Array(4);
  assert.throws(() => coverage(a, a, a, a.slice(1), 0));
  assert.throws(() => coverage(a, a, a, a, -1));
  assert.throws(() => coverage(...Array(4).fill(a.slice(1)), 0));
});
