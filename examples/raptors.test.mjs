import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { openTab } from '../web/tab.mjs';

async function photograph() {
  const { attach } = await import('/film.js');
  const { ports } = await import('/ports.js');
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
  const axis = [0, 1, 0, 1, 0, 0];
  function render(sample, gray) {
    lens.frame();
    const encoder = device.createCommandEncoder();
    encoder
      .beginRenderPass({
        colorAttachments: [
          {
            view: gpu.getCurrentTexture().createView(),
            loadOp: 'clear',
            storeOp: 'store',
            clearValue: [gray, gray, gray, 1],
          },
        ],
      })
      .end();
    device.queue.submit([encoder.finish()]);
    window.rookLoad.frames++;
    lens.read([`client Output StarbaseLens ${sample.join(' ')}`]);
    copy.drawImage(canvas, 0, 0);
    return copy.getImageData(0, 0, n, n).data;
  }
  function shieldNoise() {
    const camera = [
      67, 11.577, 12.77, -6.92, -0.2601, 0.70746, 0.65715, -0.58001, 0.42964, -0.6921,
    ];
    const body = [0.83413, 0.55157, 0, 0, 0, -1];
    const stages = [-51.51, -34.06, 0, ...body, 0, 0, 0, ...body];
    const events = [0, 0, 0, 0, -10, -10, -10, -10, -10, 0, 0, 0];
    const light = [119, 0.78659, 0.61594, 0.04357];
    const arms = [0, 120, 6, ...axis, 0, 120, -6, ...axis];
    const lens = [13.77, 0, 0, 0, ...camera, ...stages, ...events, ...light, ...arms];
    const pixels = render([...lens, 52000, 47, 136, 0], 0.48);
    let noise = 0;
    for (let y = 145; y < 195; y++)
      for (let x = 26; x < 86; x++) {
        const k = (y * n + x) * 4 + 1;
        if (Math.abs(pixels[k] - pixels[k + 4]) > 4) noise++;
      }
    return noise / 3000;
  }
  function cloudCover() {
    const camera = [9.1, 1150, 7, -2650, -0.2707, 0.4427, -0.8548, -0.9534, 0, 0.3019];
    const bodies = [2138, 6066, 80, ...axis, 6489, 8373, 0, ...axis];
    const light = [119, 0.79, 0.62, 0.04];
    const arms = [0, 120, 6, ...axis, 0, 120, -6, ...axis];
    const coast = [89432, 88.4, 255.5, 0];
    const view = [21.83, 0, 0, 0, ...camera, ...bodies, ...Array(12).fill(0), ...light, ...arms];
    const pixels = render([...view, ...coast], 0);
    let bright = 0;
    for (let i = 1; i < pixels.length; i += 4) if (pixels[i] > 48) bright++;
    return bright / (n * n);
  }
  function entry(heat, t) {
    const camera = [40, 0, 400, 130, ...axis];
    const bodies = [0, 400, 0, ...axis, 0, 730, 0, ...axis];
    const events = [0, 0, 0, 0, -10, -10, -10, -10, -10, 0, 0, 0];
    const arms = [0, 120, 6, ...axis, 0, 120, -6, ...axis];
    const air = [3.6, 109000, heat, 5300, t, 280, 1030, 100, heat];
    const view = [23.6, 0, 0, 0, ...camera, ...bodies, ...events, 119, -0.75, 0.31, 0.58, ...arms];
    const coast = [15300, 104, 349.6, 1, 0, 0, ...Array(42).fill(0)];
    render([...view, ...coast, ...air], 0.48);
    return copy.getImageData(283, 392, 11, 58).data;
  }
  function apertures(time, count, ship = 0, side = 0, steel = false, live = 0) {
    const bank = [0, 3, 13].map((limit) => (count > limit ? 0.8 : 0));
    const view = side ? [40, 0, side, 130, 0, 1, 0, 1, 0, 0] : [10, 0, 500, 0, 0, 0, 1, 1, 0, 0];
    if (live) view.splice(0, 7, 20, 0, 554, 94, 0, 1, 0);
    const relight = count === 12;
    if (relight)
      view.splice(
        0,
        10,
        54.29,
        468.2,
        1450.54,
        -96.45,
        0.0279,
        0.9812,
        -0.1911,
        -0.9011,
        -0.0581,
        -0.4297,
      );
    const bench = count === 1;
    if (bench) view.splice(0, 4, 16, 0.61307, 563.45, 17);
    const mount = side === 48 && count > 0;
    if (mount) view[2] = 10;
    const heavy = [0, side || (ship ? 350 : 600), 0, ...axis];
    if (relight) heavy.splice(0, 9, 440.47, 1492.81, 0, 0.5505, 0.8349, 0, 0.8349, -0.5505, 0);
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
      count === 9 ? 1 : 0,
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
    if (!steel) {
      let phase = live ? [260, live, 16, 0] : [-1, 0, 0, 0];
      let flow = [
        count === 9 ? 0 : bank[0],
        bank[0],
        count === 9 ? 0 : bank[1],
        bank[1],
        bank[2],
        ship ? 0.9 : 0,
        ship === 6 ? 0.9 : 0,
      ];
      if (relight) {
        phase = [1505.4, 112.383, 368.727, 1];
        flow = [0, 0.84, 0.89, 0.89, 0, 0, 0];
      } else if (bench) {
        phase = [550, live, 376, 4];
        flow = [live > 122 ? 0 : 0.84, 0, 0, 0, 0, 0, 0];
      }
      sample.push(
        ...phase,
        0,
        0,
        ...flow.flatMap((x) => [x, 0.72, 0.6]),
        ...flow.flatMap((x) => [x, x, x]),
      );
    }
    const pixels = render(sample, steel ? 0.48 : 0);
    if (relight) {
      let amber = 0;
      for (let y = 289; y < 325; y++) {
        const x = Math.round(268 + 0.59 * (y - 289));
        for (let dx = -5; dx <= 5; dx++) {
          const k = 4 * (y * n + x + dx);
          amber += pixels[k] - pixels[k + 2];
        }
      }
      return amber / (36 * 11);
    }
    if (bench) return copy.getImageData(204, 193, 104, 172).data;
    if (live) return copy.getImageData(195, 192, 122, 215).data;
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
    if (mount) {
      let intensity = 0;
      for (let x = 242; x < 270; x++) {
        intensity = Math.max(intensity, pixels[(256 * n + x) * 4 + 1]);
      }
      return intensity;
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
    const visible = [];
    const bells = ship ? ports.slice(33) : ports.slice(0, 33);
    const focal = n / (2 * Math.tan((view[0] * Math.PI) / 360));
    for (const [i, [x, y, z, radius]] of bells.entries()) {
      const scale = focal / ((ship ? stage : heavy)[1] + y - view[2]);
      const cx = n / 2 + x * scale;
      const cy = n / 2 - z * scale;
      const r = radius * 0.4 * scale;
      let hot = 0,
        total = 0;
      for (let v = Math.floor(cy - r); v <= cy + r; v++) {
        for (let u = Math.floor(cx - r); u <= cx + r; u++) {
          if ((u + 0.5 - cx) ** 2 + (v + 0.5 - cy) ** 2 > r * r) continue;
          hot += lit[v * n + u];
          total++;
        }
      }
      if (hot > total * 0.9) visible.push(i);
      else if (hot > total * 0.1) throw Error(`partially obscured nozzle ${i} at ${time}`);
    }
    let distinct = 0;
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
      if (area > 64) distinct++;
    }
    return { distinct, visible };
  }
  const rows = [
    apertures(12.3, 33),
    apertures(27.8, 13),
    apertures(28.1, 9),
    apertures(30.8, 3),
    apertures(14.7, 0, 3),
    apertures(18.1, 0, 6),
    apertures(41, 0),
  ];
  const stray = [apertures(1.1, 0, 0, 48), apertures(10.5, 33, 0, 500)];
  const relight = apertures(25.03, 12);
  const mount = apertures(2.62, 33, 0, 48);
  const patina = [1, 44, 1].map((time) => apertures(time, 0, 0, 400, true));
  const [a, b] = [23, 23.05].map((live) => apertures(10.98, 33, 0, 0, false, live));
  const [lit, later, off] = [121, 121.05, 123].map((t) => apertures(31, 1, 0, 0, false, t));
  function change(first, second, channel = 1) {
    let total = 0;
    for (let i = channel; i < first.length; i += 4) total += Math.abs(first[i] - second[i]);
    return (4 * total) / first.length;
  }
  const coast = entry(0, 129),
    hot = entry(0.48, 129),
    after = entry(0.48, 129.08);
  const clouds = cloudCover();
  const shield = shieldNoise();
  device.destroy();
  return {
    shield,
    clouds,
    compression: change(coast, hot, 0),
    wake: change(hot, after, 0),
    rows,
    stray,
    patina,
    mount,
    relight,
    movement: change(a, b),
    near: change(lit, later),
    dark: change(off, new Uint8Array(off.length)),
  };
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
    assert.ok(
      result.value.clouds > 0.01 && result.value.clouds < 0.45,
      `expected scattered clouds above the coast, cover ${result.value.clouds}`,
    );
    assert.ok(
      result.value.compression > 7 && result.value.wake > 2,
      `missing or still air around the skirt during unpowered entry, heating ${result.value.compression} movement ${result.value.wake}`,
    );
    assert.ok(
      result.value.shield < 0.013,
      `sparkling heat shield at separation, variation ${result.value.shield}`,
    );
    assert.ok(
      result.value.movement > 6,
      `stationary plume at fixed camera, change ${result.value.movement}`,
    );
    assert.ok(
      result.value.relight > 28,
      `distant clouds obscured the ignition, color difference ${result.value.relight}`,
    );
    assert.ok(result.value.near > 12, `motionless gas at the nozzle, change ${result.value.near}`);
    assert.ok(result.value.dark < 4, `spent jet kept glowing at ${result.value.dark}`);
    assert.ok(
      result.value.mount < 36,
      `flames pierced the launch table at intensity ${result.value.mount}`,
    );

    assert.ok(caught[0] < clean[0] - 22, 'steel beside the engines stayed clean');
    assert.deepEqual(reset, clean, 'new flight carried over the previous burn');
    for (const i of [1, 2, 3])
      assert.ok(Math.abs(clean[i] - caught[i]) < 3, 'staining reached cold steel or foreground');
    assert.deepEqual(stray, [0, 0], 'steam before ignition or above the engine bay');
    const counts = [33, 13, 9, 3, 3, 6, 0];
    for (const [i, { distinct, visible }] of banks.entries()) {
      assert.equal(distinct, counts[i], 'jets merged at the nozzle');
      const rings = Array.from({ length: counts[i] === 9 ? 13 : counts[i] }, (_, n) => n);
      const firing = counts[i] === 9 ? rings.filter((n) => ![2, 5, 8, 11].includes(n)) : rings;
      assert.deepEqual(visible, firing, 'wrong set of illuminated nozzles');
    }
  } finally {
    await tab.close();
  }
});
