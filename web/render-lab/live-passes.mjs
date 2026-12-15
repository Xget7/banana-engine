// Time the real spawn view in a disposable player. Omission deliberately changes
// the image. No mode measures ordinary gameplay FPS or certifies a build.
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { openTab } from '../tab.mjs';
import { monitor, quiet } from './host.mjs';
import { passProbe, passTimes } from './passes.js';
import {
  materials,
  pipelines,
  shaderControls,
  shaderSchedule,
  verifyPairs,
} from './shader-pairs.mjs';

function sample(schedule, pipeline) {
  const original = GPUAdapter.prototype.requestDevice;
  const paired = schedule[0].shader !== undefined;
  let controls, requested;
  let device,
    pending = false,
    from;
  const rows = [];
  window.passSamples = rows;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    device = await original.apply(this, args);
    if (paired) {
      controls =
        typeof pipeline === 'string'
          ? { general: shaderControls(device, pipeline) }
          : Object.fromEntries(
              Object.entries(pipeline).map(([key, label]) => [
                key,
                shaderControls(device, label, true),
              ]),
            );
    }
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
      if (paired && (window.rookLoad.pending || requested !== window.rookLoad.requested)) {
        if (rows.length) window.passFailure = 'content changed during shader comparison';
        requested = window.rookLoad.requested;
        from = performance.now();
        return draw.apply(this, args);
      }
      from ??= performance.now();
      if (performance.now() - from < (paired ? 10000 : 3000)) return draw.apply(this, args);
      const { mode, omit, shader } = schedule[rows.length];
      const proto = GPUCommandEncoder.prototype;
      const { beginRenderPass, beginComputePass } = proto;
      const create = device.createBuffer;
      try {
        const read = passProbe(device, mode, omit, controls?.[shader]);
        const changes = draw.apply(this, args);
        pending = true;
        const camera = Array.from(this.camera());
        const stats = this.stats().match(/parts \d+ meshes .*/)?.[0];
        device.queue
          .onSubmittedWorkDone()
          .then(read)
          .then((row) => rows.push({ ...row, mode, omit, shader, camera, stats }))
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
  label &&
    /^[a-z0-9_-]+$/.test(label) &&
    ['split', 'omit', ...Object.keys(pipelines), 'materials'].includes(experiment),
  'live-passes.mjs <fresh-label> [split|omit|tiled|opaque|mapless|uv|materials]',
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
const target = experiment === 'materials' ? materials : pipelines[experiment];
const schedule = target
  ? shaderSchedule(experiment)
  : experiment === 'omit'
    ? Array.from({ length: 4 }, () =>
        [...groups, ...groups.toReversed()].map((omit) => ({ mode: 'intact', omit })),
      ).flat()
    : Array.from({ length: 40 }, (_, i) => ({ mode: i % 2 ? 'detail' : 'intact', omit: '' }));
await quiet();
const tab = await openTab({
  focused: true,
  query: process.env.QUERY || 'play',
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
      '\n' +
      shaderControls.toString() +
      '\n(' +
      sample.toString() +
      ')(' +
      JSON.stringify(schedule) +
      ',' +
      JSON.stringify(target ?? null) +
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
    target ? 220000 : 120000,
  );
  const data = await tab.read('({rows:passSamples,error:window.passFailure,end:rookLoad})');
  assert.deepEqual(tab.complaints, []);
  assert(!data.error, data.error);
  assert(!competing, 'competing browser during pass diagnostics');
  if (target) data.comparison = verifyPairs(data.rows, experiment);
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
