# Proving a renderer bottleneck

An agent changes one thing in a private build, compares the same input in fresh tabs, and reads the first failed check before proposing the next change.
The persistent output is a JSON decision and the underlying per-frame timings in `out/render-lab`.
A fast capture with missing content is useful for diagnosis and cannot approve a change.

## Reproduce from the repository root

Use the shared lab's existing Chrome, Rust, wasm-bindgen, built simulation, local fixtures and offline relay cache.
On a fresh checkout prepare the lab according to [the web graphics agreement](../web/GRAPHICS.md).
For a fresh Clearview recording, install the [player add-on](../player/README.md) and check that `player/addon.mjs` and its Luau scripts are present.
Replay and the small recording work without the editor.
Keep recordings private because the packets contain world data.
Use fresh names for each recording, build and report.
The recordings called `small` and `clearview` and the private renderer called `locked` already exist on the measurement machine.

```sh
# Once per source world and simulation version
node web/render-lab/record.mjs small
node web/render-lab/record.mjs clearview
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/locked

# One series on a quiet, plugged-in machine with a fixed power profile
for n in 1 2 3
do
  node web/render-lab/bench.mjs clearview series$n locked || break
done
node web/render-lab/diagnose.mjs out/render-lab/series[123].json

# Same build, three fresh tabs, full resolution only
node web/render-lab/bench.mjs clearview calibration1 locked locked

# Trace normal gameplay in a disposable tab with the normal renderer
RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview gameplay1 1
node --test web/render-lab/gate.test.mjs web/tests/loading.test.mjs
```

The live JSON goes to `out/load-lab/clearview-gameplay1-1.json`.
Give every live run a new label because the existing load benchmark replaces its own files.
Recording a world again changes script scheduling and can change the world itself.
Use `record.mjs clearview city2` to create a new generation and keep each comparison on one generation.
Freeze the runner and gate while evaluating a change.
The agent proposing a change should have write access only to the candidate source.
The local scripts assume a trusted checkout and do not enforce filesystem isolation.

## Two views of the same problem

1. The live probe times the interval between consecutive returns from `View.frame` and the synchronous draw within that exact interval.
   For each interval of at least 100 ms, count whether draw occupies more than half.
   The nested WebGPU calls show where JavaScript waits.
   A long buffer write can include backpressure from prior GPU work.
   The probe adds overhead and is for attribution.
   Use the uninstrumented benchmark to claim a gameplay improvement.
2. Capture the worker's initial packet and every subsequent MessagePack delta in order.
   The capture passes the initial idle gate, then records 12 warm-up frames and 72 steps including a camera sweep.
   It retains the final content counters because scripts can request more after initial settlement.
   The recording cost includes hashing, compression and local file writes.
   Discard it as a load-time measurement.
3. Replay verifies the manifest and every decompressed packet with SHA-256.
   It applies all setup deltas, flushes Rook's queued uploads, and waits for submitted GPU work.
   It preloads the measured window into memory with a 256 MiB limit.
   The page runs without a simulation worker during replay.
   An observed resource request starting in the measured window invalidates the run.
4. Use the same camera, simulated time, 4x MSAA, full detail governor scale and GUI size in each tab.
   The private feature finishes pending uploads after each packet, including late arrivals.
   Normal gameplay still uses its per-frame upload budget.
   Replay waits on the WebGPU queue for each frame, so the wall time is serialized service time.
   It excludes display scan-out and cannot be converted directly to player FPS.
5. Read RGBA from frames 0, 35 and 71 and omit those samples from all timing arms.
   Compare 69 timings per tab, preserving raw samples.
   A full image hash only covers its checkpoint.
   The two other modes are diagnostics and cannot win a comparison.

| Mode | Work | Question |
| --- | --- | --- |
| full | 1280 by 812, all render passes | What does a completed frame cost? |
| apply | Same updates, uploads and an empty submission | How much remains when drawing is removed? |
| half | 640 by 406 with the same GUI layout | How much changes with a quarter of the pixels? |

The draw signal requires every full median to exceed twice the apply median and every full p95 to exceed the 16.67 ms target.
The pixel sensitivity signal requires both GPU and wall medians to fall by over 20% in every half-size run.
Resolution can affect geometry selection and screen-space passes, so this alone cannot identify a particular shader.
A diagnosis stays at `repeat` until at least three matched trials have exact full checkpoints and both drawing modes have a maximum to minimum median ratio at most 1.15.
Keep the failed batch as evidence when repeating.

## Contract for one agent iteration

One hypothesis, one candidate build, one decision.
Record the hypothesis and patch identifier with the experiment label.
After changing only the candidate source, run the following commands with fresh identifiers.

```sh
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/candidate1
node web/render-lab/cycle.mjs experiment1 locked candidate1 small clearview
```

The cycle stops on incomplete input, calibrates the control on both worlds and then executes six pairs per world in alternating AB and BA order.
Each run starts a fresh focused headless Chrome process.
A nonzero exit is a stop signal.
Read `experiment1.cycle.json` and the referenced check before spending another iteration.
The runner never edits source, installs binaries or deploys winners.

| Check | Proposed first policy |
| --- | --- |
| Eligibility | Two distinct worlds, zero pending, failed or cancelled jobs at initial settlement and capture end |
| Identity | Same world tape, host, adapter, browser, core count, input sizes and counters within each comparison, fixed and distinct sealed builds |
| Quality | Identical checkpoint RGBA hashes, camera, scene and effects, triangle counts, particles, detail, dimensions and MSAA |
| Noise | Maximum median divided by minimum median at most 1.15 per arm |
| Improvement | All six pairs faster and median paired reduction at least 10% on each world |
| Tail | Median paired p95 ratio at most 1.05 and no pair above 1.15 |
| Memory | Candidate peak sampled Chrome tree RSS at most 1.10 times the control peak |

These are conservative engineering budgets chosen for the first cycle.
A change that legitimately removes invisible triangles needs a separately reviewed visibility test before changing this policy.
Never relax a failing threshold after seeing a result.
Stop after a failed calibration, any quality regression or two consecutive unsuccessful hypotheses on the same stage.
Use a new holdout camera path before release to limit tuning to these checkpoints.

A pass returns `verify-live`.
Build the ordinary renderer from the same source and verify the gameplay suite with that private build.

```sh
REPLAY=0 bash web/graphics-check.sh ../out/render-lab/production1
DRAW="$PWD/out/render-lab/production1" node web/check.mjs
DRAW="$PWD/out/render-lab/production1" node web/checks/loading/bench.mjs clearview candidate1 3
```

Run the same gameplay checks on an ordinary control and compare load time, simulation speed, input responsiveness, scene completeness and steady p95 before a separate release decision.
The release check requires an independent review of the source change and matching production builds.
Do not use the upload-draining replay binary for players.

## Resource allocation

| Resource | Evidence and action |
| --- | --- |
| Simulation and kernel | Live step, packet, trip and frame measurements separate game work from the serialized renderer. Keep state mutation ordered and benchmark independent decode jobs separately. |
| CPU | Renderer submission wall time can include browser waits. Sample Chrome tree CPU every 500 ms and sweep 1, 2, 4 and 6 workers in focused loading tests with the same assets. Increase concurrency only while useful work per second improves and tail latency holds. |
| GPU | Use the renderer's optional last 30 valid timestamp median alongside the queue fence. It excludes samples at or above 250 ms. Separate main pass, shadows, transparency and upload experiments before changing quality. |
| RAM | Chrome tree RSS includes shared pages and can miss transient peaks. Limit simultaneous decoded bytes and queued uploads. Check system memory pressure and swap separately on the target device. |
| Disk and network | Report compressed recording bytes and decoded window bytes. Compare cold relay, warm relay and packed worlds in the loading lab separately. Browser resource timing cannot prove zero physical disk I/O or zero paging. |
| Focus | The diagnostic uses emulated focus. Verify the lower background worker budget and foreground recovery separately with the loading focus test. |

The goal is the highest sustained number of complete, quality-matched frames inside the chosen latency and memory limits.
Keeping idle cores busy after the GPU queue fills can increase latency and memory.
The current runner does not measure OS kernel time, GPU occupancy, power or physical storage bandwidth.

## Evidence from this Mac

Measured on an Apple M4 Pro with 24 GiB of memory, 12 logical processors exposed to Chrome, the Apple Metal 3 adapter and headless Chrome 158.
The local Clearview tape manifest starts with SHA-256 `554ef6eaaafa5be3` and the sealed JS and WASM pair with `6a7490db11f6fe9b`.
The tape stores 884,295,401 compressed packet bytes and preloads 55,498,121 decoded bytes for the warm-up and measured window.
No resource timing entry started in either measured series.
These sizes describe the recording protocol and do not estimate the game's download.

A first experiment staged the setup and waited on the GPU queue alone.
The last frame only submitted about 3 million main triangles.
Rook still held files in its own upload queue, limited by [its per-frame budget](../engine/rook/crates/rook-render/src/gpu/cache.rs).
The [replay build](../web/draw/src/lib.rs) now finishes that queue for every delta before waiting for WebGPU.
The last checkpoint then submitted 22,751,823 main triangles and 10,584,290 shadow triangles for a scene with 167,780 parts, 1,970 meshes and 1,899 lights.
Discard the earlier `base`, `cv*` and `calibration*` measurements as estimates of completed rendering.

| Series and metric in ms | Full | Apply | Half |
| --- | ---: | ---: | ---: |
| First series median of medians | 183.5 | 2.2 | 103.5 |
| Isolated series median of medians | 120.5 | 2.3 | 99.5 |
| Isolated series median of p95s | 202.1 | 3.1 | 132.2 |
| Isolated series median of synchronous call medians | 4.8 | 1.6 | 4.7 |
| Isolated series median of GPU readings | 135.2 | unavailable | 105.58 |

The first series started while another browser benchmark was finishing.
The second series ran alone in this harness.
Neither series measures a candidate speedup.
The GPU reading is a different window from the wall statistic and cannot be added to it.
The three full RGBA hashes and all checkpoint scene counts matched across the six full runs.
The full medians in the isolated series were 109.8, 133.4 and 120.5 ms, a spread of 21.5% relative to the minimum.
The half-size target missed the 20% sensitivity criterion in the isolated series.
Drawing was over budget in all six runs and the exact split between pixel work, geometry, shadow passes and other costs needs further isolation.

Both batches return `repeat`.
The capture ended with 127 failed jobs for Clearview and two for the smaller world.
The cycle returned `hold` before running a candidate.
The checkpoint agreement applies to the captured content only.
The first useful investigation is to time the main and shadow passes separately and bound in-flight work while retaining identical images and workload.
A large buffer write stall alone cannot tell whether the transfer or earlier GPU work caused the wait.

The ordinary gameplay renderer `d904027169e6` with simulation `ec8598fde45d` was measured twice with offline relay and emulated focus.
The initial probe attributed 39 of 40 stalls to draw and included time while the benchmark collected screenshots.
The final probe snapshots frame data before screenshots.
It measured 96 intervals after warm-up and found draw above half of the interval in all 28 stalls of at least 100 ms.
Only ten of those 28 stalls spent more than half their duration inside buffer writes.
Both sessions reported 127 failed jobs and zero forwarded relay requests.
This localizes the stalls to the render path while leaving their underlying causes open.

See [the full suite and pass diagnostics](web-render-diagnostics.md) for isolated builds, serial versus bounded packet preparation, content failure attribution and current measurements.
