# BananaEngine transparency on Apple silicon

**Held for frame time and incomplete content.**
The two experiments in `e100ae6` and the subsequent sky sampling trial are independent.
None selects a GPU vendor or changes the installed player.
The [previous experiments](bananaengine-gameplay.md#isolating-material-sampling) describe the constant-index sampling control.

## Fragment shading

The M4 Pro ran Chrome 158 on WebGPU over Metal.
In a diagnostic that kept the draws but replaced the main material, decal and glass shaders with constant color, the main pass took a median 5.77 ms.
That deliberately incorrect picture bounds the cost of the remaining work.
It also lets the compiler remove unused interpolants, so the difference includes vertex output work.

The control's last eleven seconds of system-wide AGX counters showed median renderer utilization of 99% and tiler utilization of 10%.
The split-scene counter stayed at zero.
These samples support the fragment timing diagnosis but cannot identify a register spill or attribute other processes' work to this tab.
Apple describes [dynamic register allocation](https://developer.apple.com/videos/play/tech-talks/111375/) and [profiling occupancy](https://developer.apple.com/videos/play/tech-talks/111374/).
No per-shader occupancy or spill counters were captured here.

The [pass selector](../../engine/rook/crates/rook-render/src/renderer/passes/transparent.rs) separates lit file meshes with tiled maps by the same pattern stored on the instance.
The mesh has to be resident before the renderer can exclude terrain.
Glass, water, force fields, unlit objects, surface patterns, mesh UV materials and draws on top retain their existing paths.
The [fragment entry points](../../engine/rook/crates/rook-render/src/shaders/parts.wgsl) share projection, normal perturbation, texture gradients, tint, lighting and blending with the general shader.
A fixed pattern makes the number of texture taps predictable and excludes unused material branches.
No alpha threshold, texture substitution or distance limit is added.

The [paired probe](../../web/render-lab/shader-pairs.mjs) substitutes only the general fragment entry point for control frames in the same tab.
It alternates the order of 24 pairs after a ten-second quiet window.
The paired shader trial at spawn issued 929 specialized draw commands in its first measured frame.
Count calls at the WebGPU boundary.
In wgpu 30.0.2 the web backend expands a multi-draw into individual indexed indirect commands.
The probe rejects a change of camera position or render settings, missing timestamps and empty treatment groups.
Simulation and animated objects continue to advance between measurements.

| Live main pass, 24 pairs | General p50 | Specialized p50 | Median paired saving | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| Exclude terrain and fix the tile pattern | 122.03 ms | 78.91 ms | 41.68 ms | 22 |
| Also specialize map, glass, surface and adornment branches | 126.62 ms | 59.05 ms | 66.78 ms | 24 |

The final trial's p95 was 173.87 ms for the control and 85.92 ms for the specialized shader.
A paired saving uses the difference inside each pair.
These numbers measure intact main passes and exclude other GPU passes, simulation, presentation and the wait for completion callbacks.

## Where the work remains

A diagnostic replaced color writes with additive coverage counters in the four channels of the floating-point scene target.
It kept depth tests and resolved the four samples before readback.
At 640 × 407, 16,302 of 260,480 pixels received tiled transparency.
The maximum was 174 layers at a pixel and the 99th percentile across the screen was 22.75.
Fractional counts reflect partial MSAA coverage.
These numbers measure coverage after depth testing and exclude helper invocations.

| Filtered base texture alpha times part opacity | Share of tiled coverage |
| --- | ---: |
| Zero | 3.1% |
| Above zero and below 0.002 | 16.0% |
| 0.002 to below 0.05 | 32.8% |
| At least 0.05 | 48.1% |

About 77% of tiled coverage was within 300 studs.
The scopes for an exact zero-alpha shortcut and for distant mesh simplification are therefore limited.
Dropping small nonzero contributions would change blending.

In a separate eight-round screen, the median intact main pass was 60.36 ms.
Replacing material shading with a base image and PBR on the interpolated normal took 14.32 ms.
Keeping mapped materials but substituting a simple output for final PBR took 27.23 ms.
Flat outputs took 5.60 ms.
These substitutions change the picture, can eliminate upstream work and cannot be added together.

For a CPU diagnostic, the regular, tiled, mapless and image fragment entries returned the interpolated color.
At 1280 × 813 the real player then averaged 60.00 FPS over 839 intervals with a 7.27 ms final GPU window.
The p95 gap was still 21.7 ms.
Requesting the next batch during drawing with the [overlap experiment](bananaengine-gameplay.md#after-request-activity-settled) averaged 60.01 FPS over 844 intervals with a 28.6 ms p95 gap.
One representative steady packet carried 511,632 bytes with 446 changed parts, 432 moves, five GUI places and 39 lights.
Neither diagnostic qualifies as a playable result.

## Sky sampling

Each sky visibility calculation reads up to four locations in the lighting volume.
The [sky experiment](../../web/render-lab/experiments/sky.patch) clamps the coordinates before sampling and selects 1.0 outside the volume.
This moves a decision past each texture read, which may let the compiler schedule more reads together.
It can also issue unnecessary reads outside the volume.
Local light and sun lookups retain their exterior checks.

Two interleaved screens on the combined build measured median main passes of 61.01 → 46.27 ms over nine rounds and 53.35 → 48.04 ms over ten.
The latter was faster in seven rounds.
Moving the sky calculation earlier in PBR reached 42.73 ms but changed six replay images.
Reading local light unconditionally as well took 56.23 ms in the second screen.
Only the sky sampling change went on to a separate compiled player.

## Isolating the last meshes

GPU time rose from 16.06 ms with 1,864 meshes to 53.02 ms with 1,970 meshes as the world finished loading.
Both readings were at half scale.
These moving windows also include changes to the scene, lighting and uploads.

To separate the costs, a disposable tab recorded the arguments to indexed indirect draws and switched selected fragment entries to interpolated color.
It kept the same vertex stages, culling, depth writes and blend states.
The first observation of a draw used the index buffer, first index and vertex offset as its key.
Pool growth can give an existing mesh a new key, so the late group describes when those draw ranges appeared.
It cannot date individual downloads.

| Group with diagnostic shading | First measured triangle count | Median main pass over nine rounds |
| --- | ---: | ---: |
| None | 0 | 56.4 ms |
| Ranges first observed from 1,850 meshes onward | 2,653,614 | 21.0 ms |
| Tiled transparency within that late group | 759,520 | 30.7 ms |
| Tiled draws with 1,280 or 576 triangles per instance | 719,680 | 35.4 ms |
| Other ordinary transparent draws on the general shader | 95,099 | 38.0 ms |
| All opaque draws | 9,271,744 | 41.7 ms |

The two triangle counts match the grass and bush sizes, but size alone cannot identify a mesh.
A second, ten-round probe read instance flags.
The mesh UV group had 58,879 triangles, with a median main pass of 36.4 ms when flattened against 46.0 ms for the control.
The draw counts use submitted geometry before depth rejection.
The groups overlap and the changes affect which colors reach the frame.
Delaying these draws until after loading would leave the same bottleneck in play.

## Material projection

The [organic projection experiment](../../web/render-lab/experiments/organic.patch) removes the wedge calculation from the specialized two-tap file shader.
Only primitive wedges set the slope flag.
They continue through the general shader, even when the material uses the organic pattern.
The first compiled version changed view 40.
Moving the constant check into the projection function preserved every checkpoint.
Applying a similar shortcut to regular tiling changed 21 views in an isolated probe.

The [mesh UV experiment](../../web/render-lab/experiments/uv.patch) gives lit file meshes with surface maps on their own coordinates a separate fragment entry.
It retains the shared alpha calculation, tint, texture gradients, per-pixel lighting and blend order.
The selector runs after the material exclusions for glass, water and force fields.
Terrain still falls back when the mesh is resident.
Tests check selection, fallback, and vertex and fragment interfaces for both binding schemes.

The first mesh UV screen was faster in five of ten rounds.
A second screen was faster in ten of twelve rounds, with a median intact main pass of 37.4 ms against 47.6 ms.
An additional exit after computing zero surface alpha took 45.2 ms.
These screens informed the live tests.
They do not establish a consistent improvement.
Separate compiled builds for each projection change and their combination matched the surrounding sky controls on all 72 replay views, including geometry and settings.

## Instance uploads

A separate upload trace compared the sorted transparent buffer at 134 sampled intervals.
Each comparison found 87 changed records among 8,817, spanning 722 positions.
The shader experiment leaves order unchanged.
The [upload experiment](../../engine/rook/crates/rook-render/src/renderer/passes/transparent.rs) compares each destination's bytes when rebuilding the list, including repeated passes and recycled slots.
One write covers the first through last changed instance, including gaps.
A replacement GPU buffer always receives the whole active range.

At spawn, median transparent bytes written fell from 1,304,916 to 106,856 per drawn frame.
Median bytes across all buffer writes fell from 1,581,380 to 383,360 and CPU time in those writes fell from 0.4 to 0.1 ms.
The change in gameplay FPS was too small to attribute to the upload experiment.

## Live gameplay

These local-cache runs used the same camera position near (321.45, 429.78, 2511.45) and the same authored simulation.
Each ended with 178,830 parts, 1,970 meshes, 1,899 lights and 150 failed requests out of 3,215.
The cache differs from the sanitized cross-device comparison.
The adaptive scene was 640 × 407 with 4× MSAA, a 0.50 render scale and a 0.70 LOD scale.
GPU time here is the final 30-frame window reported by the renderer.
The FPS column uses elapsed gameplay time after warmup.
The simulation can step at 60 Hz while the player renders much more slowly.

| Build | Drawn FPS | p95 gap | GPU window | Gaps within 16.67 ms |
| --- | ---: | ---: | ---: | ---: |
| Constant-index control | 8.88 | 156.1 ms | 102.89 ms | 0/124 |
| Fixed pattern and terrain exclusion | 11.76 | 134.5 ms | 81.79 ms | 0/165 |
| Specialized shader | 16.11 | 99.6 ms | 62.91 ms | 0/226 |
| Specialized shader and trimmed uploads | 16.14 | 99.0 ms | 61.41 ms | 0/227 |
| Closing constant-index control | 8.53 | 168.2 ms | 112.66 ms | 0/120 |
| Specialized shader, trimmed uploads and sky sampling | 17.56 | 83.9 ms | 54.13 ms | 0/247 |
| Sky sampling and organic projection | 18.30 | 83.6 ms | 54.46 ms | 0/258 |
| Sky sampling and mesh UV shading | 21.16 | 67.2 ms | 43.71 ms | 0/297 |
| Sky sampling and both projection changes | 23.17 | 61.2 ms | 40.63 ms | 29/327 |
| Closing sky sampling control | 17.79 | 83.8 ms | 51.58 ms | 0/250 |

The separate `sharp` run forced 1280 × 813 at 4× MSAA with the same adaptive 0.70 LOD scale.
The tiled shader with trimmed uploads drew 10.28 FPS with a 128.6 ms p95 gap, a 96.40 ms final GPU window and zero of 144 gaps within budget.

At the same 1280 × 813 resolution, the fastest adaptive candidate (sky sampling and both projection changes) drew 15.22 FPS.
Its p95 gap was 89.2 ms, with a final GPU window of 64.82 ms and 0 of 215 gaps in budget.
The combined projection build had 29 short intervals at half scale.
These measure consecutive CPU submissions.
They do not demonstrate that the GPU completed each frame in time.
Each gameplay variant ran once in this series.
The two sky controls bracket the projection tests.
The image comparisons are deterministic on the recorded route, while live animation and the exact number of visible triangles can vary.

## Walking at full detail

The private build switch `FIXED_DETAIL=1` holds the geometry detail scale at one while preserving the ordinary upload budget, simulation and queue depth.
The [walking benchmark](../../web/checks/loading/walk.mjs) selects `play&sharp`, waits 9.3 seconds after the later of the ready fence and the last content change, and alternates W and S for twelve 1.25-second holds.
It rejects a stationary camera, a change in content during input, MSAA below four samples or a sampled render or detail scale below one.
Run these commands after building the combined projection experiment in [Reproduction](#reproduction).

```bash
export DRAW="$PWD/out/banana/combined-walk"
FIXED_DETAIL=1 bash out/render-lab/combined-test/source/web/graphics-check.sh "$DRAW"
WALK=1 node web/checks/loading/bench.mjs clearview combined-walk
```

The camera covered 20.48 studs along Z during 202 measured intervals.
At 1280 × 813 with 4× MSAA, gameplay averaged **14.11 FPS**, with 59.87 simulation steps per second.
The median gap was 73.3 ms, p95 was 97.0 ms and the last GPU window was 70.32 ms.
Zero gaps met the 16.67 ms budget.
This changes both motion and the LOD setting, so the difference from the still view cannot be attributed to either alone.

With the same sequence of key presses, the constant-index control drew 4.14 FPS and simulated 29.29 steps per second.
Its p95 gap was 284.7 ms and the camera covered 8.83 studs.
Repeating the combined walk gave 13.81 FPS and 59.80 steps per second over 20.73 studs, with a p95 gap of 103.6 ms.
Neither combined run had a single gap in budget across 399 intervals.
The control's slower simulation traveled less far, so only the separate replay comparisons hold the camera path fixed.

## Full-resolution shading costs

At spawn the combined walking build submitted 14.09 million triangles in the main pass.
For ten rounds in alternating order, a diagnostic kept each group's draws, depth tests and blending but returned the interpolated color from its fragment shader.
The camera position stayed fixed and animation continued.
The changes also allow the compiler to drop unused vertex outputs.
The median main pass took 72.48 ms unchanged, 25.30 ms with only transparent shading simplified, 36.93 ms with only opaque shading simplified and 6.09 ms with both groups, images and glass simplified.
These are separate runs with overlapping costs.
Each of the first two groups alone needs work to reach a 16.67 ms budget for the whole frame.

## Opaque built-in shapes

The [opaque experiment](../../web/render-lab/experiments/opaque.patch) shares the part shader and passes a constant that excludes terrain projection, blades and water for built-in shapes.
Only opaque batches with a resident non-terrain mesh and a non-file shape can use this pipeline.
It preserves draw order, culling, the vertex stage, output precision and the shadow path.
The first trial specialized every non-terrain opaque mesh and changed replay view 51.
Repeating with just imported non-terrain meshes changed the same view.
Restricting specialization to built-in shapes matched all 72 views, settings and geometry between two controls.

In a 24-pair, full-resolution comparison at spawn, the first frame issued 551 eligible draws.
The median intact main pass fell from 46.33 to 39.19 ms and p95 fell from 58.52 to 50.33 ms.
The new entry was faster in 18 pairs with a median paired saving of 5.96 ms.
Animation continued between frames and the GPU ran through the ordinary live queue.

| Full-detail walking in run order | FPS | Simulation Hz | p95 gap | Last GPU window | Gaps in budget |
| --- | ---: | ---: | ---: | ---: | ---: |
| Combined plus built-in shapes | 20.48 | 59.97 | 68.1 ms | 42.66 ms | 0/295 |
| Combined control | 19.94 | 59.96 | 68.1 ms | 40.76 ms | 0/285 |
| Built-in shapes repeat | 21.00 | 60.02 | 64.7 ms | 39.98 ms | 1/302 |
| Original sampling control | 5.99 | 44.48 | 265.1 ms | 163.12 ms | 0/86 |

The combined control here is the same binary that drew 14.11 and 13.81 FPS earlier.
Run-to-run variation exceeds the difference between the candidate and its neighboring control.
Use the paired measurements to estimate the shader's benefit at spawn.
The walking trials still miss the frame budget and have 150 unavailable requests out of 3,215.

After preparing the combined build below, compare the two renderers on the same recording.
For walking, use separate labels for the candidate, control and repeat.

```bash
bash web/render-lab/private.sh opaque opaque-test combined-test
bash web/render-lab/private.sh settled opaque-images opaque-test
IMAGES=1 node web/render-lab/bench.mjs authored opaque-comparison combined-images opaque-images
export DRAW="$PWD/out/banana/opaque-walk"
FIXED_DETAIL=1 bash out/render-lab/opaque-test/source/web/graphics-check.sh "$DRAW"
QUERY='play&sharp' node web/render-lab/live-passes.mjs opaque-pairs opaque
WALK=1 node web/checks/loading/bench.mjs clearview opaque-first
WALK=1 DRAW="$PWD/out/banana/combined-walk" node web/checks/loading/bench.mjs clearview combined-control
WALK=1 node web/checks/loading/bench.mjs clearview opaque-repeat
```

## Zero opacity

A pixel can receive many layers of foliage.
Small alpha values accumulate across those layers.
The [zero opacity experiment](../../web/render-lab/experiments/zero.patch) returns transparent black when a specialized material contributes exactly zero.
These pipelines use source alpha blending with depth writes disabled.
Tiled meshes compute texture derivatives before returning.
Mesh UV draws wait for the surface alpha mode, since a mask can affect tint while keeping the surface opaque.
The general shader still handles terrain, glass, neon and the other special cases.

A screen at spawn switched shaders in one warmed tab over 14 rounds at 1280 × 813, 4× MSAA and unit detail.
These are main pass medians on the M4 Pro.
The animation continues between frames, so the small timing differences need a gameplay check.

| Fragment change | Main pass | Changed images in a separate compiled replay |
| --- | ---: | ---: |
| Opaque built-in control | 40.24 ms | 0 of 72 between controls |
| WGSL `discard` on zero tiled texture alpha | 45.12 ms | Untested |
| Return early on zero final mesh UV alpha | 38.21 ms | 0 of 72 |
| Return early on exact zero for both paths | 38.40 ms | 0 of 72 |
| Skip effective alpha below 0.002 on translucent tiled parts | 38.73 ms | 15 of 72 |
| Skip texture alpha below 0.5 on translucent tiled parts | 32.60 ms | 72 of 72 |

Even suppressing every tiled contribution with part opacity below one left a 24.28 ms main pass.
This diagnostic removes visible surfaces and exceeds the whole frame budget of 16.67 ms.
The lab keeps the exact zero experiment for comparison.

At full detail the first walk reached 20.26 FPS, the opaque built-in control reached 19.09 FPS and the repeat reached 15.52 FPS.
The p95 frame gaps were 74.4, 86.8 and 105.4 ms respectively.
All three runs had 150 unavailable requests out of 3,215.
The candidate finished on either side of the control, so the trial shows no reliable speedup.
Keep the shared player unchanged.

After the opaque built-in trial, keep its build flags and compare the same recording with surrounding controls.

```bash
bash web/render-lab/private.sh zero zero-test opaque-test
bash web/render-lab/private.sh settled zero-images zero-test
IMAGES=1 node web/render-lab/bench.mjs authored zero-comparison opaque-images zero-images
export DRAW="$PWD/out/banana/zero-walk"
FIXED_DETAIL=1 bash out/render-lab/zero-test/source/web/graphics-check.sh "$DRAW"
WALK=1 node web/checks/loading/bench.mjs clearview zero-first
WALK=1 DRAW="$PWD/out/banana/opaque-walk" node web/checks/loading/bench.mjs clearview zero-control
WALK=1 node web/checks/loading/bench.mjs clearview zero-repeat
```

## Metal trace

A separate three-second Metal System Trace targeted the disposable Chrome GPU process at full resolution at spawn after the requests settled.
Collect active `metal-gpu-intervals` for that process, merge overlapping intervals within each encoder ID and channel, and group by the render command label in that capture.
The busiest group was `Command Buffer 0:Render Command 9`, with 57 encoder IDs.

| Channel | Median active time per encoder | p95 | Active time in the capture |
| --- | ---: | ---: | ---: |
| Fragment | 47.14 ms | 66.79 ms | 2,653.18 ms |
| Vertex | 12.94 ms | 13.08 ms | 693.45 ms |

Channels overlap.
The trace includes work in flight at its boundaries, and the command numbers are specific to that recording.
Chrome also submitted compositing work, so counting command buffers as gameplay frames would inflate FPS.
The trace confirms the larger fragment cost.
It did not expose per-shader register usage, texture stalls or occupancy.

## Image gate

The first standalone shader reached 18.93 FPS but changed 25 of 72 replay hashes.
In each of six inspected mismatches, one pixel changed by one channel step.
That version was rejected.
The shared shader implementation, with and without upload trimming, matched repeated control hashes, geometry and settings at all 72 recorded views at 1280 × 812, 4× MSAA and unit render and LOD scales.
The earlier fixed-pattern shader with trimmed uploads also matched.
The compiled sky sampling build matched both surrounding combined controls at all 72 views, including settings and geometry.
This route cannot certify every camera or the missing assets.

## Reproduction

Prepare the authored simulation, recording and vertex table with the [geometry pipeline](bananaengine-geometry.md#offline-geometry).
Use fresh output names and run the tabs serially.
The first loop builds normal players from the same snapshot.
The second set of builds drains uploads and completes lighting work for repeatable image checks.

```bash
set -eu
export SIM="$PWD/out/banana/authored" ROOK_WELDED_MESHES="$PWD/out/banana/prepared/vertices.msgpack"
export HIERARCHY=1 MAPLESS=1 CHUNKS=1
unset TILED TRIM_UPLOADS REPLAY
bash web/render-lab/private.sh taps material-test
src="$PWD/out/render-lab/material-test/source"
for arm in control tiled both; do
  case "$arm" in
    control) export TILED=0 TRIM_UPLOADS=0 ;;
    tiled) export TILED=1 TRIM_UPLOADS=0 ;;
    both) export TILED=1 TRIM_UPLOADS=1 ;;
  esac
  export DRAW="$PWD/out/banana/material-$arm"
  bash "$src/web/graphics-check.sh" "$DRAW"
  STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview "material-$arm" 1
done
node web/render-lab/live-passes.mjs material-pairs tiled
QUERY='play&sharp' STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview material-sharp 1
unset DRAW TILED TRIM_UPLOADS
bash web/render-lab/private.sh settled material-reference material-test
settled="$PWD/out/render-lab/material-reference/source"
REPLAY=1 TILED=1 bash "$settled/web/graphics-check.sh" "$PWD/out/render-lab/material-tiled"
REPLAY=1 TILED=1 TRIM_UPLOADS=1 bash "$settled/web/graphics-check.sh" "$PWD/out/render-lab/material-both"
IMAGES=1 node web/render-lab/bench.mjs authored material-images material-reference material-tiled material-both

export TILED=1 TRIM_UPLOADS=1
bash web/render-lab/private.sh sky sky-test material-test
bash out/render-lab/sky-test/source/web/graphics-check.sh "$PWD/out/banana/sky"
bash web/render-lab/private.sh settled sky-images sky-test
IMAGES=1 node web/render-lab/bench.mjs authored sky-comparison material-both sky-images
export DRAW="$PWD/out/banana/sky"
STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview sky-live 1

bash web/render-lab/private.sh organic organic-test sky-test
bash web/render-lab/private.sh uv uv-test sky-test
bash web/render-lab/private.sh uv combined-test organic-test
for arm in organic uv combined; do
  bash web/render-lab/private.sh settled "$arm-images" "$arm-test"
  bash "out/render-lab/$arm-test/source/web/graphics-check.sh" "$PWD/out/banana/$arm"
done
IMAGES=1 node web/render-lab/bench.mjs authored projection-images sky-images organic-images uv-images combined-images
for arm in organic uv combined sky; do
  export DRAW="$PWD/out/banana/$arm"
  STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview "projection-$arm" 1
done
export DRAW="$PWD/out/banana/combined"
QUERY='play&sharp' STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview projection-sharp 1
```

Read `comparison` in the paired report and `render.steady.transparentBytes` in each live report.
The full [promotion gate](../web-render-loop.md) still applies.
