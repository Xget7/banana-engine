// The played page's loop (play.js) against a page, a worker and a clock made here, so every order of events is exact.
// Nothing is drawn: a draw takes `drawMs` of the page's time, and the worker takes `stepMs` for each game step and
// `firstMs` more for the first batch, as when it waits for a file.
// Each packet carries the game step it was made at, which is how a test knows what the page took it for.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { beforeEach, mock, test } from 'node:test';
import { describe } from '../perf.js';

// The renderer is a generated file, absent from a fresh clone.
const renderer = `data:text/javascript,${encodeURIComponent(
  'export default async () => {}; export const init = async () => globalThis.fakeView;',
)}`;
registerHooks({
  resolve: (name, context, next) =>
    name === './draw.js' ? { url: renderer, shortCircuit: true } : next(name, context),
});
const { play } = await import('../play.js');

const VSYNC = 1000 / 60;
let clock;
beforeEach(() => {
  mock.reset();
  mock.method(performance, 'now', () => clock);
  // The meter's panel and report timers play no part here.
  mock.method(globalThis, 'setInterval', () => 0);
  mock.method(globalThis, 'setTimeout', () => 0);
});

async function open(
  query,
  {
    stepMs = 2,
    drawMs = 2,
    firstMs = 0,
    backlogged = () => false,
    onDraw,
    user,
    place,
    dpr = 1,
    cssHeight = 540,
  } = {},
) {
  clock = 1000;
  // What happened, in order: `ask`, `input` and `draw` (or `stage`), each with the game step it belongs to.
  const log = [],
    trips = [],
    reports = [],
    deliveries = [];
  let frame,
    ticked = 0,
    simulated = 0,
    free = 0,
    inFlight = 0;
  const element = () => ({
    style: {},
    classList: { add() {} },
    hidden: true,
    append() {},
    addEventListener() {},
    getContext: () => ({
      drawImage() {},
      getImageData: () => ({ data: new Uint8ClampedArray(96 * 54 * 4) }),
    }),
  });
  const warning = element();
  const content = { requested: 0, pending: 0, failed: 0, cancelled: 0 };
  const canvas = Object.assign(element(), {
    width: 960,
    height: 540,
    clientWidth: 960,
    clientHeight: Math.round(cssHeight),
  });
  const sent = [];
  let observed;
  const resize = (height, ratio) => {
    globalThis.devicePixelRatio = ratio;
    canvas.clientHeight = Math.round(height);
    const box = { inlineSize: 960 * ratio, blockSize: Math.round(height * ratio) };
    observed([{ devicePixelContentBoxSize: [box] }]);
  };
  const take = (kind) => (bytes, time) => {
    const step = new Uint32Array(bytes.buffer)[0];
    const entry = { kind, step, time };
    log.push(entry);
    onDraw?.(step);
    clock += drawMs;
    entry.done = clock;
    return 1;
  };
  Object.assign(globalThis, {
    window: globalThis,
    joining: Object.assign(element(), { hidden: /paced|gpu/.test(query) }),
    hint: { ...element(), textContent: '' },
    innerWidth: 960,
    innerHeight: 540,
    devicePixelRatio: dpr,
    document: {
      hidden: false,
      hasFocus: () => true,
      addEventListener() {},
      pointerLockElement: null,
      documentElement: element(),
      body: element(),
      querySelector: () => canvas,
      getElementById: (id) => (id === 'load-warning' ? warning : element()),
      createElement: element,
    },
    addEventListener() {},
    dispatchEvent: (event) => globalThis['on' + event.type](event),
    KeyboardEvent: class {
      constructor(type, { code }) {
        Object.assign(this, { type, code, preventDefault() {} });
      }
    },
    Element: class {},
    GPUAdapter: class {
      requestDevice() {}
    },
    ResizeObserver: class {
      constructor(seen) {
        observed = seen;
      }
      observe() {}
    },
    requestAnimationFrame: (tick) => {
      const vsync = Math.max(ticked, Math.floor(clock / VSYNC)) + 1;
      frame = { tick, vsync, at: vsync * VSYNC };
      return 1;
    },
    cancelAnimationFrame: () => {
      frame = undefined;
    },
    fetch: async () => ({ json: async () => ({}) }),
    fakeView: {
      resize() {},
      enable_interactive: mock.fn(),
      stats: () => 'parts 1 meshes 1 lights 1',
      camera: () => [0, 0, 0],
      backlogged,
      frame: take('draw'),
      stage: take('stage'),
    },
  });
  // Messages are handled in order, as a worker does: what arrives during a batch waits for its end.
  const deliver = (ms) => {
    free = Math.max(free, clock) + ms;
    deliveries.push({
      at: free,
      data: {
        buffer: new Uint32Array([simulated]).buffer,
        ms: [ms, 0],
        logs: [],
        pointer: 256,
        content: { ...content },
      },
    });
  };
  const worker = {
    postMessage(message) {
      if (message.density !== undefined) sent.push(message.density);
      if (message.query) return deliver(0);
      if (!message.advance) {
        log.push({ kind: 'input', step: simulated, message });
        return;
      }
      assert.equal(++inFlight, 1, 'the worker holds one request at a time');
      simulated += message.advance;
      log.push({ kind: 'ask', step: simulated, steps: message.advance, check: message.check });
      deliver(message.advance * stepMs + (trips.length ? 0 : firstMs));
      trips.push({ asked: clock });
    },
  };
  await play(worker, {}, (report) => reports.push(report), '?' + query, user, place);
  // Runs the page's events in order of time for `ms`; one that comes while the page is busy waits for it.
  const run = async (ms) => {
    const end = clock + ms;
    for (;;) {
      const landing = !frame || deliveries[0]?.at <= frame.at;
      const next = landing ? deliveries[0] : frame;
      if (!next || next.at > end) break;
      clock = Math.max(clock, next.at);
      if (landing) {
        deliveries.shift();
        if (inFlight) {
          inFlight--;
          trips.at(-1).landed = clock;
        }
        worker.onmessage({ data: next.data });
      } else {
        frame = undefined;
        ticked = next.vsync;
        next.tick(clock);
      }
    }
    clock = Math.max(clock, end);
    await new Promise(setImmediate);
  };
  const of = (...kinds) => log.filter(({ kind }) => kinds.includes(kind));
  return {
    run,
    log,
    of,
    trips,
    reports,
    warning,
    content,
    resize,
    sent,
    load: globalThis.rookLoad,
  };
}

// Whether a batch was ever asked for before the packet of the one before it was drawn.
const overlaps = (log) =>
  log.some(
    ({ kind, step }, i) => kind === 'ask' && log[i + 1]?.kind === 'draw' && log[i + 1].step < step,
  );
// Every packet is used once, in order, as the step it was made at.
const attributed = (game) => {
  const used = game.of('draw', 'stage').map(({ step }) => step);
  const asked = [0, ...game.of('ask').map(({ step }) => step)];
  assert.deepEqual(used, asked.slice(0, used.length));
  assert(asked.length - used.length <= 1, 'at most one batch is ahead of the page');
  for (const { step, time } of game.of('draw')) assert.equal(time, step / 60);
  const { atReady, readyMs } = game.load;
  if (atReady)
    assert.equal(game.of('draw').find(({ step }) => step === atReady.step)?.done, readyMs);
};

test('the game is told the display density, whatever fraction of a pixel the canvas is tall', async () => {
  const game = await open('play', { dpr: 1.25, cssHeight: 600.6 });
  await game.run(100);
  game.resize(720.8, 1.25);
  game.resize(600.6, 1.5);
  game.resize(450.4, 2);
  assert.deepEqual(game.sent, [1.25, 1.25, 1.5, 2]);
});

test('ordinary play enables interactive rendering for profiles and places without an add-on', async () => {
  for (const [query, identity, sharp] of [
    ['play', {}, false],
    ['play', { user: '123' }, false],
    ['play&nativeResolution', { place: '456' }, false],
    ['play&sharp', { user: '123', place: '456' }, true],
  ]) {
    await open(query, identity);
    const calls = globalThis.fakeView.enable_interactive.mock.calls;
    assert.deepEqual(
      calls.map((call) => call.arguments),
      [[sharp]],
      query,
    );
  }
});

test('baking, GPU tests and paced captures keep the controlled render path', async () => {
  for (const query of ['play&bake', 'play-gpu', 'play-paced-look&fill']) {
    await open(query);
    assert.equal(globalThis.fakeView.enable_interactive.mock.callCount(), 0, query);
  }
});

test('play accepts movement without a controls hint at startup or after loading', async () => {
  const game = await open('play');
  await game.run(100);
  assert.ok(game.load.firstFrameMs != null);
  assert.equal(globalThis.hint.textContent, '');
  await game.run(1000);
  assert.equal(game.load.state, 'ready');
  assert.equal(globalThis.hint.textContent, '');
  dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyW' }));
  dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyW' }));
  assert.deepEqual(
    game
      .of('input')
      .filter(({ message }) => message.key === 'KeyW')
      .map(({ message }) => message.down),
    [true, false],
  );
});

test('late asset failures update the warning without reopening a dismissed warning', async () => {
  for (const initial of [0, 1]) {
    const { content, load, run, warning } = await open('play');
    Object.assign(content, { requested: 2, failed: initial });
    await run(1000);
    assert.equal(warning.hidden, !initial);
    Object.assign(content, { requested: 4, failed: 2 });
    await run(100);
    assert.equal(warning.hidden, false);
    assert.equal(warning.textContent, 'Content incomplete, 2 failed ×');
    assert.equal(load.state, 'degraded');
    assert.equal(load.atReady.failed, initial);
    assert.equal(globalThis.joining.hidden, true);
    content.cancelled++;
    await run(100);
    assert.equal(warning.textContent, 'Content incomplete, 2 failed, 1 cancelled ×');
    warning.onclick();
    content.failed++;
    await run(100);
    assert.equal(warning.hidden, true);
    assert.equal(load.failed, 3);
  }
});

test('the asset warning leaves after 3 seconds and returns for a later failure', async () => {
  const timers = new Map();
  let last = 0;
  mock.method(globalThis, 'setTimeout', (call, ms) => {
    if (ms === 3000) timers.set(++last, call);
    return last;
  });
  mock.method(globalThis, 'clearTimeout', (id) => timers.delete(id));
  const elapse = () => {
    assert.equal(timers.size, 1);
    for (const [id, call] of timers) {
      timers.delete(id);
      call();
    }
  };
  const { content, run, warning } = await open('play');
  Object.assign(content, { requested: 4, failed: 1 });
  await run(1000);
  assert.equal(warning.hidden, false);
  content.failed++;
  await run(100);
  elapse();
  assert.equal(warning.hidden, true);
  await run(100);
  assert.equal(warning.hidden, true);
  content.failed++;
  await run(100);
  assert.equal(warning.hidden, false);
  assert.equal(warning.textContent, 'Content incomplete, 3 failed ×');
  warning.onclick();
  elapse();
  assert.equal(warning.hidden, true);
});

test('the worker steps the game while the page draws, so a slow draw no longer slows the game', async () => {
  // Each thread alone keeps up with 60 steps a second at these costs; taking turns, they do not.
  const costs = { stepMs: 12, drawMs: 30 };
  const speed = async (query) => {
    const game = await open(query, costs);
    await game.run(10000);
    attributed(game);
    assert.equal(game.load.state, 'ready');
    return { hz: game.load.step / 10, fps: game.of('draw').length / 10, log: game.log };
  };
  const serial = await speed('play&overlap=off'),
    overlapped = await speed('play');
  assert.equal(overlaps(serial.log), false);
  assert(serial.hz < 55, 'one after the other the game runs slow: ' + serial.hz);
  assert.equal(overlaps(overlapped.log), true);
  assert(overlapped.hz > 59, 'the game keeps its speed: ' + overlapped.hz);
  assert(overlapped.fps > 2 * serial.fps, `${serial.fps} to ${overlapped.fps} frames a second`);
});

test('tests and paced runs keep one batch at a time unless the query asks for the overlap', async () => {
  for (const [query, expected] of [
    ['play', true],
    ['play&overlap=on', true],
    ['play&overlap=off', false],
    ['play-paced-look', false],
    ['play-paced-look&overlap=on', true],
    ['play-paced-look&overlap=off', false],
    ['play-gpu&overlap=on', false],
  ]) {
    const game = await open(query, { stepMs: 3, drawMs: 20 });
    await game.run(400);
    assert.equal(overlaps(game.log), expected, query);
    attributed(game);
    assert.deepEqual(game.reports, [], query);
    if (query.includes('gpu')) assert(game.of('ask').every(({ steps }) => steps === 4));
  }
});

test('a paced run reports each trip by its own steps and times, and stops at its last one', async () => {
  for (const overlap of ['on', 'off']) {
    const game = await open('play-paced-look-series&steps=200&overlap=' + overlap, {
      stepMs: 7,
      drawMs: 19,
      firstMs: 60,
    });
    await game.run(6000);
    attributed(game);
    const asks = game.of('ask');
    const [report] = game.reports;
    assert.equal(game.reports.length, 1);
    assert.equal(report.failure, undefined);
    assert.equal(report.overlap, overlap === 'on');
    assert.equal(report.steps, asks.at(-1).step);
    assert.equal(report.n, asks.length + 1);
    assert.deepEqual(
      asks.filter(({ check }) => check),
      [asks.at(-1)],
      'only the last batch is checked, and none follows it',
    );
    assert.deepEqual(report.timing.series, [
      [0, 0, 0],
      ...asks.map(({ step, steps }, i) => [step, steps * 7 + (i ? 0 : 60), 0]),
    ]);
    // The meter leaves out the first trip, which has no frame before it.
    const [, ...rest] = asks;
    assert(rest[0].steps > rest.at(-1).steps, 'the batch after the slow one catches up');
    const { perf } = report;
    assert.deepEqual(perf.steps, describe(rest.map(({ steps }) => steps)));
    assert.deepEqual(perf.step, describe(rest.map(({ steps }) => steps * 7)));
    assert.deepEqual(
      perf.trip,
      describe(game.trips.slice(1).map(({ asked, landed }) => landed - asked)),
    );
  }
});

test('a packet that lands while the GPU is behind is applied without a picture, in its turn', async () => {
  let packets = 0;
  const game = await open('play', {
    stepMs: 7,
    drawMs: 19,
    backlogged: () => ++packets % 3 === 0,
  });
  await game.run(2000);
  attributed(game);
  assert.equal(overlaps(game.log), true);
  assert(game.load.staged > 10);
  assert.equal(game.load.staged, game.of('stage').length);
  assert.equal(game.load.frames, game.of('draw').length);
});

test("a paced run's inputs reach the game before the batch after their step is asked for", async () => {
  const planned = [120, 121, 150, 180, 210];
  for (const overlap of ['on', 'off']) {
    const game = await open('play-paced-mouse&overlap=' + overlap, { stepMs: 12, drawMs: 14 });
    await game.run(10000);
    assert.equal(game.reports.length, 1);
    assert.equal(overlaps(game.log), overlap === 'on');
    const inputs = game.of('input').filter(({ message }) => !('foreground' in message));
    const asked = game.of('ask').map(({ step }) => step);
    assert.deepEqual(
      inputs.map(({ step }) => step),
      planned.map((at) => asked.find((step) => step >= at)),
    );
  }
});

test('a hidden tab takes the batch it had asked for and asks for no more until it shows', async () => {
  const game = await open('play', { stepMs: 10, drawMs: 10 });
  await game.run(500);
  while (game.of('ask').length < game.of('draw').length) await game.run(1);
  const asked = game.of('ask').length;
  document.hidden = true;
  document.onvisibilitychange();
  await game.run(5000);
  assert.equal(game.of('ask').length, asked);
  attributed(game);
  assert.equal(game.load.step, game.of('ask').at(-1).step);
  document.hidden = false;
  document.onvisibilitychange();
  await game.run(500);
  attributed(game);
  const resumed = game.of('ask')[asked];
  assert.equal(resumed.steps, 1, 'the time spent hidden is not caught up');
});

test('a draw that fails stops the game and is reported once', async () => {
  for (const overlap of ['on', 'off']) {
    const game = await open('play&overlap=' + overlap, {
      stepMs: 3,
      drawMs: 20,
      onDraw: (step) => {
        if (step > 30) throw Error('surface Lost');
      },
    });
    await game.run(2000);
    assert.deepEqual(
      game.reports.map(({ failure }) => failure),
      ['Error: surface Lost'],
    );
    assert.equal(game.log.filter(({ kind, step }) => kind === 'draw' && step > 30).length, 1);
    const last = game.of('ask').length;
    await game.run(2000);
    assert.equal(game.of('ask').length, last);
  }
});

test('fingers reach the game in canvas pixels, and none stays down', async () => {
  const game = await open('play');
  await game.run(300);
  const canvas = document.querySelector('canvas');
  canvas.setPointerCapture = () => {};
  canvas.getBoundingClientRect = () => ({
    left: 10,
    top: 20,
    width: 480,
    height: 270,
  });
  const pointer = (type, pointerId, x, y, pointerType = 'touch') =>
    canvas['onpointer' + type]({
      pointerId,
      pointerType,
      clientX: x,
      clientY: y,
      button: 0,
    });
  const told = () =>
    game
      .of('input')
      .map(({ message }) => message)
      .filter((message) => 'touch' in message || 'button' in message);
  pointer('down', 7, 110, 120);
  pointer('move', 7, 60, 70);
  pointer('move', 7, 210, 70);
  pointer('down', 8, 10, 20);
  pointer('up', 7, 210, 70);
  pointer('move', 7, 0, 0);
  pointer('cancel', 8, 0, 0);
  assert.deepEqual(told(), [
    { touch: 7, state: 0, at: [200, 200] },
    { touch: 7, state: 1, at: [400, 100] },
    { touch: 8, state: 0, at: [0, 0] },
    { touch: 7, state: 2, at: [400, 100] },
    { touch: 8, state: 3, at: [0, 0] },
  ]);
  pointer('down', 9, 10, 20);
  window.onblur();
  assert.deepEqual(told().at(-1), { touch: 9, state: 3, at: [0, 0] });
});

test('a pad is sent when it changes, and the one that takes its place is another pad', async (t) => {
  const pad = (id, a) => ({
    index: 1,
    id,
    connected: true,
    mapping: 'standard',
    axes: [0, -0.5, 0, 0],
    buttons: Array.from({ length: 17 }, (_, i) => ({
      pressed: a && i === 0,
      value: 0,
    })),
  });
  let listed = [null, pad('Pad (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)', true)];
  navigator.getGamepads = () => listed;
  t.after(() => delete navigator.getGamepads);
  const game = await open('play');
  await game.run(300);
  listed = [null, pad('45e-2ea-Pad', false)];
  await game.run(100);
  listed = [null, { ...pad('no standard buttons', true), mapping: '' }];
  await game.run(100);
  assert.deepEqual(
    game
      .of('input')
      .map(({ message }) => message)
      .filter((message) => Object.keys(message).some((key) => key.startsWith('pad'))),
    [
      { pad: 1, usb: [0x054c, 0x0ce6] },
      { padState: 1, state: [1, 1, 0, -0.5, 0, 0, 0, 0] },
      { padLeft: 1 },
      { pad: 1, usb: [0x045e, 0x02ea] },
      { padState: 1, state: [1, 0, 0, -0.5, 0, 0, 0, 0] },
      { padLeft: 1 },
    ],
  );
});

test('an interrupted or chorded mouse button is released, and only a lift can click', async () => {
  const game = await open('play');
  await game.run(300);
  const canvas = document.querySelector('canvas');
  canvas.setPointerCapture = () => {};
  canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width: 960, height: 540 });
  const pointer = (type, button, buttons = 0, pointerType = 'mouse') =>
    canvas['onpointer' + type]({
      pointerId: 1,
      pointerType,
      button,
      buttons,
      clientX: 10,
      clientY: 10,
      movementX: 0,
      movementY: 0,
    });
  let seen = 0;
  const told = () => {
    const all = game
      .of('input')
      .map(({ message }) => message)
      .filter((message) => 'button' in message || 'cancel' in message)
      .map((message) =>
        'cancel' in message ? `cancel ${message.cancel}` : `${message.button} ${message.down}`,
      );
    const fresh = all.slice(seen);
    seen = all.length;
    return fresh;
  };
  pointer('down', 2, 2);
  window.onblur();
  assert.deepEqual(told(), ['2 true', 'cancel 2']);
  pointer('up', 2);
  assert.deepEqual(told(), []);
  pointer('down', 0, 1, 'pen');
  pointer('cancel', -1, 0, 'pen');
  assert.deepEqual(told(), ['1 true', 'cancel 1']);
  pointer('down', 0, 1);
  document.hidden = true;
  document.onvisibilitychange();
  assert.deepEqual(told(), ['1 true', 'cancel 1']);
  document.hidden = false;
  document.onvisibilitychange();
  pointer('down', 2, 2);
  pointer('move', 0, 3);
  pointer('move', -1, 3);
  pointer('move', 2, 1);
  pointer('up', 0);
  assert.deepEqual(told(), ['2 true', '1 true', '2 false', '1 false']);
});

test('a pad that goes while the page is hidden or unplugged is said to have left', async (t) => {
  const pad = (index) => ({
    index,
    id: '45e-2ea-Pad',
    connected: true,
    mapping: 'standard',
    axes: [0, 0, 0, 0],
    buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })),
  });
  let listed = [pad(0), pad(1)];
  navigator.getGamepads = () => listed;
  t.after(() => delete navigator.getGamepads);
  const game = await open('play');
  await game.run(300);
  const left = () =>
    game
      .of('input')
      .map(({ message }) => message)
      .filter((message) => 'padLeft' in message)
      .map(({ padLeft }) => padLeft);
  document.hidden = true;
  document.onvisibilitychange();
  listed = [null, pad(1)];
  await game.run(100);
  assert.deepEqual(left(), []);
  document.hidden = false;
  document.onvisibilitychange();
  await game.run(100);
  assert.deepEqual(left(), [0]);
  listed = [null, { ...pad(1), connected: false }];
  await game.run(100);
  assert.deepEqual(left(), [0, 1]);
});
