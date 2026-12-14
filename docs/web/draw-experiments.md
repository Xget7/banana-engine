# Direct draw and transparent geometry experiments

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

For the control builds and comparison commands, see [packet preloading](preload.md).

## Direct indexed draws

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
BananaEngine took 224.97 s with paired gains of 13.45%, 2.21%, −1.14%, −0.75%, 15.31% and 13.51%.
The median paired gain of 7.83% misses 10%, two pairs lost and pair three regressed p95 from 201.7 to 239.2 ms.
All 36 BananaEngine checkpoints agreed.
The 12 BananaEngine runs detected no concurrent headless browser.
They showed peak tree CPU of 182–191% and no increase in host swap-outs, although swap-ins continued.
The control medians rose from 131.6 to 173.7 ms and then fell to 144.3 ms.
Synchronous submit stayed between 5.0 and 5.5 ms on that arm.
Most drift is in the fence wait.
AC power and the absence of a recorded macOS thermal warning at a spot check do not establish constant clocks.

Re-evaluating these complete logs, the equal first small pair would have stopped after two tabs and the BananaEngine spread after four (71.88 s spent in those tabs).
Both reproduce the final hold.
These are retrospective rejection points, separate from the full suite timing.


## Zero-alpha lighting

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
No BananaEngine timing or speed claim for this candidate follows from a failed small-world pair.
Both patches remain private.
The original control, installed files and live service were left in place.
