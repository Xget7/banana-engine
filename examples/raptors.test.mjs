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
  function apertures(time, count, ship = 0, side = 0, steel = false) {
    const bank = [0, 3, 13].map((limit) => (count > limit ? 0.8 : 0));
    const axis = [0, 1, 0, 1, 0, 0];
    const view = side ? [40, 0, side, 130, 0, 1, 0, 1, 0, 0] : [10, 0, 500, 0, 0, 0, 1, 1, 0, 0];
    const heavy = [0, side || (ship ? 350 : 600), 0, ...axis];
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
      -0.75072,
      0.31128,
      0.58269,
      2.6,
      431,
      6,
      ...axis,
      2.6,
      431,
      -6,
      ...axis,
    ];
    lens.frame();
    const encoder = device.createCommandEncoder();
    encoder
      .beginRenderPass({
        colorAttachments: [
          {
            view: gpu.getCurrentTexture().createView(),
            loadOp: 'clear',
            storeOp: 'store',
            clearValue: steel ? [0.48, 0.48, 0.48, 1] : [0, 0, 0, 1],
          },
        ],
      })
      .end();
    device.queue.submit([encoder.finish()]);
    window.rookLoad.frames++;
    lens.read([`client Output StarbaseLens ${sample.join(' ')}`]);
    copy.drawImage(canvas, 0, 0);
    const pixels = copy.getImageData(0, 0, n, n).data;
    if (steel) {
      function green(x, y) {
        let sum = 0;
        for (let i = x - 3; i <= x + 3; i++) {
          for (let j = y - 1; j <= y + 1; j++) sum += pixels[4 * (i + n * j) + 1];
        }
        return sum / 21;
      }
      return [green(256, 422), green(256, 256), green(194, 422), green(256, 77)];
    }
    if (side) {
      const rows = side < 100 ? n : Math.floor(n * 0.8);
      let stray = 0;
      for (let i = 0; i < n * rows; i++) {
        if (pixels[4 * i + 1] > 25) stray++;
      }
      return stray;
    }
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
  const stray = [apertures(1.1, 0, 0, 48), apertures(10.5, 33, 0, 500)];
  const patina = [1, 44, 1].map((time) => apertures(time, 0, 0, 400, true));
  device.destroy();
  return { rows, stray, patina };
}

test('flight separates the bells, confines the vapor and heats only exposed metal', async () => {
  const tab = await openTab({
    pagePath: 'play.js',
    profiles: tmpdir(),
    env: {
      ROBLOX_PACKAGES: fileURLToPath(new URL('starbase/packages/', import.meta.url)),
      ADDON: fileURLToPath(new URL('starbase/', import.meta.url)),
    },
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
    const { rows: banks, stray, patina } = result.value;
    const [clean, caught, reset] = patina;

    assert.ok(caught[0] < clean[0] - 22, 'steel beside the engines stayed clean');
    assert.deepEqual(reset, clean, 'new flight carried over the previous burn');
    for (const i of [1, 2, 3])
      assert.ok(Math.abs(clean[i] - caught[i]) < 3, 'staining reached cold steel or foreground');
    assert.deepEqual(stray, [0, 0], 'steam before ignition or above the engine bay');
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
