// Uses the lab's disposable Chrome profile and the same server as manual.mjs.
// SIM selects a private build. QUERY selects runtime options. Keys stay on the server.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe } from '../../perf.js';
import { monitor, quiet } from '../../render-lab/host.mjs';
import { liveProbe, summarizeLive } from '../../render-lab/live.mjs';
import { openTab } from '../../tab.mjs';

import { observeContent } from './steady.mjs';
import { checkRest, verifyWalk, walk } from './walk.mjs';

const warmAssets = process.env.WARM_ASSETS === '1';
if (warmAssets) assert(process.env.RELAY_REPLAY !== '1', 'offline replay cannot warm assets');
const nativeWalk = process.env.WALK === 'native';
const adaptiveWalk = nativeWalk || process.env.WALK === 'adaptive';
const walking = adaptiveWalk || process.env.WALK === '1';
const waitForContent = walking || process.env.STABLE_CONTENT === '1';
const warmupMs = waitForContent ? 10000 : 2000;
const profileRender = walking || process.env.RENDER_PROBE === '1';
const [world = 'small', label = 'control', count = '1'] = process.argv.slice(2);
assert(['small', 'clearview'].includes(world) && /^[a-zA-Z0-9_-]+$/.test(label));
assert(Number.isInteger(+count) && +count > 0 && +count <= 10);
const folder = resolve('../out/load-lab'),
  route = nativeWalk ? 'play&nativeResolution' : walking && !adaptiveWalk ? 'play&sharp' : 'play',
  query = process.env.QUERY || route;
if (walking) assert(world === 'clearview' && query === route, 'unexpected walking configuration');
const file = resolve('../fixtures', world === 'small' ? 'xget.rbxl' : 'clearview.rbxl');
const sha = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');
const build = sha(resolve(process.env.SIM || '.', 'browser.wasm'));
const worldId = sha(file);
mkdirSync(folder, { recursive: true });
mkdirSync('../out/tab', { recursive: true });

// Observe submissions, never block the rendering loop. The fence is evidence of completed
// work on the queue, not a GPU timestamp or proof of display scan-out.
function observe(track) {
  const b = { frames: [], submits: 0, early: 0 };
  window.bench = b;
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    b.submits++;
    return submit.apply(this, args);
  };
  const p = Worker.prototype;
  const message = Object.getOwnPropertyDescriptor(p, 'onmessage');
  Object.defineProperty(p, 'onmessage', {
    ...message,
    set(handler) {
      message.set.call(
        this,
        typeof handler !== 'function'
          ? handler
          : function (event) {
              const result = handler.call(this, event);
              if (event.data?.buffer && window.rookLoad) {
                const t = performance.now(),
                  load = window.rookLoad;
                if (track) track(b, load, t);
                if (load.frames === b.frames.length) return result;
                b.frames.push({ at: t, step: load.step });
                b.maxPending = Math.max(b.maxPending || 0, load.pending);
                if (!load.readyMs && document.getElementById('joining').hidden) {
                  if (
                    load.state === 'partial' &&
                    document.querySelector('#world-progress progress')?.offsetWidth
                  )
                    b.streamingFrames = (b.streamingFrames || 0) + 1;
                  else b.early++;
                }
                if (load.readyMs && !b.atReady) {
                  b.atReady = structuredClone(load.atReady || load);
                  b.submitsAtReady = b.submits;
                  queue?.onSubmittedWorkDone().then(() => (b.fence = performance.now()));
                }
              }
              return result;
            },
      );
    },
  });
}
for (let run = 1; run <= +count; run++) {
  const id = [world, label, run].join('-'),
    path = folder + '/' + id;
  const env = {
    RELAY_REPLAY: warmAssets ? '0' : '1',
    RELAY_WARM_ASSETS: warmAssets ? '1' : '0',
    WORLD: file,
    ADDON: world === 'clearview' ? '../player' : '',
    PERF: path + '.perf',
    RELAY_CACHE: resolve(process.env.RELAY_CACHE || '../out/relay-cache'),
  };
  if (walking) await quiet();
  writeFileSync(env.PERF, '');
  const tab = await openTab({
    env,
    focused: true,
    node: ['--env-file-if-exists=../.env'],
    query,
    early: [
      `(${observe})(${waitForContent ? observeContent : ''})`,
      ...(profileRender ? [`(${liveProbe})()`] : []),
    ],
  });
  let competing = false;
  const watch = walking
    ? setInterval(() => {
        competing ||= monitor(tab.chromePid).competing;
      }, 1000)
    : undefined;
  const stop = () => tab.close().finally(() => process.exit(130));
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  try {
    const error = 'document.getElementById("out")?.textContent.includes("failure")';
    // Preparation can wait on the network. Offline trials keep their original deadline.
    await tab.until(
      'window.bench?.atReady || ' + error,
      'full load of ' + id,
      warmAssets ? 1200000 : 360000,
    );
    assert.equal(
      await tab.read(error),
      false,
      await tab.read('document.getElementById("out")?.textContent.slice(0,600)'),
    );
    const walkStart = walking ? await walk(tab, warmupMs) : undefined;
    await tab.until(
      waitForContent
        ? `bench.fence && bench.idleSince != null && bench.frames.at(-1).at - Math.max(bench.fence, bench.idleSince) >= ${warmupMs + 14000}`
        : 'window.bench.fence && performance.now()-window.bench.fence>16000',
      'steady-state samples',
      waitForContent ? 240000 : 45000,
    );
    const b = await tab.read(
      '({...bench,renderRows:window.renderRows,end:rookLoad,hidden:document.getElementById("joining").hidden,cores:navigator.hardwareConcurrency,focus:document.hasFocus(),agent:navigator.userAgent})',
    );
    const { frames, renderRows, ...metrics } = b;
    const origin = waitForContent ? Math.max(b.fence, b.idleSince) : b.fence;
    if (waitForContent) {
      assert(b.idleSince != null && b.end.pending === 0 && b.lastRequested === b.end.requested);
      assert(frames.at(-1).at - origin >= warmupMs + 14000, 'content changed during measurement');
    }
    const steady = frames.filter(({ at }) => at > origin + warmupMs);
    assert(steady.length >= 31, 'insufficient steady gameplay frames');
    const gaps = steady.slice(1).map(({ at }, i) => at - steady[i].at);
    const elapsed = steady.at(-1).at - steady[0].at;
    const simulationHz = (1000 * (steady.at(-1).step - steady[0].step)) / elapsed;
    const perf = readFileSync(env.PERF, 'utf8')
      .trim()
      .split('\n')
      .filter(Boolean)
      .map(JSON.parse)
      .at(-1);
    const relay = await (await fetch(tab.origin + '/relay-stats')).json();
    const picture = await tab.picture();
    await tab.keep(id);
    const record = {
      id,
      query,
      worldId,
      build,
      replay: !warmAssets,
      draw: sha(resolve(process.env.DRAW || '.', 'draw_bg.wasm')),
      ...metrics,
      ...(waitForContent && { sampleStartMs: origin + warmupMs, warmupMs }),
      renderStats: profileRender ? await tab.read('window.finalRenderStats?.()') : undefined,
      render: profileRender ? summarizeLive(renderRows, origin, describe, warmupMs) : undefined,
      relay,
      picture,
      scene: perf?.scene,
      gpuFrameMs: perf?.gpuFrameMs,
      renderScale: perf?.renderScale,
      canvas: perf?.canvas,
      steady: {
        n: gaps.length,
        fps: (1000 * gaps.length) / elapsed,
        simulationHz,
        ...describe(gaps),
      },
      complaints: tab.complaints.slice(0, 5),
    };
    if (walking) {
      assert(!competing, 'competing browser during walk');
      record.walk = verifyWalk(record, walkStart, adaptiveWalk);
      if (nativeWalk)
        assert.deepEqual(record.walk.renderScale, [1, 1], 'resolution dropped during walk');
      if (['1', 'rest', 'detail'].includes(process.env.REST_CHECK)) {
        record.rest = await checkRest(tab, process.env.REST_CHECK === 'detail');
        assert(!competing, 'competing browser during camera transitions');
      }
    }
    writeFileSync(path + '.json', JSON.stringify(record, null, 2) + '\n');
    console.log(
      id,
      JSON.stringify({
        ready: b.atReady,
        relay,
        scene: record.scene,
        p95: record.steady.p95,
        ...(walking && {
          ...record.walk,
          fps: record.steady.fps,
          simulationHz,
          frames: record.render.frames,
          within60FpsBudget: record.render.within60FpsBudget,
        }),
      }),
    );
    assert(b.hidden && b.focus && b.early === 0 && b.atReady.pending === 0);
    assert.equal(b.atReady.completed + b.atReady.cancelled, b.atReady.requested);
    assert(b.submitsAtReady > 0 && picture[0] > 1000 && simulationHz > 0 && record.scene);
    assert.deepEqual(tab.complaints, []);
  } finally {
    clearInterval(watch);
    process.off('SIGINT', stop);
    process.off('SIGTERM', stop);
    await tab.close();
  }
}
