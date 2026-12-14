// A prefix may only reject. Median paired gains, median tail and peak RSS
// ratios can recover, so leave those to the complete six-pair comparison.
import { isDeepStrictEqual as same } from 'node:util';

export function rejection(runs, pairs) {
  if (runs.some((r) => !same(r.checkpoints, runs[0].checkpoints))) return 'identicalQuality';
  for (const [a, b] of pairs) {
    if (b.wall.p50 >= a.wall.p50) return 'faster';
    if (b.wall.p95 > a.wall.p95 * 1.15) return 'tail';
  }
  for (const arm of pairs.length ? [pairs.map((p) => p[0]), pairs.map((p) => p[1])] : [runs]) {
    const medians = arm.map((r) => r.wall.p50);
    if (Math.max(...medians) / Math.min(...medians) > 1.15) return 'stableMedians';
  }
}
