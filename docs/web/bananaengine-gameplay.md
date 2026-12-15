# BananaEngine gameplay performance

**Held on both devices, December 14, 2026.**
The frame budget for 60 FPS is 16.67 ms.
Missing assets and long frame gaps prevent promotion.
Keep the experiments private until the [release gate](../web-render-loop.md) and live checks pass.
The [geometry guide](bananaengine-geometry.md) covers the offline pipeline, controls and fixed-input measurements.

See [tiled transparency on the M4 Pro](bananaengine-transparency.md) for the subsequent shader and upload trials.

## Gameplay on both backends

The follow-up runs use the same fixture and an isolated relay cache of asset payloads and unsigned lookup records.
They exclude account data and use no remote requests during play.
The local controls were rerun with that cache.
The player recorded position each frame and sampled the adaptive scales every 30 drawn frames.
Both hosts held position near (321.45, 429.98, 2511.45) with a 0.50 scene scale and 0.70 LOD scale at the last sample.
The camera position alone does not capture orientation.
The M4 Pro ran Chrome 158 over Metal at 1280 × 813.
The Ryzen 5 2600 and RTX 2060 ran Chrome 159 over Vulkan at 1280 × 900.
Compare trials within one host because the canvas size, CPU and browser differ.
Each row represents one run, so treat small differences as inconclusive.

The exact build uses authored levels with exact vertex reuse, spatial visibility, hierarchical occlusion and mapless specialization.
The sampling trial adds constant texture sample indices.
The [player](../../web/play.js) can ask for the next due simulation batch while drawing the current packet.
It preserves packet order, the current frame's step number and the single outstanding simulation request.
Use `QUERY='play&overlap=off'` for the serial control and `QUERY='play&overlap=on'` for overlap.
Live play enables overlap by default.
Paced scenarios opt in so that scripted input timing stays repeatable.

### After request activity settled

Run `QUERY='play&overlap=off' STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview reference-quiet` for a fresh control.
Repeat with `QUERY='play&overlap=on'`, a fresh label and identical simulation and renderer binaries.
The [observer](../../web/checks/loading/steady.mjs) waits for the first ready-frame queue completion and ten seconds without pending or new requests.
Every packet can restart the clock, including a staged update that never reaches the canvas.
Collect the next fourteen seconds of draws after that warmup.
The benchmark fails if it cannot find this window within four minutes of readiness.
Zero pending requests can still mean assets failed.
Use the report's `end.failed` count for this comparison.
The warning in the player shows the count at readiness, before late requests can fail.
The frame rate counts draws, and the budget column counts draw intervals of at most 16.67 ms.
Neither metric measures physical display scan-out.

| Host and trial | Drawn FPS | p95 gap (ms) | Within budget | Steps/s | CPU draw median (ms) | GPU window (ms) | Missing / requested |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M4 Pro installed | 7.86 | 172.1 | 0 / 111 | 56.7 | 5.6 | 116.52 | 150 / 3,186 |
| M4 Pro sampling and overlap | 11.46 | 122.9 | 0 / 160 | 59.9 | 8.0 | 83.69 | 150 / 3,186 |
| RTX 2060 installed | 13.57 | 81.0 | 0 / 189 | 52.2 | 25.4 | 19.54 | 150 / 3,186 |
| RTX 2060 sampling and overlap | 28.29 | 56.3 | 0 / 399 | 60.0 | 17.6 | 12.34 | 150 / 3,186 |

All four runs loaded 178,815 parts and 1,954 meshes from the same fixture.
On the M4 Pro the combined build drew 13.87 million main triangles at the last sample, down from 27.82 million.
It ran almost 60 simulation steps per second while every measured draw interval missed the budget.
On the RTX 2060 the last GPU window fit the budget while CPU drawing alone took more than 16.67 ms at the median.
The installed RTX run took 49.8 ms per four simulation steps and 3.9 ms per packet at the median over its final 240-frame report.
The combined run took 25.0 ms per two steps and 3.8 ms per packet.
The worker processed smaller batches at a similar cost per step and could overlap the previous draw.
Even an instantaneous GPU would leave simulation, packet preparation and browser draw encoding to address.
These trials held the camera still, and the adaptive scales were already at their lower bounds.
They cannot certify native-resolution visuals, motion or input latency.

### Early gameplay during streaming

The default benchmark starts two seconds after the queue completes the first ready frame.
Requests continued after that point.
The first RTX overlap run went from 2,959 requests at readiness to 3,139 at the end, and only 3 of 226 intervals met the budget.
These measurements capture the streaming period and cannot establish sustained gameplay performance.

| Host and trial | Drawn FPS | p95 gap (ms) | Steps/s | CPU draw median (ms) | GPU window (ms) | Missing / requested |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| M4 Pro installed | 8.22 | 162.9 | 57.9 | 5.6 | 119.93 | 150 / 3,186 |
| M4 Pro exact | 9.62 | 147.3 | 58.5 | 8.0 | 94.63 | 150 / 3,186 |
| M4 Pro sampling | 11.36 | 126.3 | 59.2 | 7.9 | 91.88 | 150 / 3,186 |
| M4 Pro sampling and overlap | 11.83 | 120.0 | 59.7 | 7.9 | 80.35 | 150 / 3,186 |
| RTX 2060 installed | 12.50 | 89.8 | 49.8 | 22.1 | 21.01 | 114 / 3,135 |
| RTX 2060 exact | 10.43 | 128.6 | 41.7 | 31.3 | 22.05 | 94 / 3,014 |
| RTX 2060 sampling | 11.35 | 97.5 | 45.4 | 31.9 | 26.44 | 125 / 3,141 |
| RTX 2060 sampling and overlap | 16.17 | 108.2 | 53.9 | 21.1 | 14.45 | 124 / 3,139 |

On the Ryzen 5 2600 and RTX 2060 the installed build spent 51.6 ms on four simulation steps and 6.6 ms producing the packet at the median in its last 240-frame performance report.
The renderer's own 14-second measurement reported a 22.1 ms median CPU draw.
Its 81.5 ms median gap occurred with zero previous draw callbacks outstanding at the median.
The CPU can therefore limit this machine even when its GPU finishes much earlier.
The GPU itself still exceeded 16.67 ms in the last completed window.
At the last sample the exact build submitted 5.59 million main triangles compared with 21.78 million installed, yet took more CPU time and delivered fewer frames per second.
A policy selected by triangle count or GPU name alone would miss this regression.

## Simulation and loading

The simulation [worker](../../web/worker.js) starts bounded reads of common local textures, meshes and sounds while the browser compiles the game.
Four readers share a 10 MiB and 96-file limit.
The normal filesystem path handles misses, failed requests and size mismatches.
Set `prefetch=off` to measure lazy reads alone.

In a new simulation build, ordinary play uses [decoder workers](../../web/decode-pool.js) when CPU and memory allow.
Set `workers=off` for synchronous decoding.
When the pool fills, the loader retains the resolved file and retries.
Each loader holds at most 16 such jobs including work in flight.
A failed or unavailable worker, an unsupported input, an oversized transfer or an explicit synchronous wait uses the local decoder.
A [material recipe](../../engine/rook/crates/rook-content/src/materials/recipe.rs) keeps the original packing and mip rules for both paths.
A [model](../../web/decoder/model.rs) crosses as typed instances with its references and script sources intact.
Legacy XML upgrades stay local.
For [streaming audio](../../engine/rook/crates/rook-content/src/decode/audio/prepared.rs) only the initial samples travel back, and the mixer keeps the original compressed bytes.

The simulation gives all loader polls in a batch 3 ms together, including any catch-up steps and the following scene snapshot.
This is a cooperative limit checked between jobs.
One large copy, a synchronous fallback or applying the resulting changes to the game can still exceed it.
Set `budget=off` to compare the previous 4 ms per poll.
Use `window.rookLoad` for pending and failed counts, resolver time, decode time, prefetched reads and pool activity.

With `prepare=on`, before starting play the same workers also decode eligible local packages and verified [world pack](../web-world-packs.md) assets.
Use an absolute `WORLD_PACKS` directory previously populated for that world to include its CDN assets.
Preparation has a 350 ms startup allowance and stores up to 32 MiB of inputs and results, or 8 MiB on low-memory devices.
A result can be consumed once, only for the matching codec and byte-identical input.
This mode stays opt-in because the preparation delay can exceed the savings during play.

```sh
export SIM="$PWD/out/cpu-test"
bash web/build.sh "$SIM"
SIM="$SIM" node --test web/tests/*.test.mjs web/render-lab/*.test.mjs
cargo test --locked --manifest-path web/host/Cargo.toml --features formats --test model
cargo test --locked --manifest-path engine/rook/Cargo.toml -p rook-content --lib
(cd web && env -u ROBLOX_OPEN_CLOUD_API_KEY -u VIDEO JOBS=4 node check.mjs)
```

On December 15 the 300-step Linux loading test on the small world made 223 requests and reported 51 unavailable in each of the trials below.
Times are cumulative on the simulation worker, and FPS covers the meter's sampling window.
Each row is a single diagnostic run on the Ryzen 5 2600 and RTX 2060.
The same capture can contain several simulation steps per packet.

| Change | Resolve (ms) | Decode (ms) | FPS | Last request step |
| --- | ---: | ---: | ---: | ---: |
| Installed control | 900 | 1,020 | 33.3 | 156 |
| Workers with per-poll allowance | 947 | 419 | 36.0 | 161 |
| Workers with shared allowance | 902 | 414 | 37.6 | 225 |
| Add material workers | 514 | 442 | 41.5 | 200 |
| Also overlap drawing | 508 | 442 | 44.9 | 196 |

The last request still missed the Linux test's step 140 deadline.
Increasing the shared allowance to 6 or 8 ms did not reliably resolve this.
The M4 Pro passed all 27 browser checks with the private simulation and installed renderer on the small world.
It loaded by step 85 at 53 FPS and measured 60 FPS once settled.

## M4 Pro experiments

The M4 Pro ran the actual player in a disposable Chrome tab with the editor add-on, simulation and the local relay cache.
`RENDER_PROBE=1` samples draws after initial loading.
All tabs used the existing adaptive renderer at its observed 0.50 scene scale on a 1280 × 813 canvas with four samples per pixel.
The live player also runs the simulation, streams assets, advances the editor and presents to the canvas.
The first three non-streaming trials and the installed repeat ended with 146 unavailable requests out of 3,215.
The later prepared builds and shader trials had 150 unavailable requests out of 3,215.
The region-loading test ended with 143 out of 3,066.
These are degraded worlds and the camera and asset arrivals can vary between runs.

| Build | Drawn FPS | p95 gap (ms) | Simulation steps/s | Meshes |
| --- | ---: | ---: | ---: | ---: |
| Installed before | 7.75 | 201.4 | 58.1 | 1,970 |
| Direct visibility, cells and compact shader | 7.16 | 208.2 | 56.8 | 1,970 |
| Offline levels and vertex reuse with hierarchy, cells and mapless shader | 8.73 | 168.5 | 57.1 | 1,970 |
| Deferred regional loading alone | 7.06 | 217.9 | 56.6 | 1,839 |
| Installed repeat | 7.71 | 183.1 | 56.4 | 1,970 |
| Prepared repeat with single-copy tables | 9.22 | 148.0 | 59.2 | 1,970 |
| Same flags, exact vertex reuse with original levels | 9.51 | 142.9 | 59.2 | 1,970 |
| Exact vertex reuse plus the mapless primitive experiment | 7.99 | 199.0 | 57.6 | 1,970 |
| Unrolled sampling | 11.29 | 118.7 | 59.1 | 1,970 |
| Early exit for zero base alpha | 9.09 | 147.7 | 58.5 | 1,970 |
| Unrolled sampling repeat | 10.97 | 132.3 | 59.0 | 1,970 |
| Unrolled sampling with early exit | 10.74 | 118.0 | 59.8 | 1,970 |
| Closing control with exact reuse and authored levels | 9.30 | 150.1 | 58.4 | 1,970 |
| Strict v2 levels, exact reuse and unrolled sampling | 10.13 | 150.4 | 58.9 | 1,970 |
| Skip fully faded shadow samples | 9.91 | 137.2 | 59.4 | 1,970 |
| Skip faded samples with unrolling and early exit | 10.78 | 135.4 | 59.1 | 1,970 |

At the last sampled frame the installed repeat drew 27,842,715 main and 11,646,076 shadow triangles.
The first prepared build drew 13,939,391 main and 2,046,612 shadow triangles.
It submitted less geometry and still reported a 106.56 ms GPU median, with an 8.1 ms median CPU draw time over the run.
The [render governor](../../engine/rook/crates/rook-render/src/renderer/render_scale.rs) reports the upper median of the last completed window of 30 valid GPU timings.
It omits values of 250 ms or more.
A callback includes queue delay and browser scheduling.
It is not an isolated GPU pass duration.
The lower triangle count did not produce a proportional change in latency.
The offline tables, culling and shader changes were combined in this run.
It does not isolate the effect of the bake.
The loader deferred the first request for some regions, but fewer resident files alone did not improve frame pacing.

For the prepared arm use the [offline geometry build](bananaengine-geometry.md#offline-geometry) with `HIERARCHY=1 MAPLESS=1 CHUNKS=1` on the baker script.
The initial renderer embedded two copies of the tables.
Moving data loading out of the async initializer reduced the same build from 14,727,828 to 9,248,347 bytes.
A byte search verified that each table occurs once.
The prepared repeat kept the median CPU draw interval at 8.1 ms and reported 110.95 ms for the last complete GPU window.
The smallest of 128 observed frame gaps was 73.8 ms.
All 79 gaps above 100 ms started with an outstanding completion callback.
With only authored levels and exact vertex reuse the shortest gap was 62.5 ms and the last GPU median was 100.93 ms.
Across the two final prepared builds, none of 260 frame gaps met the 16.67 ms budget.
The small difference between these arms cannot establish an LOD speedup or regression.
The simulation ran near 60 steps/s.
Reducing CPU draw counts alone would leave the much larger GPU interval on this Mac.
The RTX replay has appreciable CPU submission overhead and different queue behavior.
Compare the two installed runs with `RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview reference`.
The private reports are under `out/load-lab/clearview-be-*-1.json`.

## Live GPU passes

The [live pass probe](../../web/render-lab/live-passes.mjs) measures the spawn camera in a disposable tab.
Build the [authored simulation and the vertex-only renderer](bananaengine-geometry.md#offline-geometry) with `HIERARCHY=1 MAPLESS=1 CHUNKS=1` on the draw build.
Use a fresh report name under `out/render-lab` for each run.

```bash
export SIM="$PWD/out/banana/authored" DRAW="$PWD/out/banana/exact"
node web/render-lab/live-passes.mjs spawn-timing split
node web/render-lab/live-passes.mjs spawn-ceiling omit
unset SIM DRAW
```

After three seconds of settled play, the first command alternates 20 intact frames with 20 frames split at pipeline changes.
It stores individual durations, overlapping spans and draw counts.
The main pass on the M4 Pro took a median 101.45 ms in the first run and 127.53 ms in the repeat.
Shadow depth took 0.66 ms and the light volume took 0.79 ms.
The work preceding transparency took 13.89 and 14.29 ms in the two split runs.
Water and glass took 3.60 and 3.83 ms.
The next two spans overlap on this GPU.
Do not add them or attribute the whole final interval to the GUI.

The second command **deliberately changes the image**.
It alternates the order of eight trials across eight rounds, suppressing a different family of draws each time.
Retaining opaque depth is critical because it hides fragments of more distant objects.
Omitting ordinary transparent draws left a median 22.22 ms of main-pass work compared with 128.71 ms intact in the first trial.
A repeat with the checked-in tool measured 23.00 ms after omitting 1,666 draws, compared with 128.39 ms intact.
Even that deliberately incomplete frame missed the budget.

In a separate instrumented tab, 1,116 of 1,666 ordinary transparent commands began with a tiled material.
Classifying each command by its first instance and suppressing that class alone changed the main-pass median from 156.01 to 29.56 ms.
Omitting every ordinary transparent command in that tab brought it to 22.61 ms.
Suppressing individual draws changes geometry and fragment work together.
In a second classification test, the intact median was 112.76 ms.
Skipping regular transparent commands with 1,280 triangles per instance gave 62.59 ms, and skipping those with 576 triangles gave 81.53 ms.
These counts can overlap between assets and do not identify a particular mesh.
The measured savings cannot be added.

The fixture's repeated grass mesh has 1,280 triangles and the bush has 576.
The grass texture has 191,599 of 262,144 texels at alpha 2/255, with no zeros.
After instance opacity of 0.15 the contribution is about 0.00118 per layer.
Fifty identical layers over the same pixel can accumulate roughly 5.7% opacity.
Dropping them could visibly change the scene.
The bush texture has 465,885 zero-alpha texels out of 1,048,576 at full resolution.
Filtering and mipmaps can reduce the number of zero-alpha samples in play.
Neither these assets nor their counts select code paths in the renderer.

The `primitives` patch only extends mapless specialization to eligible untextured primitives.
It preserved 72 of 72 settled image hashes against repeated controls and had a worse live result.
Neither omitting objects nor the primitive shader experiment is enabled in the player.

### Isolating material sampling

The last shader trials use the exact reuse build with authored levels as their control.
The [taps experiment](../../web/render-lab/experiments/taps.patch) replaces dynamic array indexing with three guarded constant indices.
It keeps the same texture coordinates, filtering, gradients, weights and addition order.
It targets compiler overhead in both opaque and transparent material samples.
The [early experiment](../../web/render-lab/experiments/early.patch) exits after evaluating derivatives when a zero base texture alpha cannot affect source-over blending.
The combined version has no clear advantage over unrolling alone.
The [faded experiment](../../web/render-lab/experiments/faded.patch) returns full sunlight when the shadow mix already has zero weight on the sampled value.
This skips up to nine filtered comparisons per fully faded fragment.
The last GPU windows were 93.91 ms for the shadow change alone and 95.49 ms with unrolling and early exit.
Both versions matched the repeated control's settled RGBA hashes at all 72 recorded views.
The v2 level table, unrolled sampling, early exit and both shader changes together also matched all 72 hashes in separate comparisons.
The geometry counts differed from the replay control, and these views cover only the recorded route.
The initial unroll runs and their closing control predated the size filter on sidecar lookups.
A fresh v2 build with the unroll, size filter and both tables drew 10.13 FPS with a 150.4 ms p95 gap and a final GPU window of 82.77 ms.
Neither unrolled trial produced even one frame gap at or below 16.67 ms in 311 measured intervals.

The [packed channel trial](../../web/render-lab/experiments/packed.patch) reuses the green and red channels of one filtered read when roughness and metalness share an image.
The [built-in part materials](../../engine/rook/crates/rook-scene/src/look/materials.rs) and [terrain](../../engine/rook/crates/rook-scene/src/terrain/materials.rs) already bind a combined texture.
When binding arrays are available, compare the two actual slots.
For individual bind groups, encode equality of the two image identifiers in the otherwise unused slot fields.
Different maps retain both reads.
Filtering, gradients and the order of accumulation are unchanged.
On the M4 Pro the unrolled sampling control, packed version and closing control matched at all 72 views, including geometry counts.
With the worker overlap patch and a quiet content window, this trial reached 11.04 FPS between controls at 11.46 and 11.55 FPS.
Its 126.1 ms p95 fell between the controls at 122.9 and 131.8 ms.
None of its 155 intervals or the closing control's 163 intervals met the budget.
The final GPU windows were 83.69, 84.28 and 85.59 ms in run order.
There is no demonstrated speedup from sharing these samples.

To repeat the private experiment, build the authored simulation and exact vertex table first.
The initial patched build produces a sealed replay renderer.
Rebuild from its source without the replay flag for gameplay.

```bash
export SIM="$PWD/out/banana/authored" ROOK_WELDED_MESHES="$PWD/out/banana/prepared/vertices.msgpack"
export HIERARCHY=1 MAPLESS=1 CHUNKS=1
bash web/render-lab/private.sh control original
bash web/render-lab/private.sh taps unrolled original
bash web/render-lab/private.sh early transparent original
bash web/render-lab/private.sh early both unrolled
bash web/render-lab/private.sh faded shadow original
bash web/render-lab/private.sh faded combined both
bash web/render-lab/private.sh packed shared unrolled
for arm in original unrolled transparent both shadow combined shared; do
  DRAW="$PWD/out/banana/live-$arm"
  bash "out/render-lab/$arm/source/web/graphics-check.sh" "$DRAW"
  DRAW="$DRAW" RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview "trial-$arm"
done
unset SIM DRAW ROOK_WELDED_MESHES HIERARCHY MAPLESS CHUNKS
```
