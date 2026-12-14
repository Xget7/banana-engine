// Where a played frame's time goes, measured in the page that plays it.
//
// A frame includes one or more trips: the page asks the worker to advance the game, the worker steps it and builds a packet,
// the page draws the packet. Each trip is one sample of these phases, in milliseconds:
//   frame   from one drawn frame to the next: what the player sees (1000 / frame = frames a second)
//   trip    from the page's ask to the worker's answer arriving
//   step    the game's steps in the worker (scripts, physics, and any file a step waited for)
//   packet  building what changed, in the worker
//   draw    applying the packet and drawing it, on the page
//   wait    trip minus step and packet: the message's way there and back, and the page being busy
//   tick    from one animation frame of the browser to the next: long when the page or the GPU is the slow one
// and these counts:
//   steps   game steps the trip advanced (the game runs 60 a second; more than 1 means frames were skipped)
//   bytes   the packet's size
//   files   web requests the game made during the trip (each one blocks the step it is made in)
//
// The slowest phase names the cause: `step` high is the game, `draw` or `tick` high is drawing,
// `files` above zero is content still arriving.

const PHASES = ['frame', 'trip', 'step', 'packet', 'draw', 'wait', 'tick'];
const COUNTS = ['steps', 'bytes', 'files'];

/** The value a share `q` (0 to 1) of the sorted `values` are at or below. */
export const quantile = (values, q) =>
  values.length ? values[Math.min(values.length - 1, Math.floor(q * values.length))] : 0;

/** What a list of numbers was like: middle, the worst twentieth, worst, mean. */
export function describe(values) {
  const sorted = [...values].sort((a, b) => a - b),
    sum = sorted.reduce((a, b) => a + b, 0);
  return {
    p50: quantile(sorted, 0.5),
    p95: quantile(sorted, 0.95),
    max: sorted.at(-1) || 0,
    mean: sorted.length ? sum / sorted.length : 0,
  };
}

/**
 * A meter that keeps the last `size` frames.
 * `sample(parts)` adds a frame, `tick(t)` an animation frame, `summary()` says what they were like.
 */
export function meter(size = 240) {
  const frames = [],
    ticks = [];
  let lastFrame = null,
    lastTick = null,
    total = 0,
    pending;
  return {
    /** One animation frame of the browser, at `t` milliseconds. */
    tick(t) {
      if (lastTick !== null) {
        ticks.push(t - lastTick);
        if (ticks.length > size) ticks.shift();
      }
      lastTick = t;
    },
    /** One drawn frame: `at` when it was drawn, and what its trip cost. */
    sample({
      at,
      staged = false,
      trip = 0,
      step = 0,
      packet = 0,
      draw = 0,
      steps = 0,
      bytes = 0,
      files = 0,
    }) {
      if (pending) {
        trip += pending.trip;
        step += pending.step;
        packet += pending.packet;
        draw += pending.draw;
        steps += pending.steps;
        bytes += pending.bytes;
        files += pending.files;
      }
      if (staged) {
        pending = { trip, step, packet, draw, steps, bytes, files };
        return;
      }
      pending = undefined;
      const first = lastFrame === null,
        frame = first ? 0 : at - lastFrame;
      lastFrame = at;
      total++;
      // The first frame has no frame before it to be timed from.
      if (first) return;
      frames.push({
        frame,
        trip,
        step,
        packet,
        draw,
        wait: Math.max(0, trip - step - packet),
        steps,
        bytes,
        files,
      });
      if (frames.length > size) frames.shift();
    },
    /** After a pause (a hidden tab), the next frame is not timed from the one before it. */
    pause() {
      pending = undefined;
      lastFrame = null;
      lastTick = null;
    },
    /** Every phase and count over the frames kept, the frames a second they make, and the slowest phase. */
    summary() {
      const out = { frames: frames.length, total };
      for (const name of PHASES)
        out[name] = describe(name === 'tick' ? ticks : frames.map((f) => f[name]));
      for (const name of COUNTS) out[name] = describe(frames.map((f) => f[name]));
      out.fps = out.frame.mean ? 1000 / out.frame.mean : 0;
      // A second of the game takes this many seconds: 1 is on time, 2 is half speed.
      const stepped = frames.reduce((a, f) => a + f.steps, 0),
        elapsed = frames.reduce((a, f) => a + f.frame, 0);
      out.slowdown = stepped ? elapsed / ((stepped * 1000) / 60) : 0;
      out.worst = ['step', 'packet', 'draw', 'wait'].reduce((a, b) =>
        out[a].mean >= out[b].mean ? a : b,
      );
      return out;
    },
  };
}

const ms = (v) => (v < 10 ? v.toFixed(1) : v.toFixed(0));
const size = (v) =>
  v < 1024
    ? v.toFixed(0) + ' B'
    : v < 1048576
      ? (v / 1024).toFixed(0) + ' KB'
      : (v / 1048576).toFixed(1) + ' MB';

/** The summary as the lines the page shows. */
export function lines(s, context = {}) {
  const row = (name) =>
    `${name.padEnd(7)}${ms(s[name].p50).padStart(6)}${ms(s[name].p95).padStart(7)}${ms(s[name].max).padStart(7)}`;
  return [
    `${s.fps.toFixed(0)} fps   game at ${s.slowdown ? (100 / s.slowdown).toFixed(0) : '-'}% speed   slowest: ${s.worst}`,
    `ms        p50    p95    max`,
    ...PHASES.map(row),
    `steps/frame ${s.steps.mean.toFixed(1)}   packet ${size(s.bytes.mean)}   files/frame ${s.files.mean.toFixed(2)}`,
    ...(context.canvas ? [`canvas ${context.canvas.join(' x ')}   ${context.scene || ''}`] : []),
  ];
}

/**
 * The page's meter: it shows itself when the query says `perf` or the player presses F2, and tells the server
 * what it measured every two seconds (run.mjs keeps it), so a slow session can be read afterwards.
 * `context()` gives what else to show and send: the canvas's size and the scene's counts.
 */
export function watch(query, context = () => ({})) {
  const m = meter(),
    panel = document.createElement('pre');
  panel.id = 'perf';
  panel.hidden = !query.includes('perf');
  document.body.append(panel);
  addEventListener('keydown', (e) => {
    if (e.code === 'F2') {
      e.preventDefault();
      panel.hidden = !panel.hidden;
    }
  });
  let told = 0;
  const show = () => {
    const s = m.summary();
    if (!s.frames) return;
    const c = context();
    if (!panel.hidden) panel.textContent = lines(s, c).join('\n');
    // Not while a test's page reports its own result: a test asks the meter itself.
    if (!query.includes('paced') && performance.now() - told >= 2000) {
      told = performance.now();
      fetch('/perf', {
        method: 'POST',
        body: JSON.stringify({ at: new Date().toISOString(), ...c, ...s }),
      }).catch(() => {});
    }
  };
  setInterval(show, 500);
  return m;
}
