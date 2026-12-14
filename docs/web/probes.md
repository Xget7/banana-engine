# Replay and resource probes

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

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
