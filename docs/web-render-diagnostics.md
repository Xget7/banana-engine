# Clearview and full web suite measurements

Local measurements on the M4 Pro on 2026-12-14.
All generated worlds, builds, logs and reports stay in ignored `out/render-lab`, except for the live probe in `out/load-lab`.
Run from the repository root with new labels.
Keep one browser experiment running at a time.
Leave the ordinary server and the installed renderer and simulation intact.

## Full suite

`suite.mjs` runs both existing tiers of `web/check.mjs` in a private snapshot.
It uses the existing JOBS scheduler for the 23 correctness cases, including both input variants of jump, the car place and both car model formats.
The four tests sound, look, perf and load always run one at a time after correctness.
No scripted input, frame count, audio interval, assertion, screenshot or browser profile is reused.
Each run keeps both logs and the screenshots.
JOBS normally prints just the first line of each worker.
A Node diagnostics channel listener in the parent also saves each worker's complete stdout and status, including the existing known script errors.
The wrapper checks the 23 worker reports against the printed results.
The comparison also verifies the multiset of known script errors across both tiers.
A missing worker, missing car model format or nonzero worker exit fails the suite.
Use Node 26.13.0 as measured here.
The listener requires the child_process channel.
The stricter report rejects a missing test, skip, duplicate, wrong tier, nonzero exit, wrong tally or competing browser.
It still runs the timed tier if correctness fails.
Keep the local car assets, packages and warm relay available.
Fixture links and relay cache are shared.
Each case gets the original network policy, including the user lookup.
The wrapper removes the Open Cloud key.

```sh
node web/render-lab/suite.mjs serial1 1
node web/render-lab/suite.mjs parallel1 4 serial1
node web/render-lab/suite.mjs parallel2 4 serial1
node web/render-lab/suite-report.mjs serial1 parallel1 parallel2
```

The comparison checks executable inputs byte for byte, compares screenshot names and reconstructs both verdicts from the logs.
The wrapper verifies the copied source digest against the saved reference and hashes the shared default place, car and model inputs before and after each run.
It never trusts a prior pass as evidence that the current run passed.
Check reporter sensitivity with `node --test web/render-lab/suite.test.mjs`.
It runs the actual check script in a disposable directory, both with one worker and with four.
The car place is absent and the second round removes the increment of the offline relay miss counter.
All upstream responses in this test come from the repository's local stand-in.
The first run on this host already had a warm OS and relay cache.
Totals include snapshot preparation, waiting for idle, child startup, both tiers and the verdict.
A suite timing never includes a skipped fixture as a success.

`serial-a1` is the serial reference.
Two preliminary parallel timings are excluded.
`parallel-b1` saw an external browser during the timed tier and used a slightly different source snapshot.
`parallel-b4` saw one during correctness.
Both reported all 27 cases passing.
Subsequent overlap reports preserve the sampling times and process IDs without recording command lines.
The serial reference predates automatic browser monitoring and per-fixture hashing.
It used the same local fixture paths, whose modification times predate all trials.
The harness cannot prove there was no other activity during that reference.
The parallel runs use a byte-verified copy of its snapshot (`a14bda4685805e88`).
These numbers apply to that copy, prior to subsequent shared changes to the CLI and test environment.

| Full run in seconds | Snapshot | Correctness | Timed | Idle checks and bookkeeping | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| serial-a1, one worker | 0.121 | 235.530 | 43.545 | 0.001 | 279.196 |
| parallel-b3, first valid four-worker run | 0.093 | 72.752 | 43.437 | 0.062 | 116.344 |
| parallel-b5, repeat | 0.097 | 71.642 | 43.279 | 0.060 | 115.078 |

Use four correctness workers in the lab by default.
The full run was 58.3% and 58.8% shorter on this machine.
The scheduler overlaps independent waits in the correctness cases.
Most of the remaining time is still actual game playback.
The normal shared runner's defaults are unchanged.
These are two repeats against one warm serial reference.
Cold-machine behavior and a distribution of serial timings remain unmeasured.

`node web/render-lab/suite-report.mjs serial-a1 parallel-b3 parallel-b5` produced `out/render-lab/suite-verified.json`.
The 78 runnable inputs matched, each run passed the same 27 cases with no skips, and each retained 29 screenshot names and the same 32 known script diagnostics.
The screenshot comparison checks presence, leaving image assertions to the original tests.
All three runs played 119,200 audio frames and passed the 600-step look test.
All 249 mutated verdicts were rejected, covering removal, failure and skip for every case and both partial model inputs for each log.
The live negative control in `suite.test.mjs` also classified both missing car cases as skipped and caught the broken replay counter with one and four workers.
The timings cover the entire browser suite, independently of the render comparison and Node regression tests.
No replay preflight or abbreviated comparison contributes to the suite speedup.

## Content diagnosis

```sh
bash web/render-lab/private.sh failures jobs1
export TRACE_FAILURES=1 SIM="$PWD/out/render-lab/jobs1"
node web/render-lab/record.mjs small trace-small1
node web/render-lab/record.mjs clearview trace-city1
unset TRACE_FAILURES SIM
```

The private loader emits a marker at the same point it increments FAILED, once per coalesced job.
The key is BLAKE3 over the debug representation of the reference and requested type, comparable within the same source version.
The trace labels resolution versus decode, requested type, Rook failure kind and whether the error explicitly says the request missed the offline replay cache.
It never copies raw error messages or URLs.
The recorder checks the marker count against the cumulative loader count on every packet.
A missing marker or invalid field stops capture.
The frame in the manifest is the first packet reporting completion.
Several jobs may refer to one key.
HTTP requests and dependent instances have different cardinality.

The original captures retain only counters.
New recordings `jobs-small-2` and `jobs-clearview-2` used the same world files, offline relay and private simulation `898cd95d841e6033`.
They are separate generations.
Clearview again requested 3165 jobs, with 124 failures across 108 distinct keys.
The old recording had 127 failures.
No attribution of the three-job difference is possible from the old counters.
Both small keys recur in the city, including the audio twice.

| Recorded cause | Clearview jobs | Small jobs | Evidence |
| --- | ---: | ---: | --- |
| Offline cache miss | 54 | 0 | 52 Texture(0), 2 Image |
| Forbidden | 53 | 0 | 28 Audio, 22 Texture(0), 2 Mesh, 1 Model |
| Not found | 5 | 2 | 4 Audio and 1 Image in the city, 1 each in small |
| Invalid during decode | 12 | 0 | 11 Mesh, 1 Texture(0) |

Resolve cache gaps separately from access restrictions.
Retain an authorized local sample for each decoder failure before changing the codec.
A complete relay alone cannot establish a clean scene.
No failed job is waived.

## Replay and resource probes

```sh
PASS_PROBE=intact node web/render-lab/bench.mjs clearview intact1 locked
PASS_PROBE=split node web/render-lab/bench.mjs clearview split1 locked
PASS_PROBE=detail node web/render-lab/bench.mjs clearview detail1 locked
RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview queue1 1
```

The intact probe attaches WebGPU timestamp writes to the existing shadow and parts passes.
It leaves Rook's own frame clock in place and resolves its queries after the frame fence.
Invalid or indistinguishable timestamps become null.
Query readback and mapping happen outside each wall sample.
The probe counts actual WebGPU calls by pipeline.
The serialized replay records synchronous submission and fence wait for the same 69 indices, excluding the three inspected frames.
Submission can include driver waits.
GPU pass spans can overlap.
Neither timestamps nor fences measure scan-out.

Transparency shares the main render pass with the sky, opaque geometry, decals, effects and world GUI.
The split probe ends the first pass at the first water, glass, transparent, additive or on-top pipeline.
It stores all MSAA samples, depth and stencil, restores bindings and dynamic offsets and continues with load operations.
This adds tile stores and reloads.
The detail probe requires water or glass followed by transparent draws.
It splits again if it sees ribbons or particles.
If neither appears, it records the final MSAA resolve by itself.
The buckets include any GUI interleaved between those calls.
A missing required transition fails the diagnostic.
Compare checkpoints with an intact run.
No instrumented result can advance through the gate.

In `pass-c1` and `split-c1`, all three checkpoints matched `solo1` exactly.
The intact shadow median was 3.01 ms and the main median was 109.38 ms (p95 230.03 ms).
In the split run shadows measured 3.01 ms, the portion before transparency measured 26.21 ms (p95 28.64 ms) and the remainder measured 80.87 ms (p95 183.11 ms).
Summing independent medians cannot establish the split overhead.
At index 70 the browser dispatched 996 shadow and 4878 main indexed indirect calls.
Rook records runs in its call count.
WebGPU expands these to individual calls.
The number of glass draws alone did not track the longest frames.

The first detail probe stopped when a frame had no effects pipeline.
After adding the resolve-only path, `detail-quiet2` matched all three intact checkpoints.
For 69 frames, shadow, before transparency, glass and water, and transparent geometry with interleaved world GUI spanned 3.01, 26.02, 7.80 and 101.45 ms at the median, and 3.15, 27.20, 10.55 and 177.54 ms at p95.
The 37 frames with effects had a final span of 67.57 ms at the median and the other 32 had a resolve-only span of 125.37 ms.
The latter can include outstanding work from previous passes.
It cannot be interpreted as a 125 ms cost of MSAA resolve.
The harness now keeps each pass start and end relative to the first valid timestamp.
`detail-spans1` confirmed matching checkpoints and overlapping intervals on all 69 samples.
For example, at index 29 transparency and GUI spanned 19.79 to 166.59 ms, and the resolve-only pass spanned 28.44 to 166.92 ms.
The final timestamp extended beyond the preceding one by a median 0.20 ms for the 32 resolve-only frames and 0.13 ms for the 37 frames with effects.
These are differences of end timestamps.
The transparent geometry and interleaved GUI interval remains the most promising area to investigate.
The overlap prevents charging the full interval to any single shader.

The live probe records pending frame completion callbacks at draw entry and callback latency from draw return without awaiting playback.
This is an upper bound on the number of outstanding submitted frames observed by the probe, including callbacks waiting on the main thread.
The last callbacks can still be pending at snapshot time.
Buffer bytes count WebGPU writeBuffer payloads, excluding texture transfers.
The residual draw duration includes WASM work, command encoding, unwrapped browser calls and probe overhead.
It cannot be reported as CPU execution time.

The ordinary gameplay run `out/load-lab/clearview-queue-private1-1.json` used renderer `d904027169e671a5`, simulation `ec8598fde45d37c5` and no forwarded requests.
The existing adaptive governor reported scale 0.5 in the final stats.
No setting was changed for this run.
It reported 110 failures at readiness and 115 at the end with 739 offline relay misses.
These are different counters.
The new live generation and the locked replay have different content, so they cannot form a performance pair.

Of 106 intervals after warm-up, 29 lasted at least 100 ms.
Draw accounted for more than half of 28, and writeBuffer for more than half of 26.
The latter was 10 of 28 in the previous run.
The median number of pending frame callbacks was 14 for the 29 stalls and 13 for the other 77 intervals.
Every interval began with a callback outstanding.
The 95 observed completions had median latency 2086 ms and p95 2684 ms.
Eleven frames had no completion yet at snapshot.
Median write payloads were 1,409,764 versus 1,409,932 bytes, with 351.7 versus 0.4 ms spent in writes.
Byte volume alone does not explain the wait.
This supports a controlled test of backpressure with unchanged submission order and a bounded number of outstanding frames.
Measure end-to-end cadence and completion latency together before drawing conclusions from moving the wait.

The replay samples the Chrome process tree every 500 ms, keeps aggregate RSS and CPU percentage, and records macOS system page and swap counters before and after each run.
Shared memory can be counted more than once.
The counters cover the entire host.
They do not measure process-specific disk I/O. Browser detection waits for headless Chrome before each tab, then flags other headless launches in samples.
This cannot detect every brief overlap or account for foreground activity and thermal changes.

## Shorter feedback without dropping a validation

Preload reads up to four loopback packets while staging the previous ones.
The outstanding decoded lengths are capped at 64 MiB, allowing a larger individual packet alone.
The measured window retains its separate 256 MiB cap.
Each packet still goes through decompression, length and SHA-256 checks.
The consumer applies deltas in order and uses exactly the previous 12 MiB submission boundaries and final fence.
No network request from preloading remains in flight in the measured window. `SERIAL_PACKETS=1` sets the read depth to one for comparison.
The gate rejects mixed depths.
Keep runs with different preparation in separate series.

The promotion cycle enables `REJECT_EARLY=1` for calibration and comparison.
Standalone runs retain all three controls or all six alternating pairs by default, including on degraded inputs, so rejected comparisons can still be studied.
During a cycle, a changed checkpoint, an arm whose spread already exceeds 1.15, a non-faster pair or a pair whose p95 ratio exceeds 1.15 is irreversible.
An irreversible rejection can only say `hold`.
An interrupted comparison finishes the active tab and records `invalid`.
The median gain, median p95 ratio and peak memory ratio can recover, so they are evaluated only on all pairs.
Tests cover rejection and a winning series that initially misses aggregate targets.
The cycle's original preflight still blocks both tapes.
Its duration says nothing about the cost of a full comparison.

```sh
node --test web/render-lab/*.test.mjs web/tests/loading.test.mjs
bash web/render-lab/private.sh control control2
bash web/render-lab/private.sh direct direct2
node web/render-lab/cycle.mjs decision2 control2 direct2 small clearview
# Separate attribution experiments on these degraded tapes. Hold returns exit 1.
for fixture in small clearview
do
  SERIAL_PACKETS=1 node web/render-lab/bench.mjs "$fixture" "serial2-$fixture" control2 control2
  node web/render-lab/bench.mjs "$fixture" "prefetch2-$fixture" control2 control2
  node web/render-lab/bench.mjs "$fixture" "paired2-$fixture" control2 direct2
done
```

The original small calibration `calibration-small` already alternated between RGBA prefixes `b4da86` and `be45e5` on frame 71, with 31 changed pixels and maximum channel difference 1.
Both recur in `direct-small-aa4`.
Neither value is whitelisted.
The unguarded `direct-clearview-aa1` overlapped an independent editor test in its third tab (106.9, 119.3 and 221 ms).
The next batch was interrupted.
Discard those timings.
The host monitor was added before the fresh comparisons.
It flagged the last sample of the second tab of `guard-small-aa4`.
Exclude that batch.

To recompute the comparisons from complete reports and check the earliest irreversible rejection, run the following.

```sh
node web/render-lab/feedback.mjs out/render-lab/guard-clearview-{aa1,aa4,ab}.json
node web/render-lab/feedback.mjs out/render-lab/{guard-small-aa1,checked-small-aa4,guard-small-ab}.json
```

First and repeat columns below measure the first tab and median of the next two tabs in each three-tab control run.
Tab times end before close, after the pixel checks.
The complete total includes browser teardown, idle checks and decision.
Phase columns are per-tab medians.
All entries are in milliseconds.

| World and read depth | First | Repeats | Init | Prelude | Window | Warm-up | Measurement | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Small 1 | 2156 | 2030 | 31 | 465 | 27 | 159 | 640 | 6367 |
| Small 4 | 1936 | 1946 | 32 | 328 | 13 | 161 | 632 | 5988 |
| Clearview 1 | 20946 | 19942 | 39 | 8200 | 93 | 1092 | 9873 | 62094 |
| Clearview 4 | 17862 | 17518 | 27 | 5625 | 59 | 1082 | 10052 | 53104 |

Small's prelude fell by 29.5% and the three-tab total by 6.0%.
Its six controls matched at all checkpoints and both frame medians were 8.4 ms.
Clearview's prelude fell by 31.4% and the three-tab total by 14.5%.
The full frame median was 130.4 versus 130.8 ms.
All six controls agreed at all three checkpoints.
The spreads were 17.9% and 7.5%.
These ordered batches cannot establish the cause of a change in spread.
Keep the bounded lookahead for setup and the depth-one switch as the reference.

## First isolated hypothesis

`experiments/direct.patch` uses Rook's direct indexed fallback in the renderer.
The layout, number and order of draw arguments, images, programs, depth tests, triangles and samples remain the same.
The hypothesis is that removing thousands of emulated indirect arguments and their upload will lower the browser's GPU validation and submission cost.
This is independent of the separate CPU packet experiment.
The control and candidate copies differ only in the renderer's multi-draw selection.
Their replay seals start with `e9df29a74dbfd6aa` and `c1c9b970abdd6cfe`.
Neither replaces the original locked control or the installed build.
Removing the private build choice returns to the control.
No patch is applied to the shared engine.


Both standalone reports use the original captures and AB, BA, AB, BA, AB, BA order.
Each tab checks 69 wall samples and all three full-resolution checkpoints.
The table shows medians of tab statistics in ms and largest sampled process tree RSS in MiB.

| Report and arm | Wall p50 | Wall p95 | Submit p50 | Wait p50 | Peak RSS | Spread |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| guard-small-ab control | 8.40 | 13.30 | 0.50 | 7.70 | 1228 | 1.2% |
| guard-small-ab direct | 8.40 | 13.00 | 0.50 | 7.70 | 1226 | 2.4% |
| guard-clearview-ab control | 142.35 | 245.65 | 5.10 | 137.25 | 2548 | 32.0% |
| guard-clearview-ab direct | 139.50 | 237.95 | 4.95 | 134.80 | 2575 | 41.1% |

Reject direct.
Small took 23.88 s for all six pairs with essentially zero median paired gain.
Only the last control showed the 31-pixel difference.
Clearview took 224.97 s with paired gains of 13.45%, 2.21%, −1.14%, −0.75%, 15.31% and 13.51%.
The median paired gain of 7.83% misses 10%, two pairs lost and pair three regressed p95 from 201.7 to 239.2 ms.
All 36 Clearview checkpoints agreed.
The 12 Clearview runs detected no concurrent headless browser.
They showed peak tree CPU of 182–191% and no increase in host swap-outs, although swap-ins continued.
The control medians rose from 131.6 to 173.7 ms and then fell to 144.3 ms.
Synchronous submit stayed between 5.0 and 5.5 ms on that arm.
Most drift is in the fence wait.
AC power and the absence of a recorded macOS thermal warning at a spot check do not establish constant clocks.

Re-evaluating these complete logs, the equal first small pair would have stopped after two tabs and the Clearview spread after four (71.88 s spent in those tabs).
Both reproduce the final hold.
These are retrospective rejection points, separate from the full suite timing.


## Second isolated hypothesis

The detailed timestamps and high variation around transparent geometry led to a second private build.
The ordinary source-over pipeline has no depth or stencil writes.
For an exactly zero source alpha, its RGB and alpha blend leave the destination unchanged.
`experiments/alpha.patch` returns zero just before the final PBR lighting calculation in that case.
It preserves every draw, derivative, texture lookup before that branch, nonzero coverage and all special material paths.
It does not apply to the opaque, glass, additive, decal, shadow or GUI pipelines.
The script takes the control copy as its third argument so the second build cannot include unrelated edits made since the control was built.
The comparison uses the original four-wide controls and allows irreversible rejection.

```sh
bash web/render-lab/private.sh alpha alpha2 control2
REJECT_EARLY=1 node web/render-lab/bench.mjs small alpha2-small control2 alpha2
```

`alphadiag1` sealed as `02adfc7905d0f344`.
`alpha-small-ab` rejected the first pair after 6.81 s.
The control and candidate took 8.2 and 8.6 ms respectively.
Frame 71 again differed in 31 pixels by at most one channel level, with exactly the two hashes already observed on the unchanged control.
This does not establish that the shader caused the difference.
Both the pixel mismatch and non-faster pair independently prevent promotion under the existing rules.
No Clearview timing or speed claim for this candidate follows from a failed small-world pair.
Both patches remain private.
The original control, installed files and live service were left in place.

## Banana interactive player

The [interactive rendering notes](web-graphics.md#interactive-rendering) describe the queue, resolution policy and the separate visibility experiment.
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

### Live results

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
Clearview remains far below a smooth frame rate.
The interactive run entered at 13.0 s and settled at 35.0 s.
All runs had 109 failed content jobs.
The previous run reached 168,293 parts while the two interactive runs reached 178,830.
They all reported 1,970 meshes and 1,899 lights.
The measurements establish neither a controlled GPU speedup nor pixel equivalence across these live runs.
The results are in ignored `out/load-lab/clearview-banana-{legacy,responsive,production}-1.json` in table order.
For a new sharp run, set `QUERY='play&sharp'` on the live probe.

### Visibility results

The first opaque-only Clearview pair (`banana-vis-compare1`) reduced submitted main triangles by 8.46 to 10.49 million and shadow triangles by 8.09 to 8.13 million across three checkpoints.
The exact RGBA hashes matched at all three frames at 1280 by 812, full detail and 4x MSAA.
The median serialized frame time was 115.1 ms for the control and 95.5 ms for this prototype.
This is a single pair with 127 failed jobs on the tape.
The second prototype includes depth-tested layers and transparent geometry.
Its Clearview run had competing browser activity and cannot support a timing comparison.
In the small-world pair (`banana-small-compare2`), frame 71 differed at 31 pixels by at most one channel level.
The control has exhibited this variation before.
The ordinary gate still holds these builds and the visibility feature stays off by default.

## Cross-adapter shader experiments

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

### Repeating the experiments

Run from the repository root with fresh output names and private recordings as described in [the replay guide](web-render-loop.md).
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

### Isolated and combined screens

Each row is one fresh browser tab on an M4 Pro.
The two screens used one Clearview recording with 127 failed jobs.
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

### Matched builds on two GPUs

The same control (`e3e77392e5`) and candidate (`746b51c443`) ran in forward then reverse order on each adapter.
Each pair of values below lists individual tab medians in run order within that build.
Compare builds within a row, since the host CPU, OS, browser and graphics backend differ across rows.

| Adapter and backend | Control ms | Candidate ms | Control p95 ms | Candidate p95 ms |
| --- | --- | --- | --- | --- |
| Apple M4 Pro, Metal | 104.7, 104.0 | 78.3, 77.6 | 152.3, 168.7 | 135.5, 121.8 |
| GeForce RTX 2060, Linux Vulkan | 50.1, 49.0 | 52.5, 54.4 | 62.3, 59.3 | 65.4, 61.5 |

The four Mac Clearview runs matched at every checkpoint.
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
Keep the default shader and use [the gameplay benchmark](web-graphics.md#testing-on-another-gpu) for other machines.

### Follow-up measurements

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
Normal Clearview gameplay used the existing offline simulation, a 1280 by 813 canvas and the adaptive player.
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
