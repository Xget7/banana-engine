# Packet preloading and early rejection

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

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
| BananaEngine 1 | 20946 | 19942 | 39 | 8200 | 93 | 1092 | 9873 | 62094 |
| BananaEngine 4 | 17862 | 17518 | 27 | 5625 | 59 | 1082 | 10052 | 53104 |

Small's prelude fell by 29.5% and the three-tab total by 6.0%.
Its six controls matched at all checkpoints and both frame medians were 8.4 ms.
BananaEngine's prelude fell by 31.4% and the three-tab total by 14.5%.
The full frame median was 130.4 versus 130.8 ms.
All six controls agreed at all three checkpoints.
The spreads were 17.9% and 7.5%.
These ordered batches cannot establish the cause of a change in spread.
Keep the bounded lookahead for setup and the depth-one switch as the reference.
