# Measure synthetic scaling and probe memory

The standalone [scaling fixture](../../scripts/fixtures/scaling.luau) runs in the headless probe.
It builds two small synthetic worlds, checks deterministic query counts and records Luau heap.
It does not measure frame time, load latency or replication.
Those remain open in [M21](../../engine/rook/docs/roadmap/m21-performance-and-scale.md) and in the engine backlog.

## Run it

Use a verified `banana-probe-v1` bundle and the repository baseplate.

```sh
PROBE=out/be011-probe/engine/probe.mjs
node "$PROBE" banana-probe-v1 scripts/fixtures/scaling.luau < web/baseplate.rbxlx
```

The final line is `banana-probe-v1 behavior=passed steps=180 server=passed`.

The probe forwards only that pass line, so a report run turns the measurements into an intentional error.

```sh
{ printf 'SCALING_REPORT = true\n'; cat scripts/fixtures/scaling.luau; } > /tmp/scaling-report.luau
node "$PROBE" banana-probe-v1 /tmp/scaling-report.luau < web/baseplate.rbxlx
```

The negative control expects one part more than the first world has.
It must exit nonzero with `control_raycast_hits expected 65, got 64`.

```sh
{ printf 'SCALING_CONTROL = true\n'; cat scripts/fixtures/scaling.luau; } > /tmp/scaling-control.luau
node "$PROBE" banana-probe-v1 /tmp/scaling-control.luau < web/baseplate.rbxlx
```

## What it builds and counts

Each size is an edge length of a square grid: 8 gives 64 parts and 16 gives 256.
The parts are anchored 1 x 1 x 1 cubes spaced two studs apart on the XZ plane, centered at (1000, 0, 1000).
The offset keeps the default spawn character outside every query.

For each world the fixture:

- casts one ray downward from five studs above every part and counts hits on that same part;
- queries one box around the whole grid and counts the returned parts;
- queries one sphere of `edge` studs around the grid center and computes the expected count from each part's box distance, because the query tests bounds rather than centers;
- reads `collectgarbage("count")` after two full collections, minus the same reading before the build.

The counts are exact, with no tolerance.
The heap reading covers the Luau heap only.
It is not the wasm heap or process RSS.

## Observed on 2026-12-20

| Field | Value |
| --- | --- |
| Platform | macOS 27.0.1, arm64 |
| Node | 26.13.0 |
| Probe bundle | `out/be011-probe`, protocol `banana-probe-v1` |
| Simulation sha256 | `d1efe03a44224767786c4f9bb774cebebb871b12a8622628750b1b8a450ad717` |
| Engine revision in manifest | `f128ac644497bcb85bd2a5985986aa20671cd224` |
| Place input | `web/baseplate.rbxlx` |

| Edge | Parts | Luau heap KB | Per part KB | Raycast hits | Box parts | Radius parts (expected) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 64 | 13.56 | 0.212 | 64 | 64 | 60 (60) |
| 16 | 256 | 48.84 | 0.191 | 256 | 256 | 216 (216) |

Three report runs on this bundle produced identical values.
The pass run exited zero and the control run exited one.

Per-part heap falls from 0.212 to 0.191 because fixed overhead is shared across more parts.
Four times the parts used 3.6 times the heap.
That is one observation at two sizes, not a scaling curve and not a performance claim.

## Budget and tolerance

- The 0.5 KB per part heap budget is a gross-regression guard, 2.4 to 2.6 times the observed values.
  It is not a target and does not transfer to another build, platform or simulation binary.
  Record new values before relying on it for a new bundle.
- Counts have no tolerance.
  A mismatch means the query result or the world construction changed, not that the run was noisy.
- Heap depends on the allocator, collection state and the place input.
  The table names the input so a comparison uses the same place.

## Contention and limits

- The evidence comes from one machine and one local prebuilt bundle.
  There is no CPU isolation and no idle-machine requirement, and other sessions share this checkout.
  The heap values repeated exactly here, but they are not a timing measurement.
- The probe reports only pass or fail.
  The report command above is expected to fail because that is the only way the fixture can return numbers.
- Luau heap excludes Rust and wasm allocations and process RSS.
  A native world-memory regression would not appear in this fixture.
- Every run advances 180 fixed simulation steps and includes the default character at spawn.
  The bundle measured here built it as R6; current builds spawn R15.
  The world offset keeps that character out of the queries, not out of the run.
- Two small sizes cannot establish p50 or p95 frame time, load latency or replication cost.
  Do not compare these values across bundles or platforms without repeating both the pass and the report run there.

## Next tests

- Run the fixture on the next verified probe bundle and record its report values beside this table.
- Repeat on an idle machine before treating a heap difference as a regression.
- Add the fixed-scene benchmark for frame time, load latency and replication when M21 provides the binary and a recorded reference.
