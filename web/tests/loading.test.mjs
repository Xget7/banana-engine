import assert from 'node:assert/strict';
import { test } from 'node:test';
import { observeContent } from '../checks/loading/steady.mjs';
import { checkRest, verifyWalk, walk } from '../checks/loading/walk.mjs';
import { coveredFrames, loading } from '../loading.js';

test('the walking route releases each key even on an interrupted hold', async () => {
  const keys = [];
  const tab = {
    until: () => {},
    read: () => 85,
    send(method, { type, code }) {
      assert.equal(method, 'Input.dispatchKeyEvent');
      keys.push([type, code]);
    },
  };
  assert.equal(await walk(tab, 10000, (ms) => assert.equal(ms, 1250)), 85);
  assert.equal(keys.length, 24);
  for (let i = 0; i < keys.length; i += 2) {
    const code = i % 4 ? 'KeyS' : 'KeyW';
    assert.deepEqual(keys.slice(i, i + 2), [
      ['keyDown', code],
      ['keyUp', code],
    ]);
  }
  await assert.rejects(
    walk(tab, 10000, () => {
      throw Error('stopped');
    }),
    /stopped/,
  );
  assert.deepEqual(keys.at(-1), ['keyUp', 'KeyW']);
});

test('walking measurements require motion, stable content, full scales and 4x MSAA', () => {
  const sample = { renderScale: 1, lodScale: 1, camera: [0, 0, 12] };
  const check = (override, idleSince = 85, renderStats = 'samples 4', adaptive = false) =>
    verifyWalk(
      {
        idleSince,
        renderStats,
        render: { rows: [{ ...sample, ...override }, { camera: [0, 0, 4] }] },
      },
      85,
      adaptive,
    );
  assert.deepEqual(check({}), { zSpan: 8 });
  assert.deepEqual(check({ renderScale: 0.5 }, 85, 'samples 4', true), {
    zSpan: 8,
    adaptive: true,
    renderScale: [0.5, 0.5],
    lodScale: [1, 1],
  });
  assert.throws(() => check({ renderScale: NaN }, 85, 'samples 4', true), /adaptive scales/);
  assert.throws(() => check({ camera: [0, 0, 4] }, 85, 'samples 4', true), /camera/);
  assert.throws(() => check({ camera: [1, 1, 4] }), /camera/);
  assert.throws(() => check({ lodScale: 0.7 }), /fixed detail/);
  assert.throws(() => check({ renderScale: 0.5 }), /full resolution/);
  assert.throws(() => check({}, 200), /content changed/);
  assert.throws(() => check({}, 85, 'samples 1'));
});

test('steady sampling restarts after late requests, even without a new draw', () => {
  const clock = {};
  const { status, submitted } = loading();
  const update = (step, requested, pending, presented = true) => {
    const at = 1000 + step * 20;
    submitted(at, step, { requested, pending, failed: 0, cancelled: 0 }, [0, 0, 0], presented);
    observeContent(clock, status, at);
    return clock.idleSince;
  };
  assert.equal(update(0, 1, 0), null);
  assert.equal(update(30, 1, 0), null);
  assert.equal(update(31, 1, 0), 1620);
  assert.equal(update(32, 1, 0), 1620);
  assert.equal(update(33, 2, 1, false), null);
  assert.equal(update(34, 2, 0, false), 1680);
  assert.equal(update(35, 3, 0, false), 1700);
  assert.equal(update(36, 3, 0), 1700);
});

function fixture() {
  const { status, submitted } = loading();
  const frame = (step, requested = 0, pending = 0, failed = 0, cancelled = 0) =>
    submitted(1000 + step * 20, step, { requested, pending, failed, cancelled }, [4, 2, 3]);
  return { status, frame };
}

test('an empty world needs simulation progress and a further frame', () => {
  const { status, frame } = fixture();
  assert.equal(frame(0), false);
  assert.equal(frame(0), false);
  assert.equal(frame(30), false);
  assert.equal(frame(31), true);
  assert.equal(status.state, 'ready');
  assert.equal(status.firstFrameMs, 1000);
  assert.equal(status.idleMs, 1000);
  assert.equal(status.readyMs, 1620);
  assert.deepEqual([status.frames, status.stepsMs, status.packetMs, status.drawMs], [4, 16, 8, 12]);
});

test('a later request blocks release even on the last frame, regardless of elapsed time', () => {
  const { status, frame } = fixture();
  frame(0);
  frame(30);
  assert.equal(frame(31, 2, 2), false);
  assert.equal(frame(310000, 2, 1), false);
  assert.equal(status.idleMs, null);
  assert.equal(status.completed, 1);
  assert.equal(frame(310010, 2), false);
  assert.equal(frame(310040, 2), false);
  assert.equal(frame(310041, 2), true);
  assert.equal(status.idleMs, 1000 + 310010 * 20);
});

test('work entirely between frames restarts settling, subsequent streaming never reopens it', () => {
  const { status, frame } = fixture();
  frame(0, 2, 2);
  frame(1, 2);
  frame(31, 2);
  assert.equal(frame(32, 3), false);
  assert.equal(frame(61, 3), false);
  assert.equal(frame(62, 3), false);
  assert.equal(frame(63, 3), true);
  assert.equal(frame(64, 6, 3), false);
  assert.equal(status.atReady.pending, 0);
  assert.equal(status.atReady.requested, 3);
  assert.equal(status.pending, 3);
  assert.equal(frame(100, 6), false);
  assert.equal(frame(131, 6), false);
  assert.equal(frame(132, 6), false);
  assert.equal(status.readyMs, 1000 + 63 * 20);
});

test('failed and cancelled work cannot be reported as success', () => {
  for (const [failed, cancelled] of [
    [1, 0],
    [0, 1],
    [1, 1],
  ]) {
    const { status, frame } = fixture();
    frame(0, 3, 1);
    frame(1, 3, 0, failed, cancelled);
    frame(31, 3, 0, failed, cancelled);
    assert.equal(frame(32, 3, 0, failed, cancelled), true);
    assert.equal(status.state, 'degraded');
    assert.equal(status.completed - status.failed, 3 - failed - cancelled);
  }
});

test('a fatal error remains visible even if another packet arrives', () => {
  const { status, frame } = fixture();
  frame(0);
  frame(30);
  status.state = 'error';
  assert.equal(frame(31), false);
  assert.equal(status.readyMs, null);
  assert.equal(status.state, 'error');
});

test('inconsistent counters fail explicitly', () => {
  const { frame } = fixture();
  assert.throws(() => frame(1, 1, 2), /Invalid content/);
  assert.throws(() => frame(1, 4, 2, 2, 1), /Invalid content/);
  frame(2, 4, 1);
  assert.throws(() => frame(3, 3), /Invalid content/);
});

test('stage only covered packets with pending work, preserving periodic and settling draws', () => {
  const stage = coveredFrames(true);
  assert.equal(stage(0, true, 1, 100), false);
  assert.equal(stage(10, true, 1, 100), true);
  assert.equal(stage(11, true, 0, 100), false);
  assert.equal(stage(15, false, 8, 100), false);
  assert.equal(stage(16, true, 8, 16 * 1024 * 1024), false);
  assert.equal(stage(215, true, 1, 100), true);
  assert.equal(stage(216, true, 1, 100), false);
  const off = coveredFrames(false);
  off(0, true, 10, 1);
  assert.equal(off(1, true, 10, 1), false);
});

test('entering a continuous stream is explicit and never fabricates readiness', () => {
  const gate = loading();
  const frame = (step, pending) =>
    gate.submitted(
      1000 + step * 20,
      step,
      { requested: 9, pending, failed: 0, cancelled: 0 },
      [1, 2, 3],
    );
  assert.equal(gate.enterPartial(100000), false);
  frame(0, 7);
  assert.equal(gate.enterPartial(15999), false);
  frame(750, 7);
  assert.equal(gate.status.state, 'loading');
  assert.equal(gate.enterPartial(16000), true);
  assert.equal(gate.status.state, 'partial');
  assert.equal(gate.status.readyMs, null);
  assert.equal(gate.enterPartial(16001), false);
  frame(751, 0);
  frame(781, 0);
  assert(frame(782, 0));
  assert.equal(gate.status.state, 'ready');
  assert.equal(gate.status.atReady.pending, 0);
});

test('early entry counts successful loads and keeps the real settlement gate', () => {
  const gate = loading();
  const frame = (step, pending) =>
    gate.submitted(
      step * 20,
      step,
      { requested: 2922, pending, failed: 39, cancelled: 3 },
      [0, 0, 0],
    );
  assert.equal(gate.enterPartial(1, 440), false);
  frame(1, 2441);
  assert.equal(gate.enterPartial(20, 440), false);
  frame(2, 2440);
  assert.equal(gate.enterPartial(40, 440), true);
  assert.equal(gate.status.loadedAtEntry, 440);
  assert.equal(gate.status.readyMs, null);
  assert.equal(gate.enterPartial(50, 440), false);
  assert.equal(frame(3, 0), false);
  assert.equal(frame(33, 0), false);
  assert.equal(frame(34, 0), true);
  assert.equal(gate.status.state, 'degraded');
  assert.equal(gate.status.enteredMs, 40);
  assert.equal(gate.status.readyMs, 680);
});

test('a finished batch skips partial entry', () => {
  const gate = loading();
  gate.submitted(0, 0, { requested: 500, pending: 0, failed: 0, cancelled: 0 }, [0, 0, 0]);
  assert.equal(gate.enterPartial(1, 440), false);
});

test('a staged snapshot waits for a presentation before reporting ready', () => {
  const gate = loading();
  const frame = (step, presented) =>
    gate.submitted(
      step * 20,
      step,
      { requested: 2, pending: 0, failed: 0, cancelled: 0 },
      [0, 0, 0],
      presented,
    );
  frame(0, true);
  frame(30, false);
  assert.equal(frame(31, false), false);
  assert.equal(gate.status.readyMs, null);
  assert.equal(frame(32, true), true);
  assert.equal(gate.status.frames, 2);
  assert.equal(gate.status.staged, 2);
});

test('a still camera must return to canvas resolution after walking', async () => {
  const events = [];
  const create = (last) => {
    const sizes = ['1280x813', '640x407', last];
    return {
      until: async () => {},
      read: async (query) =>
        query === 'renderRows.length'
          ? 1
          : {
              width: 1280,
              height: 813,
              camera: [0, 0, sizes.length],
              scene: sizes.shift(),
            },
      send: async (_, { type }) => events.push(type),
    };
  };
  const record = await checkRest(create('1280x813'));
  assert.equal(record.moving.scene, '640x407');
  assert.deepEqual(events, ['keyDown', 'keyUp']);
  await assert.rejects(checkRest(create('640x407')), /1280x813/);
});

test('distance detail clears on movement and returns after the native frame', async () => {
  const run = async (leak) => {
    const phases = [true, leak, false, true];
    return checkRest(
      {
        until: async () => {},
        send: async () => {},
        read: async (query) => {
          if (query === 'renderRows.length') return 1;
          const moving = phases.length === 3;
          const refined = phases.shift();
          return {
            width: 1280,
            height: 813,
            scene: moving ? '640x407' : '1280x813',
            camera: [0, 0, moving ? 1 : 0],
            refined,
            proxies: refined ? 120 : 200,
            triangles: refined ? 1220 : 1020,
          };
        },
      },
      true,
    );
  };
  const record = await run(false);
  assert.equal(record.native.refined, false);
  assert.equal(record.stoppedAgain.refined, true);
  await assert.rejects(run(true), /true !== false/);
});
