# Banana GPU tickets

Codex owns integration and promotion.
Each ticket moves from In progress to Testing, then to Held or Eligible for live validation.
A merged experiment stays off in normal play until both the [fixed-frame gate](../web-render-loop.md) and gameplay checks pass.
Read the [measurements](#measurements) and [reproduction steps](#reproduce) before changing a default.
The renderer implementation is in `9e657dd` and builds on the shader in `4a7f80c`.
No vendor name selects a path, and a technique with no eligible work has no performance verdict.

| Ticket | Owner | State | Experiment | Required evidence |
| --- | --- | --- | --- | --- |
| [GPU-001](#gpu-001) | Geometry | Held | Hierarchical occlusion | Occluded instances, exact images, wall and submit time |
| [GPU-002](#gpu-002) | GPU architecture | Held | GPU-driven drawing | Indirect commands processed, safe fallback, frame and submit time |
| [GPU-003](#gpu-003) | Geometry | Held | Hierarchical LOD | Group decisions, same levels and triangle counts |
| [GPU-004](#gpu-004) | Integration | Held | Clustered lighting | Fewer light references, same lit voxels |
| [GPU-005](#gpu-005) | Shadows | Held | Shadow reuse | Hits, invalidations and correct depth |
| [GPU-006](#gpu-006) | Integration | Held | Shader specialization | Actual specialized draws and identical colors |
| [GPU-007](../web/bananaengine-geometry.md#offline-geometry) | Geometry | Held | Offline detail and exact vertex reuse | Eligible levels used, fewer vertices, unchanged corners and images |
| [GPU-008](../web/bananaengine-geometry.md#spatial-work) | Visibility | Held | Spatial drawing and deferred mesh requests | Visible slots, shadow coverage, demand after movement |
| [GPU-009](../web/bananaengine-geometry.md#command-reuse) | Integration | Held | Persistent render bundles | Cache hits, recording cost and invalidation |
| [GPU-010](../web/bananaengine-geometry.md#transparent-shaders) | Shaders | Held | Compact transparent stage interface | Same eligible draws, pixels and GPU timing |
| [GPU-011](../web/bananaengine-gameplay.md#isolating-material-sampling) | Shaders | Held | Constant sample indices, packed channels and early exits | Live frame gaps, equal sampling and exact images |
| [GPU-012](../web/bananaengine-gameplay.md#gameplay-on-both-backends) | Integration | Held | Live player on both GPU backends | CPU phases, queue pressure, camera and quality scales |
| [GPU-013](../web/bananaengine-transparency.md#fragment-shading) | Shaders | Held | Fixed-pattern transparent materials | Paired live pass time, exact replay hashes and frame gaps |
| [GPU-014](../web/bananaengine-transparency.md#instance-uploads) | Integration | Held | Trim unchanged transparent uploads | Byte equality, upload volume and live frame gaps |
| [GPU-015](../web/bananaengine-transparency.md#sky-sampling) | Shaders | Held | Sample clamped sky voxels before selecting exterior light | Paired pass time, exact replay hashes and gameplay across render scales |
| [GPU-016](../web/bananaengine-transparency.md#material-projection) | Shaders | Held | Organic projection and dedicated mesh UV shading | Isolated and combined image tests, frame pacing and a full-resolution run |
| [GPU-017](../web/bananaengine-transparency.md#opaque-built-in-shapes) | Shaders | Held | Opaque built-in shapes without terrain code | Replay equality for each mesh class and full-detail walking with a control |
| [GPU-018](../web/bananaengine-geometry.md#cpu-visibility-and-shadow-receivers) | Visibility | Held | Prepare camera and shadow slots before submission | Exact replay, distance cutoffs, CPU submission and M4 throughput |
| [GPU-019](../web/bananaengine-transparency.md#zero-opacity) | Shaders | Held | Skip shading at exactly zero opacity | Exact images and full-detail walks against the opaque built-in control |
| [GPU-020](../web/bananaengine-geometry.md#distant-proxies-and-gameplay-lighting) | Visibility | Held | Distant mesh proxies and diffuse lighting for gameplay | Adaptive walk, 72 views, CPU stages and GPU timestamps |
| [GPU-022](../web/bananaengine-geometry.md#full-resolution-distance-detail) | Visibility | Held | Full resolution with projected mesh and surface detail | Matched replay images, GPU time and focused walks at unit scale |
| [GPU-023](../web/bananaengine-geometry.md#temporal-reconstruction-and-still-cameras) | Visibility | Held | Reproject the scene during camera movement and render at canvas resolution at rest | Matched native references, stop and start controls, edge detail and focused walks |

## GPU-001

[Hierarchical Z visibility](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/greene93.pdf) uses depth bounds to reject an entire region.
Reduce the existing conservative screen grid into coarser levels, storing the farthest blocker and preserving holes.
A box can be rejected only if its nearest point lies behind valid coverage everywhere it projects.
Expect fewer main triangles in obscured streets.
An open skyline can make the grid cost more than the geometry it saves.
Test gaps, camera cuts and near-plane intersections.

The [coverage grid](../../engine/rook/crates/rook-render/src/batch/occlusion.rs) keeps the exact fine test when a coarse cell includes a gap.
The flat and hierarchical implementations both culled 1,595, 549 and 1,793 instances at the three BananaEngine checkpoints.
At the last checkpoint the main pass went from 22,751,823 to 11,696,598 triangles and the sun from 10,584,290 to 2,480,838.
Both variants also refine per-instance frustum tests, including the sun.
Only the flat-to-hierarchy comparison isolates the extra depth levels.

## GPU-002

[Compute-driven indirect drawing](https://github.khronos.org/Vulkan-Site/samples/latest/samples/performance/multi_draw_indirect/README.html) lets GPU work determine the ranges the following render pass draws.
Filter dense opaque ranges before indirect execution without waiting for GPU readback.
Keep the order of surviving instances and independent sun visibility.
Use the ordinary draw path if compute or indirect capabilities are absent.
Expect lower vertex work for partially visible groups and extra dispatch cost for fully visible scenes.
CPU counters describe submitted work before GPU trimming.

The [compute kernel](../../engine/rook/crates/rook-render/src/shaders/visibility.wgsl) trims up to one 16-slot chunk from each end of runs with at least 256 triangles per instance.
At the last checkpoint it received 2,224 commands instead of zero.
It can leave a command unchanged.
A [GPU readback test](../../engine/rook/crates/rook-render/src/renderer/draws/visibility.rs) verifies the resulting ranges separately from timed replay.
Measure actual surviving vertices before expanding this to full stream compaction.

## GPU-003

The [60 FPS follow-up](../web/clearview-frame-budget.md#how-far-can-mesh-lod-go) measures projected size, the coarsest allowed levels and single-level geometry.

[Hierarchical levels of detail](https://gamma-web.iacs.umd.edu/HLOD/paper/HLOD.pdf) use groups to make coarser decisions at distance.
Here the hierarchy can choose a shared authored level when group bounds prove every member would pick it.
Fall back to individual choices near boundaries, across mixed fidelity and where hysteresis matters.
The objective is less CPU selection work with unchanged draw order, decals and triangle counts.
This experiment does not bake replacement geometry.

The [selector](../../engine/rook/crates/rook-render/src/renderer/draws/detail.rs) tests up to 16 adjacent slots and updates per-owner history even on a grouped decision.
BananaEngine used 439, 387 and 440 group decisions across the camera and sun passes, up from zero, with unchanged triangle counts.
Group selection still walks owners to preserve fidelity.
Measure that walk on a scene with more repeated meshes before considering a change to the default.

## GPU-004

The [lighting follow-up](../web/clearview-frame-budget.md#where-the-lighting-time-went) compares active GPU pass times with the narrower voxel-center bounds.

[Clustered shading](https://www.cse.chalmers.se/~uffe/clustered_shading_preprint.pdf) restricts each region to lights that can reach it.
Rook already clusters lights in world space for its voxel compute shader.
Refine the padded box assignment by intersecting a padded sphere with each cell.
Keep the original order and the full allowance for moving lights.
Expect shorter lists on large lights, at the cost of additional work when rebuilding the index.
Check grid boundaries, dark lights, movement within the allowance and negative positions.

The [light index](../../engine/rook/crates/rook-render/src/lighting/local/hash.rs) kept 130,658 of 199,287 references in BananaEngine and 2,509 of 3,882 in the small world.
The test compares contributing light order at 226,981 voxel centers.
Smaller lists save space even when a given frame spends little time updating lighting.
Measure a light-heavy update cycle separately from steady rendering.

## GPU-005

[Shadow map reuse and invalidation](https://dev.epicgames.com/documentation/unreal-engine/virtual-shadow-maps-in-unreal-engine) avoid rendering unchanged depth again.
Cache the whole sun depth map only when its fitted projection, caster inputs, geometry and draw selection still match.
Keep the sun's view independent of the camera's occlusion decision.
A hit can save at most the cost of the original shadow pass before cache overhead.
Moving casters can leave zero useful hits.
Test motion, replacement geometry, disabled shadows and repeated static frames.

In BananaEngine [the cache](../../engine/rook/crates/rook-render/src/lighting/shadow/cache.rs) hit zero times in 71 intervals and redrew every time.
In a static headless test the second draw went from one shadow triangle to zero with byte-identical pixels.
Motion and mesh replacement forced redraws.
Investigate reuse by static region only if the measured shadow budget justifies more invalidation logic.

## GPU-006

[Shader specialization](https://docs.vulkan.org/samples/latest/samples/performance/specialization_constants/README.html) removes branches whose outcome is known for an entire draw.
Use the existing WGSL entry for eligible transparent file meshes without material maps.
Retain texture sampling, lighting and source-over blending, and skip lighting only at precisely zero contributing alpha.
Keep the general shader for exceptional materials, unlit overlays and terrain.
Expect cheaper fragments under heavy overdraw, possibly offset by pipeline changes.
The earlier [two-adapter comparison](../web-render-diagnostics.md#matched-builds-on-two-gpus) gave opposite results, so remeasure it against this revision's control.

The specialized path went from zero to 390, 471 and 411 draws across BananaEngine checkpoints.
No eligible draw appeared in the small world.
The combined build specialized 367 draws on the last frame, since visibility changes the input list.
Test on more transparent-heavy paths before selecting a shader policy.

## Measurements

The promotion check `node web/render-lab/cycle.mjs six-check final6-base final6-combined` returned `hold` before calibration.
The recordings contain 127 failed content jobs in BananaEngine and two in the small world.
Re-record both worlds with complete content and include an independent camera path.
The current gate also requires unchanged triangle counts, so visibility changes need a separate visibility review.
These measurements describe a recorded renderer workload.
They cannot establish live gameplay FPS or performance on untested hardware.

### BananaEngine, 14 December 2026

All times are milliseconds, lower is better.
The first row is the **before** measurement for each experiment.
The percentage is the change in median wall time relative to that control.
The three numbers in each BananaEngine column are median wall time, p95 wall time and median CPU submission time, in that order.
The GPU column measures median main and shadow pass durations in a separate instrumented Mac run.
The last column is the small world's median wall time on the Mac.

| Experiment | M4 Pro | Change | RTX 2060 | Change | Mac GPU main / shadow | Small |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 100.63 / 127.10 / 4.70 |  | 53.50 / 62.47 / 22.27 |  | 88.41 / 2.95 | 8.10 |
| Flat visibility | 89.35 / 116.60 / 6.10 | -11.2% | 50.90 / 66.20 / 19.10 | -4.9% | 75.89 / 0.72 | 8.00 |
| GPU-001 · Hierarchy | 91.25 / 121.80 / 6.25 | -9.3% | 47.20 / 62.35 / 18.95 | -11.8% | 78.18 / 0.72 | 8.10 |
| GPU-002 · GPU filtering | 95.85 / 124.20 / 4.75 | -4.7% | 52.50 / 60.40 / 22.30 | -1.9% | 83.23 / 1.51 | 8.10 |
| GPU-003 · Group LOD | 99.70 / 131.25 / 4.65 | -0.9% | 55.35 / 62.45 / 22.40 | 3.5% | 87.95 / 2.95 | 8.00 |
| GPU-004 · Light lists | 101.20 / 125.25 / 4.90 | 0.6% | 53.65 / 60.60 / 22.45 | 0.3% | 91.62 / 2.95 | 8.10 |
| GPU-005 · Shadow reuse | 100.15 / 121.90 / 4.80 | -0.5% | 50.90 / 60.00 / 21.25 | -4.9% | 87.43 / 3.01 | 8.00 |
| GPU-006 · Shader | 74.65 / 90.35 / 4.70 | -25.8% | 55.15 / 62.00 / 22.90 | 3.1% | 63.57 / 3.01 | 8.10 |
| All six | 64.15 / 81.00 / 5.95 | -36.2% | 46.00 / 65.90 / 18.80 | -14.0% | 52.95 / 0.72 | 8.10 |

The main screens ran once in each order on each machine, with two controls per screen.
Two observations per candidate expose order effects but give little precision for small differences.
The M4 Pro used Metal and headless Chrome 158.
The RTX 2060 used Linux Vulkan and headless Chrome 159 on a Ryzen 5 2600.
The same sealed WASM and BananaEngine recording (`554ef6eaaafa5be3`, SHA-256 prefix) were used on both.
Compare each build to its own host control because the browser, CPU and driver change across machines.
The small-world screen and the separate Mac GPU pass series each ran once.

The Mac controls took 100.0 and 101.3 ms in forward order and 99.3 and 101.9 ms in reverse order.
The shader took 74.3 and 75.0 ms, while all six took 65.1 and 63.2 ms.
All three image checkpoints matched across both orders, the small-world screen and the separate pass checks against their respective controls.
GPU-001 took 1.90 ms longer than flat visibility on the Mac.
GPU-002 reduced the Mac shadow pass to 1.51 ms.
GPU-003 did not materially lower CPU submission time.
GPU-004 saved 34.4% of the light references with no corresponding frame time improvement on the Mac.
GPU-005 had no cache hits, so any timing difference cannot represent reuse.
GPU-006 was the largest isolated improvement on the Mac.

On the RTX 2060 the controls took 53.3 and 52.7 ms in forward order and 54.4 and 53.6 ms in reverse order.
The hierarchy took 46.1 and 48.3 ms versus 53.2 and 48.6 ms for flat visibility.
The incremental benefit varied from 7.1 to 0.3 ms.
The shader took 54.0 and 56.3 ms, slower than its controls in both orders.
The combined median improved by 14.0%, but its p95 rose by 5.5%.
Two unchanged controls differed by 6,715 pixels on frame 35 in the first screen and 1,888 pixels on frame 71 in the second.
Some candidates also produced hashes absent from the controls.
Isolate the changing regions on repeated controls before attributing them to an experiment.
No tolerance was applied.

### Which techniques earned their cost?

The follow-up repeats both the smaller combination (GPU-001 and GPU-006) and the full combination between new controls.
Judge it within its own series.
The two tab times show repetition and the timing column uses the same median / p95 / submission convention.

| Host | Experiment | Tab medians | Timing | Change |
| --- | --- | ---: | ---: | ---: |
| M4 Pro | Control | 103.20 / 99.30 | 101.25 / 131.15 / 4.90 |  |
| M4 Pro | Visibility + shader | 63.90 / 64.20 | 64.05 / 76.45 / 6.15 | -36.7% |
| M4 Pro | All six | 64.90 / 62.20 | 63.55 / 82.00 / 5.95 | -37.2% |
| RTX 2060 | Control | 53.10 / 53.30 | 53.20 / 62.70 / 21.80 |  |
| RTX 2060 | Visibility + shader | 56.90 / 46.90 | 51.90 / 64.75 / 19.70 | -2.4% |
| RTX 2060 | All six | 51.10 / 52.10 | 51.60 / 68.75 / 19.30 | -3.0% |

On the Mac the smaller combination came within 0.50 ms of all six at the median and reduced p95 by another 5.55 ms.
That gap in medians is smaller than the variation between the two control tabs.
Prioritize the simpler combination for another scene on the Mac.
On the RTX the full combination's median gain shrank from 14.0% to 3.0% and its p95 rose 9.6% against the fresh control.
The smaller combination lost its first trial and won its second.
Both combinations and the closing control differed from the opening control by 6,715 pixels at frame 35.
Retest visibility alone on this host after isolating that image instability.
Neither result supports choosing features from a GPU brand.

Private reports in `out/render-lab` use the labels `six-forward`, `six-reverse`, `six-rtx`, `six-rtx-reverse`, `six-small`, `six-pass-*`, `six-duo` and `six-duo-rtx`.
The build prefix is `final6`.

## Reproduce

Start with the [private recording instructions](../web-render-loop.md#reproduce-from-the-repository-root).
Use Bash with fresh names, the same sealed builds and the same recording on each host.
Keep the machine quiet and execute one browser test at a time.
The first command freezes the source once and compiles the control, flat visibility, six individual variants and two combinations.
All builds use the same WebGPU API.
The compute path checks the adapter capabilities and device limits before encoding work.
A device without the required support keeps its usual draw path.

```bash
bash web/render-lab/strategies.sh trial
export SCREEN=1
node web/render-lab/bench.mjs clearview front trial-{base,flat,hierarchy,indirect,hlod,clusters,shadows,shader,combined,base}
node web/render-lab/bench.mjs clearview back trial-{base,combined,shader,shadows,clusters,hlod,indirect,hierarchy,flat,base}
node web/render-lab/bench.mjs clearview subset trial-{base,duo,combined,combined,duo,base}
unset SCREEN
node web/render-lab/strategies.mjs out/render-lab/{front,back}.json
node web/render-lab/strategies.mjs out/render-lab/subset.json
```

Replace `clearview` with `small` and use fresh labels for a lighter workload.
For GPU pass times, run the [timestamp probe](../web-render-diagnostics.md#replay-and-resource-probes) separately on each build.
For example, `PASS_PROBE=intact node web/render-lab/bench.mjs clearview pass1 trial-base` records `rows[].passes` in milliseconds.
Keep that run out of the timing comparison.
Do not sum pass durations because they can overlap.

Each tab serializes 69 frames from submission through queue completion at 1280 × 812, 4× MSAA and unit render and LOD scales.
Read counters and hash exact RGBA separately on frames 0, 35 and 71.
Compare pictures within an adapter.
The counters for GPU filtering count commands sent to compute, including commands that survive unchanged.
Shadow counters accumulate from warmup, so subtract frame 0 from frame 71.
For each metric take the median across repeated tabs of the same build in a screen, then the median across screens.
The opening and closing controls expose drift.
The report rejects changed binaries, mixed adapters, incomplete series and competing browsers.
For a release candidate use `node web/render-lab/cycle.mjs release1 trial-base trial-combined` with fresh, complete recordings.
Promotion requires complete content, exact checkpoints including geometry counts, stable timings, a median gain of at least 10%, no losing pair and bounded p95 and memory, followed by gameplay validation.
