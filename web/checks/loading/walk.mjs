import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';

// Start moving just before the ten-second warmup ends. Reject a restart of
// the quiet window so a late request cannot turn a walk into an idle sample.
export async function walk(tab, warmupMs, hold = delay) {
  await tab.until(
    `bench.fence && bench.idleSince != null && bench.frames.at(-1).at - Math.max(bench.fence, bench.idleSince) >= ${warmupMs - 700}`,
    'walking warmup',
    240000,
  );
  const idleSince = await tab.read('bench.idleSince');
  assert(Number.isFinite(idleSince));
  for (let i = 0; i < 12; i++) {
    const key = i % 2 ? 's' : 'w';
    const event = {
      code: `Key${key.toUpperCase()}`,
      key,
      windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0),
    };
    await tab.send('Input.dispatchKeyEvent', { type: 'keyDown', ...event });
    try {
      await hold(1250);
    } finally {
      await tab.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
    }
  }
  return idleSince;
}

export function verifyWalk({ idleSince, render, renderStats }, started, adaptive = false) {
  assert.equal(idleSince, started, 'content changed during walking');
  const samples = render.rows.filter((r) => 'renderScale' in r || 'lodScale' in r);
  if (adaptive) {
    assert(
      samples.length &&
        samples.every((r) => [r.renderScale, r.lodScale].every((s) => s > 0 && s <= 1)),
      'invalid adaptive scales',
    );
  } else
    assert(
      samples.length && samples.every((r) => r.renderScale === 1 && r.lodScale === 1),
      'walking requires full resolution and fixed detail',
    );
  assert.match(renderStats, /\bsamples 4\b/);
  const z = render.rows.map((r) => r.camera[2]);
  const zSpan = Math.max(...z) - Math.min(...z);
  assert(Number.isFinite(zSpan) && zSpan > 1, 'camera did not move along the walking route');
  if (!adaptive) return { zSpan };
  const range = (key) => {
    const values = samples.map((r) => r[key]);
    return [Math.min(...values), Math.max(...values)];
  };
  return { zSpan, adaptive, renderScale: range('renderScale'), lodScale: range('lodScale') };
}
