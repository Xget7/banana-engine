// Time the real spawn view in a disposable player. Omission deliberately changes
// the image. Neither mode measures ordinary gameplay FPS or certifies a build.
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { openTab } from '../tab.mjs';
import { monitor, quiet } from './host.mjs';
import { passProbe, passTimes } from './passes.js';

function sample(schedule) {
  const original = GPUAdapter.prototype.requestDevice;
  let device,
    pending = false,
    from;
  const rows = [];
  window.passSamples = rows;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    device = await original.apply(this, args);
    return device;
  };
  import(new URL('/draw.js', location.href).href).then(({ View }) => {
    const draw = View.prototype.frame;
    View.prototype.frame = function (...args) {
      if (
        !window.rookLoad?.readyMs ||
        !device ||
        pending ||
        rows.length >= schedule.length ||
        window.passFailure
      )
        return draw.apply(this, args);
      from ??= performance.now();
      if (performance.now() - from < 3000) return draw.apply(this, args);
      const { mode, omit } = schedule[rows.length];
      const proto = GPUCommandEncoder.prototype;
      const { beginRenderPass, beginComputePass } = proto;
      const create = device.createBuffer;
      try {
        const read = passProbe(device, mode, omit);
        const changes = draw.apply(this, args);
        pending = true;
        const camera = Array.from(this.camera());
        const stats = this.stats().match(/parts \d+ meshes .*/)?.[0];
        device.queue
          .onSubmittedWorkDone()
          .then(read)
          .then((row) => rows.push({ ...row, mode, omit, camera, stats }))
          .catch((e) => {
            window.passFailure = String(e);
          })
          .finally(() => {
            pending = false;
          });
        return changes;
      } catch (e) {
        window.passFailure = String(e);
        throw e;
      } finally {
        proto.beginRenderPass = beginRenderPass;
        proto.beginComputePass = beginComputePass;
        device.createBuffer = create;
      }
    };
  });
}

const [label, experiment = 'split'] = process.argv.slice(2);
assert(
  label && /^[a-z0-9_-]+$/.test(label) && ['split', 'omit'].includes(experiment),
  'live-passes.mjs <fresh-label> [split|omit]',
);
const folder = resolve('../out/render-lab');
mkdirSync(folder, { recursive: true });
const output = resolve(folder, label + '.json');
assert(!existsSync(output), 'use a fresh report name');
const groups = [
  '',
  'ribbons',
  'world gui',
  'transparent',
  'transparent without material maps',
  'images',
  'glass',
  'opaque',
];
const schedule =
  experiment === 'omit'
    ? Array.from({ length: 4 }, () =>
        [...groups, ...groups.toReversed()].map((omit) => ({ mode: 'intact', omit })),
      ).flat()
    : Array.from({ length: 40 }, (_, i) => ({ mode: i % 2 ? 'detail' : 'intact', omit: '' }));
await quiet();
const tab = await openTab({
  focused: true,
  env: {
    WORLD: resolve('../fixtures/clearview.rbxl'),
    ADDON: '../player',
    RELAY_REPLAY: '1',
    RELAY_CACHE: resolve('../out/relay-cache'),
  },
  early: [
    '(()=>{' +
      passTimes.toString() +
      '\n' +
      passProbe.toString() +
      '\n(' +
      sample.toString() +
      ')(' +
      JSON.stringify(schedule) +
      ')})()',
  ],
});
let competing = false;
const watch = setInterval(() => {
  competing ||= monitor(tab.chromePid).competing;
}, 1000);
try {
  await tab.playable();
  await tab.until(
    'window.passSamples.length>=' + schedule.length + '||window.passFailure',
    'live GPU samples',
    120000,
  );
  const data = await tab.read('({rows:passSamples,error:window.passFailure,end:rookLoad})');
  assert.deepEqual(tab.complaints, []);
  assert(!data.error, data.error);
  assert(!competing, 'competing browser during pass diagnostics');
  assert(
    data.rows.every((r) => !r.omit || r.counts.omitted > 0),
    'missing pipeline for omission',
  );
  writeFileSync(output, JSON.stringify({ decision: 'diagnostic', experiment, ...data }), {
    flag: 'wx',
  });
  console.log(output);
} finally {
  clearInterval(watch);
  await tab.close();
}
