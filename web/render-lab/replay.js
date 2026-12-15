import load, { init } from './draw.js';
import { describe } from './perf.js';
import { preload } from './preload.js';
import { throughput } from './throughput.js';

const hash = async (data) =>
  Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', data)), (n) =>
    n.toString(16).padStart(2, '0'),
  ).join('');
async function read(id) {
  const response = await fetch('tape/' + id);
  if (!response.ok) throw Error('missing packet ' + id);
  return new Uint8Array(await response.arrayBuffer());
}
function focused() {
  if (document.hidden || !document.hasFocus()) throw Error('lost focus');
}
function quality(view, stats) {
  const scene = stats.split(' mainTriangles')[0];
  const fields = Object.fromEntries(
    stats
      .matchAll(
        /(samples|lodScale|renderScale|sceneSize|particles|mainTriangles|shadowTriangles) ([0-9.x]+)/g,
      )
      .map(([, name, value]) => [name, value]),
  );
  if (Object.keys(fields).length !== 7 || +fields.renderScale !== (window.halfScene ? 0.5 : 1))
    throw Error(stats);
  return { camera: Array.from(view.camera()), scene, ...fields };
}
async function snapshot(canvas, retain) {
  const copy = document.createElement('canvas');
  copy.width = canvas.width;
  copy.height = canvas.height;
  const ctx = copy.getContext('2d');
  ctx.drawImage(canvas, 0, 0);
  const rgba = ctx.getImageData(0, 0, copy.width, copy.height).data;
  const pixels = new Uint32Array(rgba.buffer);
  const colors = new Set();
  for (let i = 0; i < pixels.length && colors.size < 64; i += 13) colors.add(pixels[i]);
  if (colors.size < 16) throw Error('blank picture');
  if (retain) {
    window.shots ??= [];
    window.shots.push(copy);
  }
  return hash(rgba);
}
export async function run(mode) {
  const started = performance.now();
  const phases = {};
  let since = started;
  const lap = (name) => {
    const now = performance.now();
    phases[name] = now - since;
    since = now;
  };
  focused();
  const raw = await read('manifest.json');
  const m = JSON.parse(new TextDecoder().decode(raw));
  const { prelude, warm, samples, entries, size } = m;
  if (
    m.version !== 1 ||
    entries.length !== prelude + warm + samples ||
    samples !== 72 ||
    warm !== 12 ||
    prelude < 1 ||
    size.join() !== '1280,812'
  )
    throw Error('invalid fixture');
  const packet = async (i) => {
    const data = await read(i);
    if (data.length !== entries[i][1] || (await hash(data)) !== entries[i][0])
      throw Error('corrupt packet ' + i);
    return data;
  };
  let device, adapter;
  const errors = [];
  const request = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    adapter = [this.info.vendor, this.info.architecture, this.info.description];
    device = await request.apply(this, args);
    device.addEventListener('uncapturederror', (e) => errors.push(e.error.message));
    device.lost.then((info) => errors.push(info.message));
    return device;
  };
  const canvas = document.querySelector('canvas');
  const divisor = mode === 'half' ? 2 : 1;
  canvas.width = size[0] / divisor;
  canvas.height = size[1] / divisor;
  await load();
  const view = await init(canvas);
  GPUAdapter.prototype.requestDevice = request;
  view.resize(canvas.width, canvas.height, ...size);
  const queue = device.queue;
  lap('init');
  let bytes = 0;
  const width = window.packetWidth;
  let staged = 0;
  for await (const data of preload(entries, 0, prelude, packet, width)) {
    staged++;
    view.stage(data);
    bytes += data.length;
    if (bytes > 12 * 1024 * 1024 || staged === prelude) {
      queue.submit([]);
      await queue.onSubmittedWorkDone();
      bytes = 0;
    }
  }
  lap('prelude');
  const packets = [];
  const inputBytes = entries.slice(prelude).reduce((sum, e) => sum + e[1], 0);
  if (inputBytes > 256 * 1024 * 1024) throw Error('sample window too large');
  for await (const data of preload(entries, prelude, entries.length, packet, width))
    packets.push(data);
  lap('window');
  const probe = window.profilePasses
    ? (await import('./passes.js')).passProbe(device, window.profilePasses)
    : null;
  const rows = [];
  let pipeline;
  performance.setResourceTimingBufferSize(2048);
  performance.clearResourceTimings();
  const measuredFrom = performance.now();
  // Read counters only outside timed frames. Keep experimental fields
  // separate from the invariants compared by the image gate.
  const counters = [];
  const checkpoints = [],
    wall = [],
    submit = [],
    wait = [];
  for (let i = 0; i < packets.length; i++) {
    const index = i - warm;
    const inspect = mode === 'images' ? index >= 0 : [0, 35, 71].includes(index);
    const stage = mode === 'apply' && index >= 0;
    focused();
    if (index === 0) lap('warmup');
    if (index === 0 && mode === 'throughput') {
      pipeline = await throughput(
        samples,
        (n) => {
          focused();
          view.frame(packets[warm + n], (m.startStep + warm + n + 1) / 60);
        },
        () => queue.onSubmittedWorkDone(),
      );
      if (errors.length) throw Error(errors.join(', '));
      const stats = view.stats();
      checkpoints.push({ ...quality(view, stats), index: samples - 1 });
      counters.push({ stats, index: samples - 1 });
      rows.push(...pipeline.rows);
      for (const row of rows) submit.push(row.submit);
      break;
    }
    const start = performance.now();
    if (stage) {
      view.stage(packets[i]);
      queue.submit([]);
    } else view.frame(packets[i], (m.startStep + i + 1) / 60);
    const sent = performance.now();
    if (inspect) {
      const stats = view.stats();
      counters.push({ index, stats });
      checkpoints.push({
        ...quality(view, stats),
        index,
        rgba: mode === 'full' || mode === 'images' ? await snapshot(canvas, mode === 'full') : null,
      });
    }
    await queue.onSubmittedWorkDone();
    const end = performance.now();
    const gpu = probe && !stage ? await probe() : undefined;
    if (index >= 0 && !inspect) {
      rows.push({ index, submit: sent - start, wait: end - sent, ...gpu });
      wall.push(end - start);
      submit.push(sent - start);
      wait.push(end - sent);
    }
    if (errors.length) throw Error(errors.join(', '));
  }
  focused();
  lap('measurement');
  const stats = view.stats();
  const reads = performance.getEntriesByType('resource').filter((e) => e.startTime >= measuredFrom);
  if (reads.length) throw Error('resource requested during replay ' + reads[0].name);
  return {
    mode,
    phases,
    width,
    rows,
    profile: window.profilePasses,
    tape: await hash(raw),
    adapter,
    threads: navigator.hardwareConcurrency,
    browser: navigator.userAgent,
    content: m.content,
    atStart: m.atStart,
    inputBytes,
    tapeBytes: entries.reduce((n, e) => n + e[2], 0),
    reads: reads.length,
    stats,
    checkpoints,
    counters,
    pipeline: pipeline && {
      elapsed: pipeline.elapsed,
      framesPerSecond: pipeline.framesPerSecond,
      latency: describe(rows.map((row) => row.latency)),
    },
    wall: pipeline ? undefined : describe(wall),
    submit: describe(submit),
    wait: pipeline ? undefined : describe(wait),
    frames: wall,
    gpuMs: mode === 'apply' ? null : Number(/gpuFrameMs ([0-9.]+)/.exec(stats)?.[1]) || null,
  };
}
