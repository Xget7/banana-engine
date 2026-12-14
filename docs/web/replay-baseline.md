# M4 Pro replay baseline

Measured on an Apple M4 Pro with 24 GiB of memory, 12 logical processors exposed to Chrome, the Apple Metal 3 adapter and headless Chrome 158.
The local BananaEngine tape manifest starts with SHA-256 `554ef6eaaafa5be3` and the sealed JS and WASM pair with `6a7490db11f6fe9b`.
The tape stores 884,295,401 compressed packet bytes and preloads 55,498,121 decoded bytes for the warm-up and measured window.
No resource timing entry started in either measured series.
These sizes describe the recording protocol and do not estimate the game's download.

A first experiment staged the setup and waited on the GPU queue alone.
The last frame only submitted about 3 million main triangles.
Rook still held files in its own upload queue, limited by [its per-frame budget](../../engine/rook/crates/rook-render/src/gpu/cache.rs).
The [replay build](../../web/draw/src/lib.rs) now finishes that queue for every delta before waiting for WebGPU.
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
The capture ended with 127 failed jobs for BananaEngine and two for the smaller world.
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

See [the diagnostics index](../web-render-diagnostics.md) for subsequent experiments.
