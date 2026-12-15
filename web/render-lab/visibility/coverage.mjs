import assert from 'node:assert/strict';

// Compare the composited frame, including silhouettes, shadows and translucent layers.
// Do not assume error increases monotonically with simplification.
export function coverage(full, normal, low, repeat, tolerance) {
  assert(Number.isInteger(tolerance) && tolerance >= 0 && tolerance <= 255);
  assert(full.length && full.length % 4 === 0);
  for (const pixels of [full, normal, low, repeat])
    assert(pixels instanceof Uint8Array && pixels.length === full.length);
  const mask = new Uint8Array(full.length / 4);
  const counts = { unchanged: 0, normalOnly: 0, fullOnly: 0, lowOnly: 0, unstable: 0 };
  function differs(pixels, i, limit) {
    for (let channel = i; channel < i + 4; channel++)
      if (Math.abs(full[channel] - pixels[channel]) > limit) return true;
    return false;
  }
  for (let i = 0; i < full.length; i += 4) {
    const code = differs(repeat, i, 0)
      ? 4
      : Number(differs(low, i, tolerance)) + 2 * Number(differs(normal, i, tolerance));
    mask[i / 4] = code;
    if (code === 4) counts.unstable++;
    else if (code === 3) counts.fullOnly++;
    else if (code === 2) counts.lowOnly++;
    else if (code === 1) counts.normalOnly++;
    else counts.unchanged++;
  }
  return { mask, counts };
}
