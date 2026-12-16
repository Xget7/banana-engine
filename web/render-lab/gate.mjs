// The experiment unit is a fresh tab. Consecutive frames share GPU and cache state.
import { isDeepStrictEqual as same } from 'node:util';
import { describe } from '../perf.js';

export const median = (values) => {
  const xs = values.toSorted((a, b) => a - b);
  return (xs[Math.floor((xs.length - 1) / 2)] + xs[Math.floor(xs.length / 2)]) / 2;
};
const signature = (r) => [
  r.machine,
  r.browser,
  r.adapter,
  r.threads,
  r.width ?? 1,
  r.tape,
  r.inputBytes,
  r.tapeBytes,
  r.content,
  r.atStart,
];
const digest = (s) => typeof s === 'string' && /^[0-9a-f]{64}$/.test(s);
function valid(r, profile = undefined) {
  const images = r.mode === 'images';
  return (
    r.profile === profile &&
    !r.competing &&
    digest(r.tape) &&
    digest(r.binary) &&
    r.browser &&
    r.adapter?.length &&
    r.machine?.length &&
    r.threads > 0 &&
    r.inputBytes > 0 &&
    r.tapeBytes > 0 &&
    r.reads === 0 &&
    Number.isFinite(r.peakKiB) &&
    r.peakKiB > 0 &&
    r.frames?.length === (images ? 0 : 69) &&
    r.frames.every((v) => Number.isFinite(v) && v >= 0) &&
    same(describe(r.frames), r.wall) &&
    r.checkpoints?.length === (images ? 72 : 3) &&
    r.checkpoints.every(
      (c, i) =>
        c.index === (images ? i : [0, 35, 71][i]) &&
        c.scene?.match(/parts [1-9]\d* meshes \d+ lights \d+/) &&
        c.camera?.length === 3 &&
        c.camera.every(Number.isFinite) &&
        +c.samples === 4 &&
        +c.mainTriangles > 0 &&
        +c.shadowTriangles >= 0 &&
        +c.particles >= 0 &&
        +c.lodScale === 1 &&
        +c.renderScale === 1 &&
        c.sceneSize === (r.mode === 'half' ? '640x406' : '1280x812') &&
        ((!images && r.mode !== 'full') || digest(c.rgba)),
    )
  );
}
export function matchingPassProbe(reference, run) {
  return run.mode === 'full' && valid(run, 'intact') && same(signature(reference), signature(run));
}

const full = (r) => r.mode === 'full' && valid(r) && r.wall.p50 > 0;
const clean = (r) =>
  [r.content, r.atStart].every((c) => c?.failed === 0 && c.pending === 0 && c.cancelled === 0);
const stable = (xs) => Math.max(...xs) / Math.min(...xs) <= 1.15;
// Diagnostic only. The promotion gate below still requires all counters
// to match. A visibility experiment must explain every removed primitive
// while preserving camera, scene, quality settings and exact output pixels.
export function visibilityEvidence(control, candidate) {
  if (!full(control) || !full(candidate) || !same(signature(control), signature(candidate)))
    return { error: 'Visibility comparison requires matching full-resolution runs' };
  const frames = candidate.checkpoints.map((point, i) => {
    const { mainTriangles, shadowTriangles, ...image } = point;
    const { mainTriangles: main, shadowTriangles: shadow, ...before } = control.checkpoints[i];
    const removed = [+main - +mainTriangles, +shadow - +shadowTriangles];
    return {
      index: point.index,
      identical: same(before, image),
      nonIncreasing: removed.every((n) => Number.isSafeInteger(n) && n >= 0),
      mainRemoved: removed[0],
      shadowRemoved: removed[1],
    };
  });
  return { completeWorld: clean(control) && clean(candidate), frames };
}

// An identical recording may be stable even when the source place lacks assets.
// Report that limitation separately and never promote a build on repeatability alone.
export function stabilityEvidence(runs) {
  const [first, repeat] = runs;
  if (
    runs.length !== 2 ||
    !runs.every((r) => r.mode === 'images' && valid(r)) ||
    first.binary !== repeat.binary ||
    !same(signature(first), signature(repeat))
  )
    return { decision: 'invalid', reason: 'need the same recording and renderer twice' };
  if (
    first.atStart?.pending !== 0 ||
    first.content?.pending !== 0 ||
    first.content.requested !== first.atStart.requested
  )
    return {
      decision: 'invalid',
      reason: 'assets changed during capture, record with STABLE_CONTENT=1',
    };
  if (runs.some((r) => r.checkpoints.every((c) => c.rgba === r.checkpoints[0].rgba)))
    return { decision: 'invalid', reason: 'the camera turn produced a frozen image' };
  const changedFrames = first.checkpoints.flatMap((frame, i) =>
    same(frame, repeat.checkpoints[i]) ? [] : [i],
  );
  return {
    decision: changedFrames.length ? 'hold' : 'stable',
    completeWorld: runs.every(clean),
    frames: first.checkpoints.length,
    changedFrames,
  };
}

// Untimed. Never turn an unstable reference into a relaxed pixel tolerance.
export function imageEvidence(runs) {
  const first = runs[0],
    last = runs.at(-1);
  if (
    runs.length < 3 ||
    first.binary !== last.binary ||
    !runs.every((r) => r.mode === 'images' && valid(r) && same(signature(first), signature(r))) ||
    runs.slice(1, -1).some((r) => r.binary === first.binary)
  )
    return {
      decision: 'invalid',
      reason: 'need matching image series with two identical control builds',
    };
  const differences = (run) => {
    const pixels = [],
      settings = [],
      geometry = [];
    run.checkpoints.forEach(({ rgba, mainTriangles, shadowTriangles, ...rest }, i) => {
      const {
        rgba: ref,
        mainTriangles: main,
        shadowTriangles: shadow,
        ...before
      } = first.checkpoints[i];
      if (rgba !== ref) pixels.push(i);
      if (!same(rest, before)) settings.push(i);
      if (mainTriangles !== main || shadowTriangles !== shadow) geometry.push(i);
    });
    return { pixels, settings, geometry };
  };
  const control = differences(last);
  const unstable = new Set([...control.pixels, ...control.settings, ...control.geometry]);
  const candidates = runs.slice(1, -1).map((r) => {
    const changes = differences(r);
    return {
      build: r.build,
      ...changes,
      changedOnStableFrames: changes.pixels.filter((i) => !unstable.has(i)),
      exactImages: !unstable.size && !changes.pixels.length && !changes.settings.length,
    };
  });
  return { decision: 'diagnostic', completeWorld: runs.every(clean), control, candidates };
}

export function compare(pairs) {
  if (pairs.length !== 6 || !pairs.every((p) => p.length === 2 && p.every(full)))
    return { decision: 'invalid', reason: 'need six complete full-resolution pairs' };
  const runs = pairs.flat(),
    [a, b] = pairs[0];
  const gains = pairs.map(([x, y]) => 1 - y.wall.p50 / x.wall.p50);
  const ratio = (field) => median(pairs.map(([x, y]) => field(y) / field(x)));
  const checks = {
    sameConditions: runs.every((r) => same(signature(r), signature(a))),
    fixedBuilds: pairs.every(([x, y]) => x.binary === a.binary && y.binary === b.binary),
    distinctBuilds: a.binary !== b.binary,
    completeWorld: runs.every(clean),
    identicalQuality: runs.every((r) => same(r.checkpoints, a.checkpoints)),
    stableMedians: [0, 1].every((i) => stable(pairs.map((p) => p[i].wall.p50))),
    faster: median(gains) >= 0.1 && gains.every((g) => g > 0),
    tail:
      ratio((r) => r.wall.p95) <= 1.05 && pairs.every(([x, y]) => y.wall.p95 <= 1.15 * x.wall.p95),
    memory:
      Math.max(...pairs.map((p) => p[1].peakKiB)) <=
      1.1 * Math.max(...pairs.map((p) => p[0].peakKiB)),
  };
  return {
    decision: Object.values(checks).every(Boolean) ? 'verify-live' : 'hold',
    checks,
    gains,
    medianGain: median(gains),
  };
}

export function diagnose(groups) {
  const a = groups[0]?.[0];
  if (
    !a ||
    !groups.every(
      (group) =>
        group.length === 3 &&
        group.every(
          (r, i) =>
            r.mode === ['full', 'apply', 'half'][i] &&
            valid(r) &&
            r.binary === a.binary &&
            same(signature(r), signature(a)) &&
            r.checkpoints.every(
              (c, j) =>
                same(c.camera, a.checkpoints[j].camera) && c.scene === a.checkpoints[j].scene,
            ),
        ),
    )
  )
    return { decision: 'invalid' };
  const summary = groups[0].map(({ mode }, i) => {
    const rs = groups.map((g) => g[i]);
    const mid = (f) => median(rs.map(f));
    return {
      mode,
      p50: mid((r) => r.wall.p50),
      p95: mid((r) => r.wall.p95),
      submit: mid((r) => r.submit.p50),
      gpu: rs.every((r) => r.gpuMs > 0) ? mid((r) => r.gpuMs) : null,
    };
  });
  const repeatable =
    groups.length >= 3 &&
    groups.every((g) => same(g[0].checkpoints, a.checkpoints)) &&
    [0, 2].every((i) => stable(groups.map((g) => g[i].wall.p50)));
  const render = groups.every(([f, s]) => f.wall.p50 > 2 * s.wall.p50 && f.wall.p95 > 1000 / 60);
  const pixels = groups.every(
    ([f, , h]) => h.wall.p50 < 0.8 * f.wall.p50 && h.gpuMs > 0 && h.gpuMs < 0.8 * f.gpuMs,
  );
  return {
    decision: !repeatable
      ? 'repeat'
      : !render
        ? 'budget-pressure-unproven'
        : pixels
          ? 'probe-pixel-cost'
          : 'probe-draw-and-queue',
    completeWorld: clean(a),
    drawOverBudget: render,
    pixelSensitive: pixels,
    exactCheckpoints: groups.every((g) => same(g[0].checkpoints, a.checkpoints)),
    repeatable,
    summary,
  };
}

export function pixelDiff(a, b) {
  if (a.length !== b.length || a.length % 4) throw Error('invalid RGBA dimensions');
  let changed = 0,
    rgbError = 0,
    max = 0;
  for (let i = 0; i < a.length; i += 4) {
    let delta = 0;
    for (let j = i; j < i + 4; j++) {
      const difference = Math.abs(a[j] - b[j]);
      if (j < i + 3) rgbError += difference;
      delta = Math.max(delta, difference);
    }
    if (delta) changed++;
    max = Math.max(max, delta);
  }
  // Include alpha in exact comparisons. Report mean color error separately.
  const pixels = a.length / 4;
  return { changed, max, pixels, meanRgbError: pixels ? rgbError / (3 * pixels) : 0 };
}

export function calibrate(runs) {
  const a = runs[0];
  if (
    runs.length !== 3 ||
    !runs.every((r) => full(r) && same(signature(r), signature(a)) && r.binary === a.binary)
  )
    return { decision: 'invalid' };
  const checks = {
    identicalQuality: runs.every((r) => same(r.checkpoints, a.checkpoints)),
    stableMedians: stable(runs.map((r) => r.wall.p50)),
    completeWorld: runs.every(clean),
  };
  return { decision: Object.values(checks).every(Boolean) ? 'calibrated' : 'hold', checks };
}
