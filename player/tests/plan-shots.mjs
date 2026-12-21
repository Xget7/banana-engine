import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { openTab } from '../../web/tab.mjs';

const planner = readFileSync(new URL('../planner.luau', import.meta.url), 'utf8');
const scene = readFileSync(new URL('./plan-shots.luau', import.meta.url), 'utf8');
const output = new URL('../plan-shots/', import.meta.url);
function section(start, end) {
  const first = planner.indexOf(start);
  const last = planner.indexOf(end, first);
  assert.ok(first >= 0 && last > first, 'Missing recipe source ' + start);
  return planner.slice(first, last);
}
const recipes =
  section('local V, CF, rgb', 'local jobs') +
  section('local function block', 'local function report');

function watch() {
  const send = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (data, ...args) {
    if (data?.advance && !window.stage) {
      const strip = document.createElement('canvas');
      strip.width = 768;
      strip.height = 120;
      const context = strip.getContext('2d');
      context.imageSmoothingQuality = 'high';
      const stage = {
        frames: 0,
        warmup: -1,
        run: (script) => this.postMessage({ script, server: false }),
        save: () => strip.toDataURL('image/png'),
      };
      window.stage = stage;
      this.addEventListener('message', ({ data }) => {
        for (const line of data.logs || []) {
          if (line.includes('client Error')) stage.error = line;
          if (line.includes('STAGE READY')) stage.ready = true;
          if (line.includes('PANEL READY')) stage.warmup = 8;
        }
        if (stage.warmup < 0 || stage.warmup-- > 0) return;
        const x = (stage.frames % 4) * 192;
        context.drawImage(document.querySelector('canvas'), x, 0, 192, 120);
        const pixels = context.getImageData(x, 0, 192, 120).data;
        if (new Set(new Uint32Array(pixels.buffer)).size < 12) stage.error = 'Empty panel';
        stage.frames++;
      });
    }
    return send.call(this, data, ...args);
  };
}

const tab = await openTab({
  query: 'play&bake&nativeResolution&overlap=off',
  early: [`(${watch})()`],
  env: {
    WORLD: fileURLToPath(new URL('../../web/baseplate.rbxlx', import.meta.url)),
    RELAY_REPLAY: '1',
    PERF: '/dev/null',
    ADDON: '',
  },
});
async function render(script, condition) {
  await tab.read(`stage.run(${JSON.stringify(script)})`);
  await tab.until(`stage.error || rookLoad.error || ${condition}`, condition);
  const error = await tab.read('stage.error || rookLoad.error');
  if (error) throw Error(error);
}
try {
  await tab.send('Emulation.setDeviceMetricsOverride', {
    width: 768,
    height: 480,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await tab.playable();
  await render(recipes + scene, 'stage.ready');
  mkdirSync(output, { recursive: true });
  let frame = 0;
  for (const kind of ['tree', 'lights', 'bench', 'path']) {
    for (let step = 1; step <= 4; step++) {
      await render(`workspace.PlanShot:Fire("${kind}", ${step})`, `stage.frames === ${++frame}`);
    }
    const encoded = await tab.read('stage.save()');
    assert.ok(encoded.startsWith('data:image/png;base64,'));
    const bytes = Buffer.from(encoded.split(',')[1], 'base64');
    writeFileSync(new URL(kind + '.png', output), bytes);
    console.log(kind, bytes.length);
  }
} finally {
  await tab.close();
}
