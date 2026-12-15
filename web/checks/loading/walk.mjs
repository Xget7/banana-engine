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

// Run after taking the walking measurements. Wait for actual presentations
// at each scale so a stalled tab cannot pass by keeping the previous image.
export async function checkRest(tab, detail = false) {
  const read = async (scale, refined = false) => {
    const distance = detail
      ? ` && finalRenderStats().includes("refinedDistance ${Number(refined)} ")`
      : '';
    const before = await tab.read('renderRows.length');
    await tab.until(
      `renderRows.length > ${before + 2} && Number(/renderScale ([0-9.]+)/.exec(finalRenderStats())?.[1]) === ${scale}${distance}`,
      'camera render scale ' + scale,
      6000,
    );
    const sample = await tab.read(`(() => {
      const canvas = document.querySelector('canvas');
      const stats = finalRenderStats();
      return {
        scene: /sceneSize ([0-9x]+)/.exec(stats)[1],
        refined: stats.includes("refinedDistance 1 "),
        proxies: Number(/proxyInstances ([0-9]+)/.exec(stats)?.[1]),
        triangles: Number(/mainTriangles ([0-9]+)/.exec(stats)?.[1]),
        width: canvas.width, height: canvas.height,
        camera: renderRows.at(-1).camera, at: renderRows.at(-1).at
      };
    })()`);
    assert.equal(
      sample.scene,
      Math.round(sample.width * scale) + 'x' + Math.round(sample.height * scale),
    );
    if (detail) {
      assert.equal(sample.refined, refined);
      assert(Number.isFinite(sample.proxies) && sample.triangles > 0);
    }
    return sample;
  };
  const stopped = await read(1, detail);
  const event = { code: 'KeyW', key: 'w', windowsVirtualKeyCode: 87 };
  await tab.send('Input.dispatchKeyEvent', { type: 'keyDown', ...event });
  let moving;
  try {
    moving = await read(0.5);
    assert.notDeepEqual(moving.camera, stopped.camera);
  } finally {
    await tab.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
  }
  const native = await read(1);
  if (!detail) return { stopped, moving, stoppedAgain: native };
  const stoppedAgain = await read(1, true);
  return { stopped, moving, native, stoppedAgain };
}
