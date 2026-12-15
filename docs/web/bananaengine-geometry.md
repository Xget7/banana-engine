# BananaEngine geometry pipeline

The editor now displays BananaEngine.
Existing recordings, the private fixture, saved quests and command arguments retain the `clearview` identifier.

**Held for performance and incomplete content.**
The target is steady gameplay with no frame gap above 16.67 ms and unchanged authored appearance.
Experiments stay private pending the [render gate](../web-render-loop.md).
The measurements below use a real place with missing relay data.
They cannot establish release quality.
Use the [live player measurements](bananaengine-gameplay.md) to check frame pacing and locate GPU and CPU bottlenecks.

## CPU visibility and shadow receivers

The browser build uses the same WebAssembly and WebGPU code on Windows and macOS.
The M4 Pro ran the tests below.
Windows adapter performance remains unverified.

```mermaid
%%{init: {"theme":"base","themeVariables":{"primaryColor":"#ffffff","primaryTextColor":"#000000","primaryBorderColor":"#000000","lineColor":"#000000"}}}%%
flowchart LR
    Mesh[Source mesh] --> Weld[Local vertex table] --> Buffer[GPU mesh]
    Update[Object change] --> Slot[Bounds and shadow flag]
    Slot --> Camera[Camera view]
    Slot --> Sun[Sun view]
    Sun --> Cast[Can shadow a nearby surface]
    Cast --> Depth[Shadow map]
    Buffer --> Depth
    Buffer --> Color[Main pass]
    Camera --> Color
    Depth --> Color
```

The [draw counters](../../engine/rook/crates/rook-render/src/renderer/draws/runs.rs) count submitted triangles, including repeated instances and triangles the GPU later clips.
In one instrumented spawn frame, 698,543 of 11,547,593 shadow triangles belonged to objects whose nearest bounding box point was over 3,571.43 studs away.
None survived an individual sun view and casting check.
The previous test let an entire group of 16 slots through when its combined box touched the shadow map.

The [CPU pass](../../engine/rook/crates/rook-render/src/batch/prepared.rs) stores each object's box and casting flag when its slot changes.
The camera and shadow map refine those groups independently and submit adjacent survivors together.
The [lighting shader](../../engine/rook/crates/rook-render/src/shaders/lighting.wgsl) fades shadows out by 300 studs from the eye.
Imagine sliding a sphere of that radius from the eye toward the sun.
A tower behind the camera can intersect that volume and shadow the road in front.
A tower far to the side cannot.
The test accounts for motion, the receiver normal offset and shadow filtering.
When shadow caching is enabled, the camera-dependent test is skipped so moving the eye cannot invalidate a reused map.

On the incomplete BananaEngine recording, both control runs and the CPU variant matched every pixel at 72 camera positions with 1280 × 812 resolution, 4× MSAA and unit detail.
The average submitted triangle counts were as follows.

| Pass | Original | CPU visibility |
| --- | ---: | ---: |
| Main | 20,535,510 | 12,105,221 |
| Shadow | 10,341,575 | 290,981 |

The combined private player uses the existing sky, organic, UV and opaque shader experiments, tiled materials and trimmed uploads.
The optional local table merges identical vertex records and leaves triangle order intact.
The [visibility runner](../../web/render-lab/visibility/run.sh) caches the vertex and index tables under a digest of the recording manifest and baker sources.
Only matching meshes use them.
The live simulation, physics and shared renderer stay in place.

### Distance trial

The [two-level baker](../../web/mesh_lod/simplify.rs) targets 50% and 20% of the original triangles.
It preserves authored levels, locked boundaries and error limits.
Of 1,970 mesh uploads, 434 already contained levels.
The baker added 219 levels across 116 meshes.
Another 313 eligible meshes failed the reduction or error checks, and 1,030 uploads had face or color data that this simplifier cannot preserve.
The [distance selector](../../engine/rook/crates/rook-render/src/renderer/draws/detail.rs) already uses 250 and 500 studs at 70° with hysteresis and respects Precise.

The distance variant also tests a projected radius below 1.5 pixels in the main camera.
It uses camera depth, vertical field of view and output height, with a 480-pixel floor for small previews.
Terrain, shadow casters in the depth pass and on-top graphics retain their existing rules.
The same variant enables the 32-stud grid, instanced draws and a [CPU depth pyramid](../../engine/rook/crates/rook-render/src/batch/occlusion.rs) built from opaque block interiors.
It does not rasterize terrain into the pyramid.
The sun still uses one map.
Extra cascades would require separate depth draws and a new image comparison.

### M4 Pro replay on December 15

The combined player and both controls matched all 72 image hashes and settings in a separate run.
The 1.5-pixel variant changed every image and averaged 5,684,291 main triangles.
At the final view, WebGPU main calls fell from 3,796 to 1,666, with 5,522 instance rejections from the depth pyramid.
Rejections measure objects skipped, not the number of pixels shaded more than once.

| Single throughput run | Frames/s | Median CPU submission | Final GPU window |
| --- | ---: | ---: | ---: |
| Original | 7.11 | 4.70 ms | 158.86 ms |
| Combined | 12.64 | 5.50 ms | 80.22 ms |
| Combined with distance trial | 13.05 | 8.30 ms | 92.01 ms |

These are offscreen draws with two submissions in flight and a settled lighting budget.
No competing browser was detected.
They exclude simulation and presentation.
The last GPU window varies across runs and cannot establish a sustained 50% improvement.
No variant reached 2.5 million main triangles or 1.5 ms CPU submission.

In a separate timed replay with a fence per frame, the median frame took 133.2 ms for the original, 68.7 ms at 1.5 pixels and 69.8 ms at 2 pixels.
At frames 0, 35 and 71 respectively, 369, 397 and 373 pixels changed at 1.5 pixels versus 494, 470 and 487 at 2 pixels.
The highest channel delta was 151 at 1.5 pixels and 209 at 2 pixels.
Neither threshold has passed a perceptual review.

### Distant proxies and gameplay lighting

The private [proxy builder](../../engine/rook/crates/rook-render/src/mesh/proxy.rs) clusters each eligible imported mesh or union in a 6 × 6 × 6 grid on the CPU at upload.
It appends one reduced index range to the GPU allocation, sharing existing vertices and material bindings.
At more than 400 studs from the nearest box point, a mesh whose diagonal is under a tenth of that distance can use the proxy.
This includes Precise meshes in the experiment.
A building made of separate parts still has separate draws.
The trial can change silhouettes, normals and texture seams.
Terrain and the shadow map keep their original mesh levels.

The [visibility cache](../../engine/rook/crates/rook-render/src/batch/prepared/selection.rs) reuses ranges for an unchanged camera or sun pass.
A change to bounds or shadow casting invalidates the batch.
Transparent slots below the projected radius cutoff leave the sort before drawing.
The scene still simulates and processes changed objects on every frame.

```mermaid
flowchart LR
    A[CPU mesh upload] --> B[Original and proxy indices]
    C[Camera and bounds] --> D[Visible ranges]
    D --> E[Choose mesh detail]
    B --> E
    E --> F[WebGPU main pass]
    G[Sun and nearby receivers] --> H[Shadow map]
    H --> F
    F --> I[Full size UI]
```

The proxy trial with a 1.5-pixel cutoff averaged 1,778,248 main triangles and peaked at 2,272,069 over 72 recorded views.
At spawn it drew 2,328,060 main and 425,553 shadow triangles at 23.08 FPS.
In the last 120 frames, building draws took a median 1.2 ms and recording the frame took 2.4 ms.
The earlier 7.7 ms reading included the rest of recording.

With fixed 1280 × 812 replay inputs, two diagnostic runs of 69 timed frames isolated the shading cost.
Median main-pass GPU time was 46.33 ms on the proxy control and 18.74 ms on the first diffuse trial.
Median shadow-map time was 0.13 ms in each.
The first diffuse trial also requested the high-performance WebGPU adapter.
Both used 4× MSAA and the same 1.5-pixel cutoff.
The three image checkpoints matched triangle counts and changed 792,472, 772,788 and 797,668 pixels.
The simpler material loses normal-map detail, reflections on ordinary surfaces and randomized tiling.
Shadows have harder edges.

The [gameplay shader](../../web/render-lab/visibility/diffuse.patch) shares a voxel lookup for local lights and sky visibility, uses one filtered shadow comparison and retains diffuse textures, decals, transparency, glass and fog.
The fast build uses a 2-pixel radius cutoff, 8× anisotropic filtering and 4× MSAA.
It requests the high-performance WebGPU adapter at initialization.
The browser chooses the device.

The fast build averaged 1,691,280 main triangles with a peak of 2,173,082 across the same 72 views.
All views changed relative to the proxy control.
Direct and indirect commands gave the same image at each view.
Direct commands did not establish a gameplay advantage, so the player keeps the original command path.

#### Focused walk on the M4 Pro

The browser can deliver completion callbacks after the GPU has finished.
The private player allows three pending callbacks when the GPU timing window is below 16.67 ms.
It uses two when timings are unavailable or the GPU exceeds the budget.
This can increase input latency.
Callback durations include the queue and browser scheduling.

The final focused walk moved 20.02 studs along the camera's Z axis in headless Chrome.
It used the installed simulation, a 1280 × 813 canvas, a 640 × 407 scene, unit LOD scale and 4× MSAA.
Clearview ended with 178,830 parts, 1,970 meshes, 1,899 lights and 150 failed content jobs.
The player counted 862 frame intervals after warmup at 60.00 FPS and 60.07 simulation steps per second.
The median gap was 13.9 ms and p95 was 32.5 ms.
Only 636 intervals met 16.67 ms.
The median callback delay was 26.9 ms.
These timings describe browser submissions, without a measurement of input to display latency.

| Last 120 frames | Median | p95 |
| --- | ---: | ---: |
| CPU draw preparation | 1.9 ms | 2.0 ms |
| Full CPU recording including draw preparation | 4.3 ms | 4.5 ms |

The final GPU timing window was 13.89 ms.
Main triangles peaked at 2,281,429 in the last 120 frames.
The last frame drew 432,475 shadow triangles.
An earlier walk with two callbacks averaged 59.38 FPS and 19.1 ms p95.
A separate spawn test with two callbacks measured 46.92 FPS.
The host scheduler changed between trials, so these measurements do not isolate the effect of queue depth.
The result needs repetitions on a stable host, Windows testing and a complete scene before promotion.

### Full-resolution distance detail

The [full-resolution players](../../web/render-lab/visibility/README.md#full-resolution) keep the scene at canvas resolution with 4× MSAA.
They disable the time-based reductions in render scale and mesh detail.
Both still use authored mesh levels, the local geometry cache and the 1.5-pixel radius cutoff.
The original player remains available.

The proxy experiment now estimates a mesh's size in pixels from its box diagonal, distance to the nearest box point and camera projection.
A proxy requires fewer than 48 estimated pixels across the diagonal in addition to the 400-stud and angular limits.
This rule applies to new builds using `distance-proxy-lab`.
A narrow field of view or a taller canvas can bring back a more detailed mesh.

The [quality shader](../../web/render-lab/visibility/horizon.patch) uses the same projection to estimate how many studs one screen pixel covers.
It keeps the original color maps, tiling, roughness, metalness, reflections, local lighting and fog.
On ordinary surfaces it fades normal maps into the mesh normal between 0.25 and 0.45 studs per pixel.
At 70° vertical field of view and 813 pixels tall that is about 145 to 261 studs of view depth.
Terrain keeps its normal maps.
Glass still uses its geometric normal.
The shadow filter contracts from nine comparisons to one hardware-filtered comparison between 0.27 and 0.41 studs per pixel, using radial distance.
The shadow map still fades out by 300 studs.
The specialized transparent shaders skip lighting for zero opacity.

```mermaid
flowchart LR
    A[View angle and height] --> B[Studs per pixel]
    B --> C{Small and distant?}
    C -->|Yes| D[Mesh proxy]
    C -->|No| E[Authored mesh levels]
    D --> F[Full-resolution shading]
    E --> F
    B --> G[Normal detail and shadow filter]
    G --> F
```

#### Clearview image checks on the M4 Pro

Three settled frames at 1280 × 812 compared each player against the original renderer on the same recording.
All used 4× MSAA, unit render scale and unit detail.
The diffuse build also used the earlier proxy limits and a 2-pixel cutoff.
It is a comparison with the previous performance experiment, so the differences include geometry.

| Build | Changed pixels across frames 0, 35 and 71 | Mean absolute RGB error out of 255 | Peak channel change |
| --- | ---: | ---: | ---: |
| Native, original shading | 0.70% | 0.134 | 194 |
| Quality, distance shading | 1.61% | 0.138 | 194 |
| Fast, diffuse shading | 75.80% | 12.495 | 240 |

The lower halves of the three native frames matched the original exactly.
In the quality frames five pixels out of 1,559,040 in those rows changed by one level each.
That crop includes the nearby characters and pavement in the middle view.
It does not establish equality at every foreground surface.
Differences remain around distant trees and rooflines.

A separate replay compared native, quality and a second native control over all 72 camera positions.
The two controls matched every frame.
Distance shading changed all 72 frames while preserving geometry counts.
The main pass averaged 1,876,168 triangles and peaked at 2,410,705 in that replay.

Both focused walks ran at 1280 × 813 with 4× MSAA and both scales at 1.
The native walk averaged 14.75 FPS with a 110.2 ms p95 frame gap.
The quality walk averaged 18.39 FPS with an 82.3 ms p95 gap.
These are single runs at different times on a shared machine.
The quality walk moved 21.09 studs on the Z axis with 59.85 simulation steps per second.
Draw preparation took 2.0 ms at the median over the final 120 frames and main geometry peaked at 2,495,454 triangles in that window.
The last frame drew 429,577 shadow triangles.
The separate 69-frame GPU replay measured a median 50.14 ms main pass and 0.13 ms shadow map.
The main pass includes sampling shadows.
Clearview still had 152 failed content jobs.
The private trial remains below 60 FPS and has no Windows measurement.

### Temporal reconstruction and still cameras

The [private temporal trial](../../web/render-lab/visibility/temporal.patch) changes the projection by 0.16 scene pixels on each axis, cycling through four offsets.
It uses the original projection for visibility, the shadow map and camera controls.
The final color pass reads the current depth and uses both cameras to find the previous position of a stationary surface.
Two full-resolution RGBA16F textures alternate between reading the last frame and storing this one.
The alpha channel stores reverse depth.
The two textures together use 16 bytes per output pixel, about 16 MiB at 1280 × 813.

The shader rejects history off screen or at incompatible depth, limits prior colors to the current neighborhood and reduces their weight when colors disagree.
It resets history on resize, render-scale changes, camera cuts and long frame gaps.
The recorded history excludes screen UI, highlights, bloom and the display transform.
The approach follows the [reprojection principles in GPUOpen's temporal upscaling guide](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/).
Rook has no per-object motion vectors in this trial.
Moving characters, particles and translucent surfaces can leave trails.

The [still-camera controller](../../web/draw/src/rest.rs) uses half width and height during movement.
After 0.5 seconds of stable camera time, the next frame draws at full canvas size.
Turning, zooming or walking resets the interval.
The simulation and scene animation keep running.
This restores resolution while retaining the fast materials and mesh settings.

```mermaid
flowchart LR
    A{Still for 0.5 s?} -->|Yes| B[Native scene]
    A -->|No| C[Half-size scene and depth]
    C --> D[Reproject and limit history]
    D --> E[Full-size scene]
    E --> D
    E --> F[Display transform]
    B --> F
    F --> G[Full-size UI]
```

#### Clearview reconstruction on M4 Pro

The [reproduction scripts](../../web/render-lab/visibility/README.md#temporal-reconstruction-and-still-cameras) use the same fast materials, prepared meshes, 4× MSAA and output dimensions for each replay.
The 1280 × 812 reference isolates resolution and reconstruction from the earlier lighting tradeoffs.
Each candidate draws 640 × 406 into the same canvas.
The camera and main and shadow triangle counts matched at frames 0, 35 and 71.

| Filter | Mean absolute RGB error out of 255 | Edge error |
| --- | ---: | ---: |
| Existing spatial filter | 2.854 | 32.365 |
| Edge-aware spatial filter | 2.775 | 31.556 |
| First temporal trial | 2.879 | 33.661 |
| Revised temporal trial | 2.715 | 32.190 |

Edge error measures how much the brightness step between neighboring pixels differs from the native view, for steps of at least 16 in the reference.
The first temporal trial used a quarter-pixel offset and interpolated the current frame without sharpening.
The revised trial reduces that offset and sharpens before blending.
It reduced average color error by 4.9% relative to the original filter.
The spatial candidate gave the closest edge gradients.
Three checkpoints cannot establish freedom from shimmer or trails.

In one focused Clearview walk per build, the edge-aware filter drew 42.5 FPS and the revised temporal filter drew 40.0 FPS.
Simulation ran at 60 Hz in both.
Both passed the stop, restart and stop check at 1280 × 813, 640 × 407 and 1280 × 813.
From the last sampled moving frame to the next full-size sample took about 650 ms and 629 ms respectively.
Both runs reported 109 failed content jobs.
These are partial-scene results on macOS, with Windows and sustained 60 FPS still unverified.

### Distant geometry at rest

The [private temporal player](../../web/render-lab/visibility/refine.patch) now has a second, optional step for distance detail.
The camera position, orientation and field of view must all stay within the original movement tolerances.
A slow pan eventually leaves the initial tolerance and resets both timers.

```mermaid
stateDiagram-v2
    [*] --> Moving
    Moving --> Native : Stable for 0.5 s
    Native --> Refined : Stable for 1 s total
    Native --> Moving : Walk, pan or zoom
    Refined --> Moving : Walk, pan or zoom
    Moving : Temporal reconstruction
    Native : Full canvas resolution
    Refined : Full canvas and finer geometry
```

[Temporal reconstruction](https://dev.epicgames.com/documentation/unreal-engine/temporal-super-resolution-in-unreal-engine) reuses detail from earlier samples.
A mesh omitted from every frame has no samples to reuse.
[Cesium's camera and screen error controls](https://cesium.com/learn/cesiumjs/ref-doc/Cesium3DTileset.html#foveatedTimeDelay) illustrate another option, delaying detail until camera motion stops.
Here the geometry is already available locally, so the renderer changes which instances and mesh ranges it draws.

The camera pass uses three times the output height for visibility calculations only.
At 813 pixels high, the minimum projected radius falls from 2 pixels to about 0.67 pixels.
Beyond 400 studs, the maximum projected diagonal for a proxy falls from 48 to 16 pixels, subject to the angular limit.
Opaque parts, decals and transparent parts use the new visibility threshold together.
This preserves the shadow bounds, authored mesh levels, fast materials and full-size UI.

#### Clearview measurements

[Reproduce the comparison](../../web/render-lab/visibility/README.md#distant-geometry-at-rest) at frames 0, 35 and 71.
The [reference](../../web/render-lab/visibility/reference.patch) disables the small-object cutoff and distant mesh proxies.
All three replays use 1280 × 812 with 4× MSAA.
The camera and shadow triangle counts matched at each checkpoint.

| Still view | Mean main triangles | Mean pixels differing from reference | Mean absolute RGB error out of 255 |
| --- | ---: | ---: | ---: |
| Native resolution alone | 1,847,625 | 7,279 | 0.1372 |
| Native with distance detail | 3,564,477 | 1,004 | 0.0183 |
| Reference | 13,329,376 | 0 | 0 |

Refining distance reduced mean absolute color error by 86.7% against that reference.
This measures the effect of visibility and proxies under the fast lighting model.
It cannot establish original material fidelity or eliminate trails during motion.

The focused M4 Pro walk averaged 56.6 FPS at 640 × 407 with the UI at 1280 × 813.
After releasing movement, the check sampled the native scene at about 0.58 seconds and finer geometry at 1.10 seconds.
At the same camera position the main pass grew from 2,404,962 to 4,226,278 triangles.
A separate stationary run averaged 42.1 FPS at 1280 × 813 with refinement active.
Simulation ran at 60 Hz in both.
Each run had 109 failed asset jobs and Windows remains untested.

The player redraws the extra geometry every frame.
A possible next experiment is to cache distant opaque color and depth at a fixed camera and depth-test moving objects against them.
Changes in camera, lighting, shadowing, geometry or materials must invalidate affected pixels.
Animated foliage, particles and transparency still need live updates.

### Reproduction

Run the [scripts](../../web/render-lab/visibility/README.md) from the repository root.
Use a fresh label for each build.
The default tape is `bananaengine-raw` under `out/render-lab`.
The command below builds the control, CPU, material and distance variants, checks images and runs throughput in both orders.

```bash
bash web/render-lab/visibility/run.sh all trial-01
```

To reuse the builds or read saved measurements, select a step.

```bash
bash web/render-lab/visibility/run.sh report trial-01
bash web/render-lab/visibility/run.sh play trial-01
bash web/render-lab/visibility/run.sh play-distance trial-01
```

## Offline geometry

Roblox documents [instance streaming](https://create.roblox.com/docs/workspace/streaming) and [SLIM](https://create.roblox.com/docs/workspace/streaming/slim).
Its [SLIM announcement](https://devforum.roblox.com/t/client-beta-introducing-scalable-lightweight-interactive-models-slim/4034709) describes removing internal geometry and generating multiple composite mesh and texture levels in the cloud.
BananaEngine currently prepares individual meshes locally.
Collision geometry remains unchanged.
The current pipeline has no whole-building proxy meshes.
[World Partition](https://dev.epicgames.com/documentation/unreal-engine/world-partition-in-unreal-engine) describes a similar split between spatial streaming and distant proxy geometry in Unreal Engine.

Use fresh paths in Bash from the repository root after the [web setup](setup.md).
Capture each place once with the worker's runtime simplifier disabled.
The recording contains private geometry and only covers encountered assets.
Repeat the capture after changing assets or expanding the camera route.

```bash
mkdir -p out/banana
OFFLINE_GEOMETRY=1 bash web/build.sh out/banana/authored
export SIM="$PWD/out/banana/authored"
RELAY_CACHE="$PWD/out/relay-cache" node web/render-lab/record.mjs clearview authored
bash web/lod-bake/build.sh out/render-lab/authored out/banana/prepared
DRAW="$PWD/out/banana/prepared/draw" RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview prepared
unset SIM
```

The [baker](../../web/lod-bake/main.rs) verifies gzip sizes, decompressed sizes and SHA-256 hashes before decoding packet arrays.
It emits two private tables compiled into the selected renderer.
No HTTP fetch or simplification runs on the render loop.
The renderer indexes each table by possible input lengths before checking full fingerprints.
It validates remaps and converts matching uploads.
A malformed matching entry emits a warning and leaves the incoming mesh intact so later scene changes in the same packet can still apply.
A malformed table file fails initialization.
Rebake level tables generated before the v2 fingerprint.
The v2 key prevents older, more permissive levels from matching.
Missing entries keep the original geometry, and changed attributes cannot accidentally match by asset ID.
The ordinary worker keeps its existing budget unless built with `OFFLINE_GEOMETRY=1`.
Use that switch on both capture and gameplay so the bake sees the original geometry.

- The level table appends index ranges to eligible meshes that have no authored levels.
  It locks open borders and weights normals and UVs.
  Require a reduction of at least 10% per level.
  The fixed error limits of 0.005, 0.015 and 0.035 correspond to 250, 500 and 2,000 studs at the reference FOV.
  Stop at the first failed reduction and check the error reported by meshoptimizer.
  Retrying at a looser error would silently move coarse geometry closer to the player.
  The highest allowed error remains exclusive to Performance.
  The renderer still respects [RenderFidelity](https://create.roblox.com/docs/reference/engine/enums/RenderFidelity) and Precise always uses level zero.
- The vertex table shares bit-identical position, normal and UV records.
  It preserves triangle order, winding, unreferenced bounds points, level ranges and hard edges.
  Normals derived from a face stay separate.
  Both paths exclude terrain and face or color metadata they cannot preserve.

For a vertex-only draw build that preserves authored levels, use the raw simulation from above and run the following after the bake.

```bash
ROOK_WELDED_MESHES="$PWD/out/banana/prepared/vertices.msgpack" bash web/graphics-check.sh out/banana/exact
```

For an isolated experiment use the CLI with `<recording> <new-file>` for levels or `--weld <recording> <new-file>` for vertex reuse.
Set `ROOK_BAKED_LODS` or `ROOK_WELDED_MESHES` to the absolute file path when building.
Run `cargo test --offline --locked --release --manifest-path web/lod-bake/Cargo.toml` to exercise the validators.

## Spatial work

`CHUNKS=1` enables the [32-stud grid](../../engine/rook/crates/rook-render/src/batch/spatial.rs) shared across opaque batches.
The camera and sun classify cells independently, refining edge and oversized entries against their own bounds.
The renderer preserves instance order and limits extra draws by splitting only across at least 16 hidden slots.
The test sweep kept all visible instances in order and reduced submitted slots from 9,520 to 6,793 across 20 synthetic views.

`SPATIAL_LOADING=1 bash web/build.sh out/banana/stream` changes when the [scene loader](../../engine/rook/crates/rook-scene/src/content/spatial.rs) first requests distant anchored MeshPart files.
It groups eligible references into 256-stud cells and considers the camera, sun, lighting volume and nearby parts.
Shared consumers, moved parts and explicit loads can request files immediately.
A missing or stale view, unknown dimensions or exhausted cell budget falls back to ordinary loads.
A synchronous drain requests every remaining file.
The loader retains loaded files and all gameplay objects.
It does not evict loaded regions.
Teleports can expose a cold mesh, and an asset larger than its authored bounds can arrive late.

The saved camera placed 4,025 asset and cell pairs into 448 cells.
109 of 1,970 distinct mesh requests could wait, and a full drain requested all 1,970.
This is a view-specific request count, not a byte saving.
Reproduce with `WORLD="$PWD/../../fixtures/clearview.rbxl" cargo test --offline -p rook-scene --features spatial-loading-lab --lib saved_view_geometry_demand -- --ignored --nocapture` from `engine/rook`.

## Command reuse

`BUNDLES=1` records direct indexed draws into [WebGPU render bundles](https://developer.mozilla.org/en-US/docs/Web/API/GPURenderBundle).
The prefix ends before a GUI cut, transparency or stencil changes.
Only matching draw arguments, pipelines, images, buffers and global bindings can reuse a bundle from the preceding pass of that kind.
Contents of an existing uniform or instance buffer may change.
The indirect visibility path takes precedence if both modes are on.
Bundles retain each indexed draw and can save CPU recording work only when the same ranges survive.
The initial moving-camera run reused 18,652 of 108,515 eligible main draws over 72 frames.
Re-encoding the rest consumed the expected savings.

## Transparent shaders

`COMPACT_TRANSPARENCY=1` selects a paired vertex and fragment interface for the same mapless file draws as `MAPLESS=1`.
The compact variant declares 18 interpolated components across 6 locations in place of 42 across 15.
Actual compiler elimination is adapter dependent.
The experiment keeps texture sampling, fog, lighting, blending and draw order.

## Measurements

Measured on December 14, 2026 with an M4 Pro on Metal and a GeForce RTX 2060 on Vulkan, driver 595.99.02.
The original private recording includes 127 failed requests.
Each timed tab used the same 12 warmup frames, 69 measured frames and 3 image checkpoints at 1280 × 812, 4× MSAA, unit render scale and unit LOD scale.
Each timing below is the median of a tab's per-frame wall times in milliseconds with a GPU completion wait after each frame.
Commas separate repeated tabs.
These values measure serialized latency.
The independent two-frame test and the player have different scheduling.

| Experiment | M4 Pro | RTX 2060 |
| --- | ---: | ---: |
| Visibility, direct draws and mapless control | 64.6, 66.8 | 42.1, 48.1 |
| Spatial visibility | 63.4 | 46.4, 43.5 |
| Cached bundles | 65.7 | 47.1, 55.7 |
| Compact transparent interface | 64.7 | 42.3, 49.3 |
| All three | 67.6 | 57.5, 41.4 |
| Additional levels alone | 64.9 | 48.1 |
| All three plus additional levels | 64.5 | 49.7 |

The RTX compact-interface series had separate controls of 42.0 and 44.0 ms.
The RTX level tests had controls of 47.5 and 47.7 ms.
The main and sun counts at the final checkpoint went from 11,696,598 and 2,480,838 to 11,262,234 and 1,969,096 with spatial visibility.
The main pass required 24 more direct draws.
The overhead of finding and submitting the smaller ranges matters.
Changing the vertex interface alone had no repeatable advantage.
On both adapters the settled controls, compact interface, extra levels, three-way and four-way candidates matched all 72 RGBA checksums within each series.
These comparisons let lighting finish before capture and are separate from timed runs.

The initial offline prototype retried a missed first level with a larger tolerance.
Timing trials with supplemental levels used that prototype unless marked v2.
With the original recording its level table increased multilevel meshes from 538 to 647.
It changed zero main or shadow triangle counts in all 72 frames.
The newly covered visible instances used Precise.
The 1,030 union uploads with additional face or color data were excluded.
A fresh capture with the worker simplifier disabled had 1,143 packets and 110 failed requests.
Of 1,970 uploaded meshes, 434 already had levels.
The initial bake added 498 levels across 213 meshes.
The corrected v2 bake added 309 across 116, with 97 previously eligible meshes now left at authored detail.
Those 116 meshes contain 181,555 full-detail triangles and 51,515 at their coarsest levels, before multiplying by instances or applying eligibility, distance and visibility.
This is a capacity estimate only.

### Fresh geometry check

The M4 Pro repeated the settled image test on the new recording from the unmodified asset stream.
The original renderer submitted 22,919,525 main and 10,651,397 shadow triangles in the final frame.
Visibility, spatial cells, mapless shading and exact vertex reuse reduced those counts to 11,359,106 and 1,860,640.
Both candidates matched both controls on all 72 frames, with and without supplemental levels.
The main and shadow counts also matched each other on every frame between the two candidates.
The visible savings on this route came from visibility changes.
The additional levels made no difference to submitted triangles here.
The v2 repeat raised the number of multilevel meshes from 434 to 550.
It matched the two unchanged controls on all 72 frame hashes, both with and without the sampling unroll.
The early-alpha and combined sampling trials also matched every control image.
All four optimized arms had the same final main and shadow triangle counts.
This test covers the recorded camera path and cannot exclude differences from approximation elsewhere.

### Follow-up experiments

Smaller command blocks raised the M4 Pro final checkpoint reuse from 221 to 742 out of 1,532 eligible main draws.
Their tab took 67.4 ms median and 132.6 ms p95.
The additional recording boundaries were not a win.
The initial replay builds reported one call for executing the bundle list.
The final counter counts every indexed command inside it, and reports hits and misses separately.

The exact vertex table reduced 1,369,876 vertices to 590,915 across 388 unique meshes.
The per-corner comparison covered 2,892,618 indexed vertices including generated levels.
The table produced identical settled pixels on both GPUs over 72 frames.
On the M4 Pro the controls took 63.3 and 66.2 ms.
Welding took 61.7 and 62.4 ms, or 62.3 ms with spatial visibility.
On RTX the controls took 48.0 and 42.6 ms and welding took 48.4 and 49.2 ms.
These short comparisons do not support switching on vertex reuse for every device.

### Throughput versus playback

`THROUGHPUT=1` submits every recorded packet with at most two unfinished frames and times the full window including its final drain.
It runs without readbacks between frames or a display refresh limit.
It measures renderer capacity with already prepared input.
The time spent delivering the final completion callback counts against this rate.
It does not count distinct screen presentations or run simulation, so an average above 60 cannot satisfy the minimum gameplay target.

| Test | M4 Pro frames/s | RTX 2060 frames/s |
| --- | ---: | ---: |
| Initial control | 16.7, 15.1 | 62.8 |
| Spatial visibility | 17.5 | 59.3 |
| Reuse, compact interface, spatial visibility and supplemental levels | 19.4 | Untested |
| Follow-up controls | Untested | 60.6, 63.9 |
| Exact vertex reuse | Untested | 61.5 |
| Exact vertex reuse with spatial visibility | Untested | 61.2 |

The RTX combination of bundles, spatial visibility and compact transparency reached 56.2 frames/s.
The RTX welding run had 53.4 ms p95 time from beginning an individual draw to its completion callback.
The 60 FPS minimum remains unverified even on the faster replay device.

### Reproduce the comparison

Use the original private recording with SHA-256 manifest prefix `554ef6eaaafa`.
Run the following from the project root with fresh labels and a single active benchmark.
The sequence compares independent flags and a combination.
Use the same build flags on a `settled` copy for image comparisons.
This diagnostic waits for lighting to finish and must stay out of the timing series.

```bash
mkdir -p out/banana
tape=out/render-lab/clearview
baker=(cargo run --offline --release --locked --manifest-path web/lod-bake/Cargo.toml --)
"${baker[@]}" "$tape" out/banana/levels.msgpack
"${baker[@]}" --weld "$tape" out/banana/vertices.msgpack
levels=$PWD/out/banana/levels.msgpack
vertices=$PWD/out/banana/vertices.msgpack
export HIERARCHY=1 MAPLESS=1
lab=web/render-lab/private.sh
bash "$lab" direct reference
CHUNKS=1 bash "$lab" control cells reference
BUNDLES=1 bash "$lab" control bundles reference
BUNDLES=1 bash "$lab" shorter short-blocks reference
COMPACT_TRANSPARENCY=1 bash "$lab" control compact reference
ROOK_BAKED_LODS="$levels" bash "$lab" control lod reference
ROOK_WELDED_MESHES="$vertices" bash "$lab" control weld reference
CHUNKS=1 BUNDLES=1 COMPACT_TRANSPARENCY=1 ROOK_BAKED_LODS="$levels" bash "$lab" control together reference
bench=web/render-lab/bench.mjs
SCREEN=1 node "$bench" clearview screen reference cells bundles short-blocks compact lod together reference
SCREEN=1 node "$bench" clearview reuse reference weld weld reference
THROUGHPUT=1 node "$bench" clearview capacity reference weld cells together reference
bash "$lab" settled steady reference
ROOK_WELDED_MESHES="$vertices" bash "$lab" control welded-steady steady
IMAGES=1 node "$bench" clearview colors steady welded-steady
unset HIERARCHY MAPLESS
```

The private reports are under `out/render-lab/be-{mac,nv}-*.json`.
No timed tab reported a competing browser or network read.
Each of these is a diagnostic and remains separate from deployment approval.
