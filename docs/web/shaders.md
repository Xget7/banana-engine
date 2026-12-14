# Cross-adapter shader experiments

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

Three investigations covered geometry reuse, depth and image layers, and ordinary transparency.
The starting points were [AMD's vertex reuse analysis](https://gpuopen.com/learn/mesh_shaders/mesh_shaders-from_vertex_shader_to_mesh_shader/), [NVIDIA's shader performance guidance](https://developer.nvidia.com/blog/advanced-api-performance-shaders/) and the [WebGPU blend equations](https://www.w3.org/TR/webgpu/#blending).
An offline inspection found one 4,879-triangle mesh with 14,637 vertex IDs and 5,593 distinct attribute tuples.
Another found over 1,500 translucent instances with a base image and no material maps in three material families alone.
Skipping transparent work in a diagnostic capture was a useful cost bound.
No geometry or texture was removed from the candidate.

The experimental shader retains the base texture, alpha multiplication, two-sided lighting, PBR, fog and frame conversion.
It skips material-map and pattern work for eligible lit file meshes.
Only a fragment with exactly zero resulting alpha can exit before lighting.
That pipeline uses source-over blending and never writes depth.
Terrain, image layers, surface patterns, mapped meshes, unlit adornments, on-top items and special materials use their existing paths.
The feature does not change triangle selection, render scale or MSAA.

## Repeating the experiments

Run from the repository root with fresh output names and private recordings as described in [the replay guide](../web-render-loop.md).
Use the same sealed binaries on each machine.
Compare pixels to a control from the same adapter.
The screen command accepts any ordered list of builds and produces a diagnostic report only.

```sh
bash web/render-lab/private.sh control standard
MAPLESS=1 bash web/render-lab/private.sh control specialized standard
SCREEN=1 node web/render-lab/bench.mjs clearview trial1 standard specialized specialized standard
SCREEN=1 node web/render-lab/bench.mjs small trial2 standard specialized specialized standard
bash web/render-lab/private.sh frustum bounds standard
MAPLESS=1 bash web/render-lab/private.sh frustum both standard
SCREEN=1 node web/render-lab/bench.mjs clearview trial3 standard bounds specialized both standard
```

Replace `frustum` with `decal` in both private builds to measure the change from discard to zero output on clipped image layers.
The same setup accepts `direct` for the direct indexed fallback.
The normal six-pair test is unchanged.
A quick screen cannot approve a renderer.

## Isolated and combined screens

Each row is one fresh browser tab on an M4 Pro.
The two screens used one BananaEngine recording with 127 failed jobs.
A tab measures 69 frames plus three untimed images at 1280 by 812, full LOD, full render scale and four samples.
All images matched their respective screen's first control exactly.
Use the two controls in each screen to see timing drift.
Numbers in the two right columns are wall times in milliseconds, including the submission and queue wait.

| Screen | Variant | Median | p95 |
| --- | --- | ---: | ---: |
| 1 | Initial control | 102.7 | 153.1 |
| 1 | Specialized shader | 78.2 | 132.7 |
| 1 | Clipped decal return | 101.2 | 170.8 |
| 1 | Exact vertex reuse | 125.6 | 204.9 |
| 1 | Specialized shader and zero-alpha exit | 76.7 | 104.1 |
| 1 | Transparent layer zero-alpha exit | 119.2 | 207.2 |
| 1 | Depth-only glass and water | 117.2 | 193.3 |
| 1 | Closing control | 113.7 | 189.8 |
| 2 | Initial control | 130.3 | 232.2 |
| 2 | Specialized shader and zero-alpha exit | 82.8 | 118.2 |
| 2 | Late zero-alpha exit alone | 124.8 | 193.8 |
| 2 | Specialized shader and exit with decal return | 73.6 | 115.9 |
| 2 | Tighter frustum alone | 123.0 | 198.4 |
| 2 | Specialized shader and exit with tighter frustum | 70.6 | 153.3 |
| 2 | Skip fully faded shadow taps | 108.3 | 197.9 |
| 2 | Specialized shader and exit with shadow skip | 93.8 | 167.3 |
| 2 | Specialized shader | 84.0 | 154.6 |
| 2 | Closing control | 113.8 | 244.6 |

The frustum combination had the lowest median and a worse p95 than the specialized shader and exit alone.
The decal and shadow combinations each had only one sample here.
Only the specialized shader with the exit went into the opt-in renderer, with an additional check for terrain file meshes.

## Matched builds on two GPUs

The same control (`e3e77392e5`) and candidate (`746b51c443`) ran in forward then reverse order on each adapter.
Each pair of values below lists individual tab medians in run order within that build.
Compare builds within a row, since the host CPU, OS, browser and graphics backend differ across rows.

| Adapter and backend | Control ms | Candidate ms | Control p95 ms | Candidate p95 ms |
| --- | --- | --- | --- | --- |
| Apple M4 Pro, Metal | 104.7, 104.0 | 78.3, 77.6 | 152.3, 168.7 | 135.5, 121.8 |
| GeForce RTX 2060, Linux Vulkan | 50.1, 49.0 | 52.5, 54.4 | 62.3, 59.3 | 65.4, 61.5 |

The four Mac BananaEngine runs matched at every checkpoint.
In the small scene, both builds produced the same two frame-71 hashes, separated by 31 pixels with at most one channel level of difference.
The small recording had two failed jobs.
The Linux runner's earlier attempt lost its WebGPU device during another renderer stress test.
The repeat used the runner lock after the stress test ended.
A private diagnostic copy ignored four previously idle browser parent processes only for the start wait, retaining the process monitor.
The outer warm-up control flagged competition and was excluded.
None of the four matched runs flagged competition.
The first RTX pair matched all three images, but the reverse pair differed at frame 71.
Both controls also differed at frame 71.
No release gate was relaxed.
Keep the default shader and use [the gameplay benchmark](benchmark.md) for other machines.

## Follow-up measurements

Another RTX screen used the initial prototype builds.
The first and last controls took 54.2 and 55.3 ms.
The prototype shader with zero-alpha exit took 48.6 ms.
Frustum refinement alone took 54.8 ms and together with the shader took 49.8 ms.
The combination with the decal change took 54.0 ms.
These one-off prototype timings differed from the guarded build's matched comparison.
The separate direct indexed experiment took 48.9 ms against its own 53.8 ms control with three matching images.
That single 9.1% reduction falls short of the 10% threshold and has no paired replication here.
The two outer control images differed at frame 35, so the screen cannot establish image stability.

A new five-tab small-world screen on the Mac gave identical images in all five tabs and medians between 8.0 and 8.1 ms for both builds.
Normal BananaEngine gameplay used the existing offline simulation, a 1280 by 813 canvas and the adaptive player.
Every run ended at 0.5 render scale with 178,830 parts, 1,970 meshes and 146 failed jobs.
The probe measures submitted frames and includes scheduling delay in the queue callback.

| Order | Build | FPS | Simulation steps/s | Frame gap p95 ms | Median callback ms |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | Control | 5.53 | 51.6 | 237.7 | 337.8 |
| 2 | Experimental | 6.53 | 54.1 | 220.9 | 293.1 |
| 3 | Experimental | 7.64 | 56.7 | 201.8 | 234.0 |
| 4 | Control | 8.06 | 57.5 | 154.9 | 224.2 |

The second gameplay pair reversed the first result.
The fixed replay improvement on the Mac did not reliably translate into a gameplay improvement.
Neither Intel nor AMD graphics hardware nor a Windows browser was measured here.
