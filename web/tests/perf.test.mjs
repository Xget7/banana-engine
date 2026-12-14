import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describe, lines, meter } from '../perf.js';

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
