import assert from 'node:assert/strict';
import { test } from 'node:test';
import { benchmarkReport, describe, gameplayTrial, lines, meter } from '../perf.js';

test('describe gives the middle, the worst twentieth, the worst and the mean', () => {
  const d = describe(Array.from({ length: 100 }, (_, i) => i + 1));
  assert.deepEqual(d, { p50: 51, p95: 96, max: 100, mean: 50.5 });
  assert.deepEqual(describe([]), { p50: 0, p95: 0, max: 0, mean: 0 });
});

test('a game drawn every 16.7 ms, a step a frame, runs at 60 frames a second and full speed', () => {
  const m = meter();
  for (let i = 0; i < 120; i++)
    m.sample({
      at: (i * 1000) / 60,
      trip: 6,
      step: 3,
      packet: 1,
      draw: 2,
      steps: 1,
      bytes: 500,
      files: 0,
    });
  const s = m.summary();
  assert.equal(s.frames, 119);
  assert.equal(Math.round(s.fps), 60);
  assert.equal(+s.slowdown.toFixed(3), 1);
  assert.equal(s.wait.mean, 2);
  assert.equal(s.worst, 'step');
});

test('a slow step shows as few frames a second, a slow game, and names the step', () => {
  const m = meter();
  // Three frames a second, four steps each (the most a trip advances): the game runs at a fifth of its speed.
  for (let i = 0; i < 30; i++)
    m.sample({
      at: i * 333.33,
      trip: 330,
      step: 300,
      packet: 5,
      draw: 10,
      steps: 4,
      bytes: 9000,
      files: 2,
    });
  const s = m.summary();
  assert.equal(Math.round(s.fps), 3);
  assert.equal(+s.slowdown.toFixed(1), 5);
  assert.equal(s.worst, 'step');
  assert.equal(s.files.mean, 2);
  assert.match(lines(s)[0], /^3 fps {3}game at 20% speed {3}slowest: step$/);
});

test('a slow draw is named, and a pause is not counted as a frame', () => {
  const m = meter();
  m.sample({ at: 0, trip: 5, step: 2, packet: 1, draw: 40, steps: 1 });
  m.sample({ at: 50, trip: 5, step: 2, packet: 1, draw: 40, steps: 1 });
  m.pause();
  m.sample({ at: 60000, trip: 5, step: 2, packet: 1, draw: 40, steps: 1 });
  m.sample({ at: 60050, trip: 5, step: 2, packet: 1, draw: 40, steps: 1 });
  const s = m.summary();
  assert.equal(s.frames, 2);
  assert.equal(s.frame.max, 50);
  assert.equal(s.worst, 'draw');
});

test('the meter keeps only its last frames', () => {
  const m = meter(10);
  for (let i = 0; i < 50; i++) m.sample({ at: i * 10, steps: 1 });
  assert.equal(m.summary().frames, 10);
  assert.equal(m.summary().total, 50);
});

test('staged updates count toward simulation speed but never inflate display fps', () => {
  const m = meter();
  m.sample({ at: 0 });
  for (let i = 1; i <= 6; i++)
    m.sample({ at: (i * 100) / 6, steps: 1, staged: i < 6, draw: 1, bytes: 100 });
  const { frames, fps, slowdown, bytes, draw } = m.summary();
  assert.equal(frames, 1);
  assert.equal(fps, 10);
  assert.equal(slowdown, 1);
  assert.equal(bytes.mean, 600);
  assert.equal(draw.mean, 6);
});

test('benchmark waits for settlement and restarts when hidden or resized', () => {
  const sample = gameplayTrial();
  const load = {
    step: 0,
    readyMs: null,
    requested: 42,
    pending: 0,
    failed: 2,
    cancelled: 0,
    secret: 'private',
  };
  const canvas = { width: 800, height: 600 };
  const frame = (at, hidden = false) => sample(at, load, canvas, hidden);
  assert.equal(frame(100), undefined);
  load.readyMs = 1000;
  frame(1000);
  assert.deepEqual(frame(3000), { remaining: 15 });
  frame(4500, true);
  assert.equal(frame(9500), undefined);
  frame(11500);
  canvas.width = 900;
  assert.equal(frame(13500), undefined);
  frame(15500);
  let result;
  for (let i = 1; i <= 150; i++) {
    load.step += 6;
    result = frame(15500 + 100 * i);
  }
  assert.equal(result.simulationHz, 60);
  assert.equal(result.fps, 10);
  assert.equal(result.nativeFrames, null);
  assert.equal(result.within60Hz, 0);
  assert.equal(result.gapMs.p95, 100);
  assert.equal(result.failed, 2);
  assert.equal(result.dimensions, '900x600');
  const report = benchmarkReport(
    result,
    ['vendor', 'architecture', 'private', false],
    'private parts 10 meshes 2 mainTriangles 50 shadowTriangles 0 samples 4 lodScale 0.70 renderScale 1.00 sceneSize 900x600 gpuFrameMs 0.00 mapless 0',
  );
  assert.equal(report.mapless, 0);
  assert.equal(report.adapterSource, 'startup');
  assert.equal(report.backend, null);
  assert.equal(report.samples, 4);
  assert.equal(report.sceneSize, '900x600');
  assert.equal(report.shadowTriangles, 0);
  assert.equal(report.gpuFrameMs, null);
  assert.equal(JSON.stringify(report).includes('private'), false);
});

test('a new content batch resets resolution and frame budget counts', () => {
  const sample = gameplayTrial();
  const load = { readyMs: 1, requested: 1, pending: 0, step: 0 };
  const frame = (at, native) => sample(at, load, { width: 1200, height: 720 }, false, native);
  frame(0, false);
  frame(2000, false);
  frame(2010, false);
  load.pending++;
  assert.equal(frame(3000, false), undefined);
  load.pending--;
  frame(4000, true);
  frame(6000, true);
  frame(6010, false);
  load.requested++;
  assert.equal(frame(6020, true), undefined);
  frame(8020, true);
  frame(8036, false);
  frame(8053, true);
  const result = frame(23020, true);
  assert.equal(result.frames, 3);
  assert.equal(result.nativeFrames, 2);
  assert.equal(result.within60Hz, 1);
});

test('only the active device can confirm a DirectX backend', () => {
  const device = {
    vendor: 'amd',
    architecture: 'rdna',
    description: 'private',
    isFallbackAdapter: false,
    backend: 'D3D12',
  };
  const report = () => benchmarkReport({}, ['intel', '', 'D3D12', true], '', device);
  assert.equal(report().backend, 'd3d12');
  assert.equal(report().adapterSource, 'device');
  assert.deepEqual(report().adapter, { vendor: 'amd', architecture: 'rdna', fallback: false });
  assert(!JSON.stringify(report()).includes('private'));
  device.backend = 'D3D11';
  assert.equal(report().backend, 'd3d11');
  device.backend = 'private';
  assert.equal(report().backend, null);
  delete device.backend;
  assert.equal(report().backend, null);
});

test('older renderers and private adapter fields remain distinguishable from controls', () => {
  const { adapter, mapless, gpuFrameMs, samples } = benchmarkReport(
    { fps: 24 },
    ['', '', 'exact model', true],
    'parts 10 meshes 2 gpuFrameMs none',
  );
  assert.deepEqual(adapter, { vendor: '', architecture: '', fallback: true });
  assert.equal(mapless, null);
  assert.equal(gpuFrameMs, null);
  assert.equal(samples, null);
});
