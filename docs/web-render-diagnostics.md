# BananaEngine and full web suite measurements

Measurements from 2026-12-14 use the M4 Pro unless a report names another machine.
All generated worlds, builds, logs and reports stay in ignored `out/render-lab`, except for the live probe in `out/load-lab`.
Run from the repository root with new labels.
Keep one browser experiment running at a time.
Leave the ordinary server and the installed renderer and simulation intact.

For a new comparison, follow the [replay procedure](web-render-loop.md).

## Full suite

[Compare suite schedules](web/suite.md) and check that every case still ran.

## Content diagnosis

[Trace asset failures](web/content.md) that limit what a recording can prove.

## Replay and resource probes

[Inspect pass timings, uploads and stalls](web/probes.md).

## Shorter feedback without dropping a validation

[Compare serial and parallel packet preparation](web/preload.md) and review the early rejection criteria.

## First isolated hypothesis

[Direct indexed draws](web/draw-experiments.md#direct-indexed-draws) tested the cost of emulating indirect draws.

## Second isolated hypothesis

[Zero-alpha lighting](web/draw-experiments.md#zero-alpha-lighting) tested a shortcut for transparent geometry.

## Banana interactive player

### Live results

[Live measurements](web/interactive.md#live-results) cover the queue and resolution policy.

### Visibility results

[Coverage results](web/interactive.md#visibility-results) record the image and timing limits of the visibility prototype.

## Cross-adapter shader experiments

Use the [gameplay benchmark](web/benchmark.md) to collect field reports.

### Repeating the experiments

[Reproduce the comparisons](web/shaders.md#repeating-the-experiments) with sealed binaries.

### Isolated and combined screens

[Compare shader variants](web/shaders.md#isolated-and-combined-screens) on the same adapter.

### Matched builds on two GPUs

[Compare the M4 Pro and RTX 2060](web/shaders.md#matched-builds-on-two-gpus) with the matched builds.

### Follow-up measurements

[Review repeat runs](web/shaders.md#follow-up-measurements) and limitations.
