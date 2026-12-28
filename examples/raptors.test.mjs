import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { openTab } from '../web/tab.mjs';

async function photograph() {
  const { attach } = await import('/film.js');
  const canvas = document.createElement('canvas');
  const n = 512;
  canvas.width = canvas.height = n;
  const gpu = canvas.getContext('webgpu');
  const device = await (await navigator.gpu.requestAdapter()).requestDevice();
  gpu.configure({
    device,
    format: navigator.gpu.getPreferredCanvasFormat(),
    usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
  });
  const copy = Object.assign(document.createElement('canvas'), { width: n, height: n }).getContext(
    '2d',
  );
  window.rookLoad = { frames: 0 };
  const lens = attach({ canvas, query: 'cinema' });
  function apertures(time, count, ship = 0) {
    const bank = [0, 3, 13].map((limit) => (count > limit ? 0.8 : 0));
    const axis = [0, 1, 0, 1, 0, 0];
    const view = [10, 0, 500, 0, 0, 0, 1, 1, 0, 0];
    const heavy = [0, ship ? 350 : 600, 0, ...axis];
    const stage = [0, ship ? 590 : 730, 0, ...axis];
    const sample = [
      time,
      bank[0],
      ship ? 0.9 : 0,
      count,
      ...view,
      ...heavy,
      ...stage,
      ...bank,
      0,
      -10,
      -10,
      ship ? 14.53 : -10,
      -10,
      -10,
      0,
      ship ? 0.9 : 0,
      ship === 6 ? 0.9 : 0,
      119.52,
    ];
    const encoder = device.createCommandEncoder();
    encoder
      .beginRenderPass({
        colorAttachments: [
          {
            view: gpu.getCurrentTexture().createView(),
            loadOp: 'clear',
            storeOp: 'store',
            clearValue: [0, 0, 0, 1],
          },
        ],
      })
      .end();
    device.queue.submit([encoder.finish()]);
    window.rookLoad.frames++;
    lens.read([`client Output StarbaseLens ${sample.join(' ')}`]);
    copy.drawImage(canvas, 0, 0);
    const pixels = copy.getImageData(0, 0, n, n).data;
    const lit = Uint8Array.from({ length: n * n }, (_, i) => Number(pixels[4 * i + 1] >= 235));
    const areas = [];
    for (let i = 0; i < lit.length; i++) {
      if (!lit[i]) continue;
      const pending = [i];
      let area = 0;
      while (pending.length) {
        const p = pending.pop();
        if (!lit[p]) continue;
        lit[p] = 0;
        area++;
        pending.push(p - n, p + n, p - 1, p + 1);
      }
      if (area > 64) areas.push(area);
    }
    return areas;
  }
  const rows = [
    apertures(12.3, 33),
    apertures(27.8, 13),
    apertures(30.8, 3),
    apertures(14.7, 0, 3),
    apertures(18.1, 0, 6),
    apertures(41, 0),
  ];
  device.destroy();
  return rows;
}

test('engine banks resolve into separate bright mouths through the vapor', async () => {
  const tab = await openTab({
    pagePath: 'play.js',
    profiles: tmpdir(),
    env: { ADDON: fileURLToPath(new URL('starbase/', import.meta.url)) },
  });
  try {
    await tab.until(
      'document.readyState==="complete" && location.protocol==="http:"',
      'world server',
    );
    const { result, exceptionDetails } = await tab.send('Runtime.evaluate', {
      expression: `(${photograph})()`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails)
      assert.fail(exceptionDetails.exception?.description || exceptionDetails.text);
    const banks = result.value;
    assert.deepEqual(
      banks.map((row) => row.length),
      [33, 13, 3, 3, 6, 0],
    );
    const [launch] = banks;
    assert.ok(Math.min(...launch) > 0.7 * Math.max(...launch), 'vapor clipped a booster nozzle');
  } finally {
    await tab.close();
  }
});
