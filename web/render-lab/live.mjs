// Inject only into the disposable loading benchmark. Keep the game's natural queue depth.
export function liveProbe() {
  const rows = [];
  let frame = null,
    last,
    queue,
    outstanding = 0;
  window.renderRows = rows;
  for (const [type, method, key] of [
    [GPUQueue, 'submit', 'submit'],
    [GPUCanvasContext, 'getCurrentTexture', 'acquire'],
    [GPUQueue, 'writeBuffer', 'buffer'],
    [GPUQueue, 'writeTexture', 'texture'],
  ]) {
    const original = type.prototype[method];
    type.prototype[method] = function (...args) {
      if (!frame) return original.apply(this, args);
      if (key === 'submit') {
        queue = this;
        frame.submissions++;
      }
      if (key === 'buffer') {
        const [target, , data, offset = 0, size] = args;
        const unit = data.BYTES_PER_ELEMENT || 1;
        const bytes = size === undefined ? data.byteLength - offset * unit : size * unit;
        frame.bufferBytes += bytes;
        if (target.label === 'rook transparent instances') frame.transparentBytes += bytes;
        frame.writes++;
      }
      const t = performance.now();
      try {
        return original.apply(this, args);
      } finally {
        frame[key] += performance.now() - t;
      }
    };
  }
  import(new URL('/draw.js', location.href).href).then(({ View }) => {
    const draw = View.prototype.frame;
    View.prototype.frame = function (...args) {
      if (!window.rookLoad?.readyMs) return draw.apply(this, args);
      window.finalRenderStats ??= () => this.stats();
      const start = performance.now();
      queue = null;
      frame = {
        ahead: outstanding,
        submissions: 0,
        writes: 0,
        bufferBytes: 0,
        transparentBytes: 0,
        submit: 0,
        acquire: 0,
        buffer: 0,
        texture: 0,
        bytes: args[0].length,
      };
      try {
        return draw.apply(this, args);
      } finally {
        const at = performance.now();
        const row = { ...frame, at, draw: at - start, gap: at - last };
        row.otherDraw = Math.max(0, row.draw - row.submit - row.acquire - row.buffer - row.texture);
        // Position is cheap. The full stats string walks the scene, so only
        // sample the two adaptive scales once per GPU governor window.
        row.camera = Array.from(this.camera());
        if (rows.length % 30 === 0) {
          const stats = this.stats();
          row.renderScale = Number(stats.match(/renderScale ([0-9.]+)/)?.[1]);
          row.lodScale = Number(stats.match(/lodScale ([0-9.]+)/)?.[1]);
        }
        if (last) rows.push(row);
        // Count pending frame callbacks, not submissions or hardware queue slots.
        if (queue) {
          outstanding++;
          queue.onSubmittedWorkDone().then(
            () => {
              row.callbackMs = performance.now() - at;
              outstanding--;
            },
            () => {
              row.lost = true;
              outstanding--;
            },
          );
        }
        last = at;
        frame = null;
      }
    };
  });
}
export function summarizeLive(rows, fence, describe, warmupMs = 2000) {
  const steady = rows.filter((r) => r.at - r.gap > fence + warmupMs);
  if (steady.length < 30) throw Error('insufficient live frames');
  if (steady.some((r) => r.lost)) throw Error('queue completion failed');
  const slow = steady.filter((r) => r.gap >= 100);
  const summarize = (xs) =>
    Object.fromEntries(
      [
        'gap',
        'draw',
        'submit',
        'acquire',
        'buffer',
        'texture',
        'bytes',
        'bufferBytes',
        'transparentBytes',
        'writes',
        'submissions',
        'ahead',
        'callbackMs',
        'otherDraw',
      ].map((k) => [k, describe(xs.map((r) => r[k]).filter(Number.isFinite))]),
    );
  return {
    frames: steady.length,
    within60FpsBudget: steady.filter((r) => r.gap <= 1000 / 60).length,
    steady: summarize(steady),
    callbacks: steady.filter((r) => Number.isFinite(r.callbackMs)).length,
    stallsWithOutstanding: slow.filter((r) => r.ahead > 0).length,
    bufferDominated: slow.filter((r) => r.buffer > r.gap / 2).length,
    stalls: slow.length,
    drawDominated: slow.filter((r) => r.draw > r.gap / 2).length,
    slow: summarize(slow),
    rows: steady,
  };
}
