# Camera occlusion in the web player

[Hierarchical Z-Buffer Visibility](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/greene93.pdf) combines object and image space rejection.
The [SIGGRAPH GPU-driven pipelines presentation](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf#page=20) motivates rejecting instances before expanding draw lists.
[GPU Gems 2, chapter 6](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful) describes the cost of synchronously waiting on visibility queries.

The web player reuses Rook's bounding hierarchy and builds a CPU coverage grid from the current view.
It has no GPU query dependency or previous-frame visibility cache.
For worlds above 10,000 entries, the camera projects inset rectangles inside opaque blocks onto a 256 × 144 grid.
It excludes blocks that cross the near plane, grow or face the camera in the shader, or fail the camera's size test.
A block can miss a chance to hide a mesh, for example when the block is seen edge-on.

## Proof for a covered tile

Use positive camera depth $w$ in studs, with nearer points having smaller values.
A projected rectangle covers the whole tile centered at $p$ only if every inward edge normal $n$ and edge point $v$ satisfies

$$n \cdot (p-v) > 0.55 (|n_x| + |n_y|).$$

The extrema of a linear function on a square occur at its corners.
Half a tile covers every sample and the extra 0.05 shrinks the trusted area.
On the projected plane, reciprocal depth is affine, $q(p) = 1/w = g \cdot p + b$.
Solve for $g$ from three corners and choose the smallest $q_i - g \cdot p_i$ over all four as the intercept.
The conservative minimum over the tile is $q_{min} = q(p) - 0.55 (|g_x| + |g_y|)$.
For positive finite values, $1/q_{min}$ bounds the farthest intersection.
The farthest vertex also bounds it, including when the reciprocal estimate is unusable.

Keep the smallest proven upper bound per tile and positive infinity for holes.
Each parent takes the maximum of its children.
If a parent includes gaps outside the query, retry the exact touched tiles.
For a mesh with at least 256 full-detail triangles, project all eight corners of its world bounds, expanded for terrain motion.
With positive clip depths, the projected box is inside the screen rectangle of those corners.
Let $d$ be the smallest corner depth and $D$ the maximum blocker bound across the touched tiles.
Reject only when $D + \max(1, 0.0001 d) < d$.
The edge and depth margins are numerical safeguards, not guarantees for arbitrary floating-point inputs.

Apply the test after LOD selection so hidden entries still update their distance history.
Preserve sorted transparency and GUI boundaries.
Depth-biased decals, highlights, on-top draws, other viewport worlds and the sun's shadow pass bypass camera occlusion.
Rebuild the grid every frame so camera cuts and moving doors need no cache invalidation.

## Verification

See the [matched 72-view test](../../web/render-lab/visibility/README.md#camera-occlusion) to isolate occlusion from frustum rejection.
The older comparison below also changes dense mesh frustum tests, including those in the shadow pass.

The ordinary web build enables hierarchical visibility, specialized transparent shaders for tiled materials, mesh UVs and meshes without maps, and [full-resolution browser shaders](#full-resolution-browser-shaders).
Explicit experiment flags in `graphics-check.sh` start from the original control so single-feature tests stay independent.
The commands below reproduce the older flat grid trial.
Use fresh labels and a quiet host with the [offline replay fixtures](../web-render-loop.md) from the repository root.

```sh
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/base-new
VISIBILITY=1 REPLAY=1 bash web/graphics-check.sh ../out/render-lab/visibility-new
VISIBILITY=1 REJECT_EARLY=1 node web/render-lab/bench.mjs clearview visibility-report base-new visibility-new
```

The report separates the number of removed triangles from equality of camera, scene, settings and exact RGBA at frames 0, 35 and 71.
This diagnostic cannot approve a build or relax the ordinary comparison.
See [the measured limitations](interactive.md#visibility-results).

## Matched replay results

On Apple Metal, the `cover02-images` run used recording `bananaengine-raw` (manifest SHA-256 prefix `3c2066263b54`).
The frustum control (`26a6de1cc3ff`) averaged 12,718,779 submitted main triangles.
The hierarchical build (`9c764bb566ef`) averaged 9,348,819, saving 26.50% overall and 18.08% to 40.16% per view.
It rejected an average of 1,648 instance slots per view.
All 72 final RGBA hashes and shadow triangle counts matched the control and repeat at 1280 × 812 with 4× MSAA.
The tape had 110 failed content jobs out of 3,165.
These counts describe submitted geometry for this recording only.
They do not measure saved downloads, memory or fragment shader invocations.

The private adaptive walk (`clearview-cover02-player-20261215-123440-walk-1`) moved 17.23 studs along Z and averaged 6.42 draws per second at half scale.
The last sample rejected 2,048 slots and submitted 14,416,193 main triangles.
This separate live session had 98 failed jobs and no paired live control.

The clean `cover02-repeat` replay ran frustum, culling, culling and frustum in four fresh tabs.
Median wall times were 99.8, 99.3, 99.0 and 100.6 ms respectively.
Median CPU submission times were 4.7, 5.9, 6.0 and 4.9 ms.
This small wall time difference and higher submission cost do not establish a gameplay speedup.
The first timing series had competing browser activity and was discarded.

## Player settings

The `active01-images` run repeated the 72 views without a baked mesh bank.
It used the original renderer, hierarchical visibility, visibility with the [tiled shader](bananaengine-transparency.md#fragment-shading), then the original renderer again.
All four runs had identical RGBA at every step and the same 110 failed jobs.
The original averaged 20,535,510 main triangles, compared with 9,348,819 for each candidate.
That 54.47% reduction includes individual frustum tests for dense meshes.
Those tests also reduced shadow submissions from 10,341,575 to 2,056,428 on average.
The camera depth grid never rejects a shadow caster.
Both candidates had the same geometry counts and averaged 1,648 rejected camera slots per frame.
The recording remains diagnostic because of the missing content.

Use fresh labels to reproduce the comparison and time the player at spawn.

```sh
bash web/render-lab/private.sh settled old
HIERARCHY=1 bash web/render-lab/private.sh control depth old
HIERARCHY=1 TILED=1 bash web/render-lab/private.sh control combined old
IMAGES=1 node web/render-lab/bench.mjs bananaengine-raw player-images old depth combined
bash web/graphics-check.sh "$PWD/out/render-lab/current-player/player"
export DRAW="$PWD/out/render-lab/current-player/player"
node web/render-lab/live-passes.mjs current-materials materials
node web/render-lab/live-passes.mjs current-tiled tiled
bash web/render-lab/visibility/live.sh current player walk
```

The adaptive walk with the ordinary renderer (`active02-player-20261215-130040-walk`) moved 18.55 studs along Z.
It averaged 9.94 draws per second over 143 intervals, with 4× MSAA, scene scale 0.50 and LOD scale 0.70.
The final sample rejected 2,106 slots.
This instrumented walk had 103 failed jobs and no matched control.

## Fragment cost after culling

In `active04-materials` the disposable player alternated the normal frame with a flat fragment output for one pipeline at a time.
It used 12 pairs per pipeline in both orders at 640 × 407 with 4× MSAA, after ten seconds of stable requests.
The camera position, scales and targeted draw counts matched.
The table shows the median within-pair change in WebGPU main-pass timestamps.

| Pipeline replaced | Indexed draws | Median saving | Faster pairs |
| --- | ---: | ---: | ---: |
| Opaque | 1,488 | 17.43 ms | 11/12 |
| General transparent | 1,543 | 21.95 ms | 12/12 |
| Tiled transparent | 913 | 27.53 ms | 12/12 |

Flat color changes the image and can eliminate vertex outputs and texture reads.
These differences cannot be added or treated as available speedups.
The player keeps full shading, depth and blending.

The separate `active04-tiled` run compared the actual specialized shader against the general shader on the same 913 tiled draws.
Median main-pass time was 246.22 ms with the general shader and 151.26 ms with specialization.
The specialized shader won all 24 pairs with a median paired saving of 90.31 ms.
Both live probes had 103 failed jobs.
Absolute times varied substantially between sessions, so compare only within each pair.
Trials that overlapped other headless browsers were discarded.
These timings exclude simulation, other passes and presentation.

## Native Metal replay

On macOS the [native example](../../web/draw/examples/metal.rs) sends the same camera packets and Rook shaders to wgpu's Metal backend without a browser.
It requires a Metal adapter with 4× MSAA and GPU pass timestamps.
It uses the same packet verifier as the geometry baker, stages the prelude, drains uploads and preloads the 84-frame window.
The three readbacks and twelve warmup frames are excluded from timings.
Use fresh names, run one process at a time and keep the GPU quiet.

```sh
export ROOK_BUILD_CONFIG="$PWD/web/rook-offline.toml"
lab=out/render-lab
REPLAY=1 HIERARCHY=1 TILED=1 bash web/graphics-check.sh "$PWD/$lab/web-control"
PASS_PROBE=intact SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw web-times web-control
cargo build --release --locked --manifest-path web/draw/Cargo.toml --target-dir web/host/target \
  --example metal --no-default-features --features rook-render/hierarchy-lab,rook-render/tiled-transparency-lab
for mode in native sets; do
  node web/render-lab/metal-run.mjs bananaengine-raw "$mode-times" "$mode"
  node web/render-lab/metal.mjs web-times "$mode-times"
done
```

The `sets` mode disables the native texture table.
The [comparison](../../web/render-lab/metal.mjs) checks the recording digest, content counters, camera positions, geometry, scales and the hash of each image before reporting differences.
The script measures the intact main pass.
It excludes simulation, display pacing, other GPU passes and presentation.

On the M4 Pro, `metal01-webtime` measured 136.90 ms median across 69 main passes.
The following native and separate-binding runs (`metal02`) measured 56.65 and 58.07 ms.
In reverse order, `metal03` measured 28.40 ms with separate bindings, 32.26 ms with native bindings and 160.76 ms in Chrome.
The variability rules out a stable multiplier.
The comparison changes both compiler and runtime, so it cannot assign the difference to a particular shader translation.
The recording still has 110 failed jobs.

In the second series the native binding modes matched each other exactly.
Against Chrome, 205, 265 and 169 of 1,039,360 pixels changed at views 0, 35 and 71 respectively.
Maximum channel differences were 2, 1 and 1 out of 255.
The comparison does not establish pixel equality across backends.

## Transparent material selection

A lit, resident file mesh with no material maps can use the short [mapless entry](../../engine/rook/crates/rook-render/src/shaders/parts.wgsl).
It keeps the base image, opacity, facing, PBR lighting and fog.
For mapped meshes that carry their own texture coordinates, the mesh UV entry uses those coordinates and retains the shared surface alpha and normal calculations.
The [selector](../../engine/rook/crates/rook-render/src/renderer/passes/transparent.rs) excludes terrain, surface patterns, on-top and unlit draws, neon and special effects.
Both paths keep the vertex interface, sorted draw order, blending, depth test and sampling precision.

For an isolated replay use the original hierarchy and tiled control, then add one specialization at a time.
The live probes switch only the selected fragment entry back to the general shader in alternate frames.

```sh
HIERARCHY=1 TILED=1 bash web/render-lab/private.sh settled tiled-only
HIERARCHY=1 TILED=1 MAPLESS=1 bash web/render-lab/private.sh control no-maps tiled-only
HIERARCHY=1 MESH_UV=1 MAPLESS=1 bash web/render-lab/private.sh control both-paths tiled-only
IMAGES=1 node web/render-lab/bench.mjs bananaengine-raw material-images tiled-only no-maps both-paths
bash web/graphics-check.sh "$PWD/out/render-lab/material-player/player"
export DRAW="$PWD/out/render-lab/material-player/player"
node web/render-lab/live-passes.mjs material-mapless mapless
node web/render-lab/live-passes.mjs material-uv uv
```

On the M4 Pro, the `metal03-pairs` and `metal05-uvpairs` tests alternated 24 pairs per pipeline in both orders after ten seconds of stable requests.
Both used 640 × 407 with 4× MSAA at spawn, with 103 failed requests.
The mapless test used the tiled renderer with the mapless feature added.
The UV test used the final player with both specializations.

| Selected transparent draws | Draws per frame | Median paired saving | Faster pairs |
| --- | ---: | ---: | ---: |
| Without material maps | 206 | 21.17 ms | 21/24 |
| Materials using mesh UVs | 181 | 6.23 ms | 18/24 |

The two tests had different baselines and the simulation continued to animate.
Do not add their savings or convert main-pass timing to gameplay FPS.

The `metal05-images` series compared the original tiled build, the final combined renderer and the original again.
Neither geometry, settings nor RGBA changed at any of the 72 checkpoints.
The earlier `metal04-images` series had competing browser activity and was discarded.
These comparisons use the settled lighting patch for deterministic image checks.

For timings use the ordinary lighting budget, with a single renderer per run.

```sh
REPLAY=1 HIERARCHY=1 MESH_UV=1 MAPLESS=1 bash web/graphics-check.sh "$PWD/out/render-lab/web-specialized"
PASS_PROBE=intact SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw optimized-times web-specialized
```

The `final-metal05-web` run measured a 32.31 ms median main pass and a 47.84 ms p95 over 69 samples.
Median time from packet consumption to queue completion was 43.10 ms.
The three checkpoint records matched both earlier browser controls (`metal01-webtime` and `metal03-webtime`), including camera positions, settings, triangle counts and RGBA.
The reverse control overlapped another headless browser and was discarded.
These are separate replay runs on an incomplete recording.
Even the optimized main pass alone exceeded a 16.67 ms frame budget.

To compare the new shaders across backends, build the Metal example with the default features.

```sh
ROOK_BUILD_CONFIG="$PWD/web/rook-offline.toml" cargo build --release --locked --manifest-path web/draw/Cargo.toml --target-dir web/host/target --example metal
node web/render-lab/metal-run.mjs bananaengine-raw optimized-native
node web/render-lab/metal.mjs optimized-times optimized-native
```

The final native replay (`metal07-final`) had a 25.63 ms median main pass and a 46.64 ms p95.
At the three checkpoints, 200, 260 and 169 pixels differed from `final-metal05-web` by at most 2, 1 and 1 channel levels respectively.
Two earlier native attempts overlapped headless browsers and were discarded.
The native runner now checks for competing headless browsers and records the executable digest.

## Full-resolution browser shaders

The web build also enables three [material and lighting experiments](bananaengine-transparency.md).
The sky shader clamps lookup coordinates before sampling and selects exterior light outside the volume.
The organic file-mesh path skips wedge projection.
The separate opaque pipeline excludes terrain work only for built-in shapes with a resident non-terrain mesh.
Imported shapes, shadow draws and terrain retain their existing paths.
All three use the same WebGPU shaders on Windows and macOS.

Use the [gameplay benchmark](benchmark.md) for actual frame delivery.
For a fixed-camera-path comparison, run the following from the repository root with fresh labels.

```sh
export HIERARCHY=1 MESH_UV=1 MAPLESS=1
bash web/render-lab/private.sh settled prior-images
bash web/render-lab/private.sh control prior-timing
export SKY_SAMPLING=1 ORGANIC_PROJECTION=1 OPAQUE_PART=1
bash web/render-lab/private.sh settled full-images
bash web/render-lab/private.sh control full-timing
IMAGES=1 node web/render-lab/bench.mjs bananaengine-raw full-comparison prior-images full-images
PASS_PROBE=intact node web/render-lab/bench.mjs bananaengine-raw prior-gpu prior-timing
PASS_PROBE=intact node web/render-lab/bench.mjs bananaengine-raw full-gpu full-timing
```

The first M4 Pro screen used the three changes in private copies before integrating the switches.
Both controls and the candidate matched over 72 views in `browse01-images`.
The integrated switches matched both controls again in `browse03-images`, including settings and geometry.
In `browse01-timing-metal05-web` and `browse01-timing-browse01-fast`, median main-pass time fell from 32.64 to 27.33 ms over 69 samples per renderer.
The p95 times were 54.13 and 49.28 ms.
These are single runs on a partial recording.
Other builds were running during the experiment.
The main pass alone still exceeded the 16.67 ms frame budget.

### Integrated player verification

In `browse05-pair-1` through `browse05-pair-4`, the old, new, new and old builds ran in separate Chrome sessions on the M4 Pro.
Each run collected 69 main-pass timings at 1280 x 812 with 4x MSAA.
All three timed checkpoints matched across all four runs.
The monitor detected no competing headless browsers.
Other processes were active on this shared machine.

| Renderer | Main pass median | Main pass p95 | Median packet to completion |
| --- | ---: | ---: | ---: |
| Previous | 32.70 ms | 63.24 ms | 43.50 ms |
| Updated | 26.48 ms | 38.60 ms | 37.70 ms |
| Updated | 26.87 ms | 39.98 ms | 38.30 ms |
| Previous | 31.65 ms | 48.17 ms | 43.20 ms |

The average of the two run medians fell by 17.1% for the main pass.
The recording lacked 110 of 3,165 asset jobs.
These diagnostics do not establish a complete-world gain or a Windows result.

The separate `clearview-browse05-walk-1` test used renderer `2d16ab7b5ed2bde7` at 1280 x 813 with 4x MSAA.
The camera moved 20.1 studs along Z.
Every render scale sample was 1.0 and every mesh detail scale sample was 0.7.
Gameplay averaged 14.07 FPS with 59.57 simulation steps per second and a 110.3 ms p95 frame gap.
Six of 202 gaps fit within 16.67 ms.
The scene had 178,923 parts, 1,970 meshes and 103 failed requests out of 3,215.

## Interactive detail in large worlds

The web player combines conservative camera occlusion with two lossy optimizations.
Ordinary play enables interactive rendering with or without a profile, place ID or add-on.
GPU tests, paced captures and opening bakes keep their controlled rendering path.
The two optimizations run in the main camera when interactive play is enabled, the world exceeds 10,000 entries and `sharp` is absent.
The original coverage test still runs with `sharp`.
The main camera's size cutoff also applies to candidate blockers, so an omitted block cannot hide geometry.

* The player tests a bounding sphere against a 1.5-pixel radius at its nearest view depth.
  The estimate uses physical output height with a 480-pixel minimum.
  For eligible meshes more than 400 studs from the nearest box point, a reduced index range can replace the authored geometry.
  It clusters existing vertices into six cells per axis and requires an estimated diagonal below 48 pixels and a diagonal-to-distance ratio below 0.1.
  This approximation can replace even a Precise mesh.
  The `proxyInstances` counter tracks these slots.
* Let $p = 2 \tan(\mathrm{fov}_y/2)/H$ for physical height $H$.
  The near material shader stays active within $\max(12,1/(32p))$ studs of the nearest point on the object's box.
  At 813 pixels and 70 degrees this is about 18 studs.
  A large floor can keep its detailed shading even if its center is far away.
  Objects beyond the threshold can keep their full geometry while using a cheaper material.
  The `distantInstances` counter includes those slots and can overlap `proxyInstances`.

Distant surfaces retain the color texture, opacity rules, sun, local lights, fog and filtered shadows.
The shader samples local light and sky visibility together and uses one hardware-filtered shadow comparison.
It approximates reflections from the local sky, drops the fine normal, metalness and roughness maps, and uses one texture placement.
Foliage can appear darker and changes can be visible when crossing a distance threshold.
Only consecutive slots with the same material choice share a draw.
Transparent meshes preserve sort order and world GUI boundaries.
Specialized transparent shaders can exit on zero opacity after taking derivatives.
Terrain, glass passes, water, overlays and viewport worlds keep their material pipelines.

### Reproduce the comparison

Run each command from the repository root with the offline recording and a quiet GPU.
Use fresh labels for each run.

```sh
export HIERARCHY=1 MESH_UV=1 MAPLESS=1 SKY_SAMPLING=1 ORGANIC_PROJECTION=1 OPAQUE_PART=1
bash web/graphics-check.sh "$PWD/out/render-lab/control-player"
DRAW="$PWD/out/render-lab/control-player" WALK=native node web/checks/loading/bench.mjs clearview control-native 1
WEB_DETAIL=1 bash web/graphics-check.sh "$PWD/out/render-lab/detail-player"
DRAW="$PWD/out/render-lab/detail-player" WALK=native node web/checks/loading/bench.mjs clearview detail-native 1
bash web/render-lab/private.sh settled control-settled
WEB_DETAIL=1 bash web/render-lab/private.sh settled detail-settled
SCREEN=1 SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw detail-images control-settled detail-settled
```

### Current-frame GPU occlusion

The optional `GPU_DRIVEN=1` build can use the same current-frame coverage pyramid with `HIERARCHY=1`.
The compute shader bounds each opaque candidate's screen rectangle, selects a mip that covers it with at most four texels and compares its nearest depth to the maximum blocker depth.
Uncertain projections and holes retain the draw.
The GPU trims indirect instance ranges without reading visibility back to the CPU.
The shadow and transparent passes bypass that test.

With distance proxies and the original materials the Clearview walk measured 21.7 FPS without the additional compute pass and 21.1 FPS with it.
All 72 settled RGBA hashes matched for that pair in `relief01-hiz-images`.
The extra pass stays opt-in.

### Clearview walk on Apple M4 Pro

The browser builds used the same offline input and the same moving route in Chrome.
All rendered at 1280 × 813 with 4× MSAA and every sampled render scale at 1.
The camera traveled about 20 studs along Z and the simulation ran at about 60 steps per second.
The walk had 103 failed asset jobs out of 3,215.
Frame gaps measure submissions, which can arrive in bursts.
The triangle and instance counts below come from the final renderer sample in each run.

| Full-resolution walk | FPS | Median gap | p95 gap | Main triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous, `relief01-base` | 16.55 | 61.0 ms | 83.3 ms | 14,229,435 | 2,586,495 |
| Geometry and upload changes, `relief01-proxy` | 21.72 | 46.3 ms | 66.6 ms | 2,237,976 | 431,915 |
| Initial shader build, `relief-play` | 51.94 | 16.0 ms | 43.0 ms | 2,237,790 | 431,915 |
| Installed, `relief-native` | 56.94 | 16.3 ms | 32.1 ms | 2,284,122 | 432,291 |

The initial shader build `0e8c6aa1d3ba2844` used 3,220 proxies and 12,862 instances with simplified materials in the final sample.
It rejected 675 instances through the coverage grid.
Of 750 frame gaps, 521 were at most 16.67 ms.
The installed build `baa9647b4a773a80` recorded 466 of 818 gaps at or below 16.67 ms and a maximum of 36.2 ms.
Its final sample used 3,221 proxies, 12,862 instances with simplified materials and 674 coverage rejections.
The remaining long gaps prevent a sustained 60 FPS claim.
The resolution controller changes below cannot explain the difference between the last two full-resolution walks, which forced scale 1.
The mesh LOD governor ranged from 0.70 to 0.85 on the first and stayed at 1 on the second.
Host load and scheduling can also vary between runs.

The separate settled replay `relief-play-pixels` compared frames 0, 35 and 71 with `browse03-img` at 1280 × 812.
Across the three frames 10.47% of pixels changed.
Mean absolute RGB error was 0.99 levels out of 255 and the largest single-channel change was 194.
The recording had 110 failed asset jobs out of 3,165.
These measurements cover this camera path and hardware only.
Windows Direct3D 12 and a complete asset set remain unverified.

Ordinary adaptive play with `0e8c6aa1d3ba2844` (`relief-adaptive`) averaged 60.02 FPS with a 32.6 ms p95 gap.
It rendered the scene at 761 × 483 inside the 1280 × 813 canvas throughout the sampled walk.
The UI stayed at canvas resolution.

### Adaptive resolution recovery

Fixed geometry work and shadows still take time at smaller scene sizes.
Assuming every millisecond scales with pixel count can keep the player at a low resolution indefinitely.
The large-world player now tries one step up after four consecutive 30-sample windows below 80% of the GPU frame budget.
Each boundary has a 60-window cooldown after a trial.
The original pixel-based prediction can still authorize a faster recovery when the view gets substantially cheaper.
One median above budget or two consecutive medians above 92% trigger a reduction.
Other modes keep the original thresholds.
The `nativeResolution` option still forces scale 1.

The installed build `baa9647b4a773a80` averaged 58.79 FPS at 905 × 575 in `relief-headroom`, with a 32.7 ms p95 gap.
That is 42% more scene pixels than the earlier adaptive walk with the same canvas size.
Of 844 intervals, 697 were within 16.67 ms.
The change affects resolution selection only.

```sh
WALK=adaptive node web/checks/loading/bench.mjs clearview detail-adaptive 1
WALK=native node web/checks/loading/bench.mjs clearview detail-full 1
```
