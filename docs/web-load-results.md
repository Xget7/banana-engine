# Clearview loading experiment

**Decision on 2026-12-14** · Keep serial loading as the default.
The accelerated configuration reduced median dismissal time from 54.36 to 29.19 seconds but added six to eight failed jobs at opening.
Object preservation remained unverified.
The [acceptance criteria](web/loading-criteria.md) required both speed and preservation.

[Loading architecture](web/loading.md) · [Versioned packs](web/world-packs.md) · [Current build and rollback](../web/GRAPHICS.md#live)

## Recorded results

| Clearview run | First frame (s) | Dismissal (s) | GPU queue drained (s) | Failures at opening | Later p95 (ms) | Body size (MB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control 1 | 8.83 | 54.36 | 55.80 | 126 | 567.8 | 597.6 |
| Control 2 | 7.99 | 48.42 | 49.34 | 126 | 669.7 | 596.6 |
| Control 3 | 8.21 | 54.67 | 55.91 | 126 | 560.2 | 597.6 |
| Experiment 1 | 8.61 | 29.19 | 29.40 | 134 | 367.5 | 532.8 |
| Experiment 2 | 7.57 | 26.66 | 26.81 | 134 | 556.6 | 533.4 |
| Experiment 3 | 8.84 | 29.30 | 29.53 | 132 | 543.8 | 541.1 |

The test used a Mac with 12 logical CPUs and 24 GiB, headless Chrome 158, verified emulated focus, a 1280 × 813 canvas, fresh profiles, the same add-on and binaries, and dynamic scaling.
Thermals, battery and other workloads were uncontrolled.
The local relay replay returned errors for 762–779 misses per run.
The results exclude a networked 267.6-second run with 2,198 forwarded requests and a run interrupted by memory pressure.

Times start at navigation.
Dismissal follows submission and GPU completion uses `onSubmittedWorkDone()`.
Neither measures physical display time.
The p95 covers intervals between submitted frames 2–16 seconds after the GPU signal.
Body size counts decimal MB from relay responses and packs, excluding headers, manifest, place, modules and installed packages.

- Initial indexes grew from 1,699 to 1,746 entries with 1,642, 1,669 and 1,671 opening hits.
  Median cumulative CPU draw time fell from 16.44 to 2.88 seconds.
  Simulation-thread conversion and consumption fell from 4.14 to 1.46 seconds.
  These overlapping costs cannot be added to wall time.
- Each run ended with 1,970 meshes and 1,899 lights.
  Part counts ranged from 167,841 to 169,249.
  The minimum completed jobs at opening fell from 3,035 to 3,034.
  Median p95 improved 4.2%.
  The promotion check intentionally returned exit code 1.
- Single exploratory runs without packs took 34.94 seconds with covered drawing and 122 failures, then 30.94 seconds with workers and 134 failures.
  Compare job keys, failure causes and inventories at fixed simulation steps before attributing losses to packing.
- One small-world control took 3.99 seconds and one packed run took 3.53 seconds.
  Both had 223 jobs, two failures, 3,148 parts, 63 meshes and 20 lights.
  The second opening reused ten blocks containing 116 responses.

## Historical reproduction

Use private builds, local packages, both private worlds and the recorded relay cache.
Run from the repository root with fresh labels and paths to avoid overwriting measurements.
Keep compilation separate from timed runs.
The following commands record the original procedure.

```sh
web/build.sh out/load-lab/parallel
bash web/graphics-check.sh ../out/load-lab/draw-new
export SIM="$PWD/out/load-lab/parallel" DRAW="$PWD/out/load-lab/draw-new"
node --test web/tests/*.test.mjs
node web/checks/loading/focus.mjs
env -u ROBLOX_OPEN_CLOUD_API_KEY node web/check.mjs
unset WORLD_PACKS QUERY
node web/checks/loading/bench.mjs small replay
node web/checks/loading/bench.mjs clearview replay 3
QUERY='play&covered=stage' node web/checks/loading/bench.mjs clearview covered
QUERY='play&covered=stage&workers=auto' node web/checks/loading/bench.mjs clearview workers
export QUERY='play&workers=auto&covered=stage'
export WORLD_PACKS="$PWD/out/load-lab/new-packs"
node web/checks/loading/bench.mjs small capture
node web/checks/loading/bench.mjs small full
node web/checks/loading/bench.mjs clearview capture
node web/checks/loading/bench.mjs clearview full 3
node web/checks/loading/gate.mjs replay full
```

Results went to `out/load-lab` and screenshots to `out/tab`.
Unset `SIM`, `DRAW`, `WORLD_PACKS`, `QUERY` and `RELAY_REPLAY` for normal play.
See [player setup](../player/README.md) for the installed server.

## What the trial verified

The original run passed 79 Node tests and 27 player cases.
Save tests used a mock server.
The small performance fixture reached 60 FPS.
Clearview still had long stalls.

- Progress counted unique Rook jobs, including chained work.
  Dismissal required 30 stable empty simulation steps and another draw submission.
  Optional entry after 15 seconds preserved the pending state.
  One partial run entered at 22.73 seconds with 1,270 pending jobs and settled at 45.89 seconds with 124 failures.
- Focus testing showed six active slots, one on focus loss and six after recovery, worker overlap and zero crashes.
  Serial and parallel output matched for GUI images, textures and meshes.
  Invalid input exercised fallback.
- Worker inputs ranged from 4 KiB to 4 MiB with a 16 MiB transferred output cap, excluding codec scratch space.
  Two logical CPUs remained free.
  Four frames over 40 ms reduced concurrency and idle workers expired after 30 seconds.
- Covered staging consumed each delta and presented the first frame, then at 200 ms or 16 MiB of packets.
  Settlement and visible play resumed full rendering.
