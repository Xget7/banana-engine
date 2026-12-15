import { readFileSync } from 'node:fs';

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
    shadow: mean('shadowTriangles'),
    lastMainCalls: count('mainCalls'),
    lastOccluded: count('occludedInstances'),
  };
}

for (const file of process.argv.slice(2)) {
  const { runs, result } = JSON.parse(readFileSync(file, 'utf8'));
  console.log(file, result.decision, result.reason ?? '');
  if (runs[0].mode === 'images') {
    console.table(runs.map((run) => summarize(run, runs[0])));
  } else if (runs[0].mode === 'full') {
    console.table(
      runs.map((r) => ({
        ...summarize(r, runs[0]),
        pixelsChanged: r.differences.map((d) => d.changed).join(', '),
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
