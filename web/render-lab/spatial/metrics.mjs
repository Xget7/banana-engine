import assert from 'node:assert/strict';
import { pixelDiff } from '../gate.mjs';

// Measure error on edges selected from the native image alone. Count
// horizontal and vertical pixel pairs independently, with a fixed cutoff.
export function metrics(reference, sample, width) {
  assert(Number.isInteger(width) && width > 0 && reference.length > 0);
  assert.equal(reference.length % (4 * width), 0);
  const { meanRgbError, changed, max, pixels } = pixelDiff(reference, sample);
  const luma = (p, i) => 0.2126 * p[i] + 0.7152 * p[i + 1] + 0.0722 * p[i + 2];
  let edges = 0,
    gradientError = 0,
    nativeContrast = 0,
    contrast = 0;
  function measure(i, j) {
    const expected = luma(reference, i) - luma(reference, j);
    if (Math.abs(expected) < 16) return;
    const actual = luma(sample, i) - luma(sample, j);
    ++edges;
    nativeContrast += Math.abs(expected);
    contrast += Math.abs(actual);
    gradientError += Math.abs(expected - actual);
  }
  for (let i = 0; i < reference.length; i += 4) {
    if (i % (4 * width)) measure(i, i - 4);
    if (i >= 4 * width) measure(i, i - 4 * width);
  }
  return {
    pixels,
    changed,
    max,
    meanRgbError,
    edges,
    edgeError: edges ? gradientError / edges : null,
    edgeContrastRatio: edges ? contrast / nativeContrast : null,
  };
}
