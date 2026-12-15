# Spatial reconstruction for BananaEngine

This private experiment compares single-frame filters on the same recorded camera path.
The browser draws the scene at 640 × 406 and presents at 1280 × 812.
The GUI stays at output resolution.
All arms use the fast lighting and geometry recipe, the same distance proxies, 4× MSAA and fixed mesh detail.
The reference renders that same recipe at 1280 × 812.
It measures the cost in clarity of rendering fewer pixels, independently of the fast lighting tradeoffs.

- `native` provides the full-resolution reference.
- `control` uses the existing bounded Catmull-Rom filter.
- `edge` uses the same five filtered reads and four neighboring texels.
  It strengthens the spline across a brightness edge and reduces the effect at crossings or low contrast.
  Each channel stays between the four local extrema.
  It adds no texture reads, render passes or frame history.
- `coverage` adds a separate experiment on top of `edge`.
  It keeps the four MSAA colors through the tone pass and uses their range to strengthen mixed-surface edges.
  This adds four sample loads per output pixel and requires storing about 8.3 MB of color samples per half-size frame.
  It makes no assumption about sample order.

## Reproduce the comparison

Run from the repository root.
Use fresh labels.
The lab expects the `bananaengine-raw` recording, the [visibility lab](../visibility/README.md) fast build's geometry cache and the browser player test inputs.
The scripts use the current replay harness with its `window.halfScene` check.
The revision selects the archived renderer and its dependencies.
All patches apply to copies under `out/render-lab/`.

```sh
export SPATIAL_REVISION=5c22e80
lab=web/render-lab/spatial
node --test "$lab/metrics.test.mjs"
for arm in native control edge coverage; do
  bash "$lab/build.sh" "${arm}02" "$arm" replay
  node "$lab/replay.mjs" "${arm}02"
done
node "$lab/compare.mjs" native02 control02 edge02 coverage02
```

Each process reserves the GPU for one replay.
It verifies the binary seal, packet hashes, scene size, sample count and screenshot hashes.
See `out/render-lab/spatial-<label>/sample/` for PNGs and the report.
Comparison requires matching browser, adapter, tape, source revision, camera, scene, detail and triangle counts.
Checkpoints 0, 35 and 71 sample the same views across arms.

For a focused walking test, use the installed simulation and a fresh private player build.
Run one arm per reservation.

```sh
bash "$lab/build.sh" walk-control02 control play
bash "$lab/build.sh" walk-edge02 edge play
bash "$lab/walk.sh" walk-control02 control02
bash "$lab/walk.sh" walk-edge02 edge02 control02
```

The walk checks movement, focus, a settled content window, no competing browser, zero forwarded requests, exactly half scene scale and fixed mesh detail.
The report goes to `out/load-lab/clearview-spatial-edge02-1.json`.
Passing a control trial as the third argument also checks the simulation build, browser, world, canvas, scene counts and content totals against that run.
Repeat this check without launching a browser using `node "$lab/walk-report.mjs" control02 edge02`.
Compare the distribution of presented frame gaps independently of simulation rate and the GPU's final rolling estimate.

## Results on the M4 Pro

The three checkpoints use 1,474,521, 2,311,718 and 1,756,635 main triangles, identical in all four builds.
The table gives equal weight to each checkpoint.
RGB error is the mean absolute difference per 8-bit channel.
For each horizontal or vertical pixel pair with an absolute luma change of at least 16 in the reference, measure the absolute error in its signed luma difference.
Contrast is the sum of absolute differences at those same pairs divided by the reference sum.
Stronger halos can increase that ratio, so read it alongside the two errors.

| Filter | RGB error ↓ | Edge error ↓ | Contrast relative to native |
| --- | ---: | ---: | ---: |
| Control | 2.854 | 32.37 | 45.7% |
| Edge | 2.775 | 31.56 | 48.1% |
| Coverage | 2.650 | 31.51 | 54.6% |

Edge lowered both errors at each checkpoint.
Repeating its capture reproduced all three pixel hashes.
Coverage lowered RGB error further on all three and helped most in the lower half, where edge error fell from 38.14 to 34.73.
In the upper half, edge error rose from 30.20 to 30.85.
Prefer edge as the simpler baseline.
Keep coverage experimental.
Neither filter can recover texture detail absent from a single low-resolution frame.
Three stills cannot establish stability during motion.

### Walking with fixed detail

One live Clearview walk per filter used a 640 × 407 scene on a 1280 × 813 canvas.
The installed simulation reached 1,970 meshes and reported 109 failed content jobs in each of the first two walks.
A separate game process was running on the host during testing.
The runs use different input timings and are unsuitable for attributing small differences in GPU cost to the filters.

| Filter | Mean FPS | p95 frame gap | Simulation | Last GPU estimate |
| --- | ---: | ---: | ---: | ---: |
| Control | 40.28 | 41.6 ms | 60.03 Hz | 17.76 ms |
| Edge | 45.85 | 34.6 ms | 59.95 Hz | 18.42 ms |

Neither met the 16.67 ms frame budget consistently.
The first coverage trial was stopped during loading.
The retry reached 8.07 FPS with simulation at 32.28 Hz, but only 150,735 parts and 2,986 requests compared with 178,921 parts and 3,215 requests in the control.
The report check rejects that comparison.
Keep its matched replay images for quality analysis and leave the live cost of coverage unresolved.
