# Banana interactive player

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

The [interactive rendering notes](../web-graphics.md#interactive-rendering) describe the queue and resolution policy.
See [camera occlusion](visibility.md) for the current web renderer and its controls.
Run the live probe with the regular build on a quiet host, one Chrome profile at a time.
Keep videos off for timings.
The control and candidate use the same player, offline cache and world with different renderer binaries.

```sh
DRAW="$PWD/web/graphics-before-banana" RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview control-fresh 1
RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview interactive-fresh 1
node web/checks/loading/partial.mjs
```

The probe waits for the readiness submission to drain, discards another two seconds and samples about 14 seconds.
It counts only drawn frames and calculates simulation rate from the corresponding worker step numbers.
A frame callback may arrive after the sampling window, so keep the callback count with its percentiles.
The same cache can produce different content counts across live runs.
Treat live timings as diagnostics until equivalent complete worlds are available.

## Live results

Each row is a separate run on this M4 Pro.
Both ordinary runs reached a scene scale of 0.50 with 4x MSAA on the 1280 by 813 canvas.
The fixed-resolution trial used a separate build with the same queue policy and a full-resolution floor.
It motivated keeping that floor optional in the final build.

| Renderer | Simulated steps/s | Draws/s | p95 frame gap | Median pending callbacks before draw | Median callback delay | Observed callbacks | Settlement |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 14.3 | 7.7 | 584 ms | 14 | 2,026 ms | 93/106 | 48.0 s |
| Interactive | 56.0 | 7.0 | 217 ms | 1 | 256 ms | 95/97 | 35.0 s |
| Full-resolution trial | 45.4 | 3.9 | 319 ms | 1 | 486 ms | 51/53 | 34.9 s |

The previous renderer submitted bursts and then stalled.
The new default advanced the game closer to its 60 Hz target and reduced long stalls, but average draw throughput fell slightly.
BananaEngine remains far below a smooth frame rate.
The interactive run entered at 13.0 s and settled at 35.0 s.
All runs had 109 failed content jobs.
The previous run reached 168,293 parts while the two interactive runs reached 178,830.
They all reported 1,970 meshes and 1,899 lights.
The measurements establish neither a controlled GPU speedup nor pixel equivalence across these live runs.
The results are in ignored `out/load-lab/clearview-banana-{legacy,responsive,production}-1.json` in table order.
For a new sharp run, set `QUERY='play&sharp'` on the live probe.

## Visibility results

The first opaque-only BananaEngine pair (`banana-vis-compare1`) reduced submitted main triangles by 8.46 to 10.49 million and shadow triangles by 8.09 to 8.13 million across three checkpoints.
The exact RGBA hashes matched at all three frames at 1280 by 812, full detail and 4x MSAA.
The median serialized frame time was 115.1 ms for the control and 95.5 ms for this prototype.
This is a single pair with 127 failed jobs on the tape.
The second prototype includes depth-tested layers and transparent geometry.
Its BananaEngine run had competing browser activity and cannot support a timing comparison.
In the small-world pair (`banana-small-compare2`), frame 71 differed at 31 pixels by at most one channel level.
The control has exhibited this variation before.
The ordinary gate held these prototypes.
See the [current player results](visibility.md#player-settings) for the subsequent hierarchical implementation.
