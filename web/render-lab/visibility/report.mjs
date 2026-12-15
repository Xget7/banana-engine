import { readFileSync } from 'node:fs';
import { median } from '../gate.mjs';

function summarize(run, reference) {
  const points = run.checkpoints;
  const mean = (name) =>
    Math.round(points.reduce((sum, p) => sum + Number(p[name]), 0) / points.length);
  const stats = run.counters.at(-1)?.stats ?? '';
  const count = (name) => stats.match(new RegExp('\\b' + name + ' (\\d+)'))?.[1];
  return {
    build: run.build,
    competing: run.competing,
    views: points.length,
    changed: points.filter((p, i) => p.rgba !== reference.checkpoints[i]?.rgba).length,
    main: mean('mainTriangles'),
    peakMain: Math.max(...points.map((p) => Number(p.mainTriangles))),
    shadow: mean('shadowTriangles'),
    lastProxies: count('proxyInstances'),
    lastMainCalls: count('mainCalls'),
    lastOccluded: count('occludedInstances'),
  };
}

for (const file of process.argv.slice(2)) {
  const data = JSON.parse(readFileSync(file, 'utf8'));
  if (data.steady && data.renderStats) {
    const fields = new Map(
      Array.from(data.renderStats.matchAll(/(\w+) ([0-9.x]+)/g), (m) => [m[1], m[2]]),
    );
    console.table([
      {
        scene: data.walk ? 'walk' : 'spawn',
        focus: data.focus,
        missing: data.end.failed,
        fps: data.steady.fps.toFixed(2),
        sim: data.steady.simulationHz.toFixed(2),
        p95: data.steady.p95.toFixed(2),
        ...Object.fromEntries(
          [
            'sceneSize',
            'mainTriangles',
            'shadowTriangles',
            'proxyInstances',
            'drawPrepP50Ms',
            'drawPrepP95Ms',
            'recordP50Ms',
            'gpuFrameMs',
          ].map((key) => [key, fields.get(key)]),
        ),
      },
    ]);
    continue;
  }
  const { runs, result } = data;
  if (result.profile === 'intact') {
    console.table(
      runs.map((run) => {
        const gpu = (pass) => {
          const ms = run.rows.map((row) => row.passes[pass]).filter((t) => t > 0);
          return ms.length ? median(ms).toFixed(2) : undefined;
        };
        return {
          build: run.build,
          competing: run.competing,
          frames: run.rows.length,
          mainMedianMs: gpu('main'),
          shadowMedianMs: gpu('shadow'),
        };
      }),
    );
    continue;
  }
  console.log(file, result.decision, result.reason ?? '');
  if (runs[0].mode === 'images') {
    console.table(runs.map((run) => summarize(run, runs[0])));
  } else if (runs[0].mode === 'full') {
    console.table(
      runs.map((r) => ({
        ...summarize(r, runs[0]),
        pixelsChanged: r.differences.map((d) => d.changed).join(', '),
        changedPercent: r.differences
          .map((d) => d.pixels && ((100 * d.changed) / d.pixels).toFixed(2))
          .join(', '),
        meanRgbError: r.differences.map((d) => d.meanRgbError?.toFixed(3)).join(', '),
        maxChannelDelta: Math.max(...r.differences.map((d) => d.max)),
        submitMedianMs: r.submit.p50,
        wallMedianMs: r.wall.p50,
      })),
    );
  } else {
    console.table(
      runs.map((r) => ({
        build: r.build,
        competing: r.competing,
        replayFPS: r.pipeline.framesPerSecond.toFixed(2),
        submitMedianMs: r.submit.p50.toFixed(2),
        lastGpuMs: r.gpuMs,
        latencyP95Ms: r.pipeline.latency.p95.toFixed(2),
      })),
    );
  }
}
