# MarkerCurve

Not yet checked against Studio: written on 2026-12-19 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`MarkerCurve` is an `Instance` holding a chronological list of string markers, each at a time.
The implementation lives in `rook_lua`'s `methods::animation::marker_curve` (the markers and methods), `properties::marker_curve` (`Length`) and `tests::animation::marker_curve`.

## Members

Creator Hub documents these four methods and the `Length` property, and the API dump declares the same.

| Member | Behavior |
| --- | --- |
| `Length` | Number of markers. |
| `GetMarkerAtIndex(index)` | Copy of the table at the 1-based index; out of range throws. |
| `GetMarkers()` | Array of copies, in time order. |
| `InsertMarkerAtTime(time, marker)` | Adds or replaces at `time`; returns `{added, index}`. |
| `RemoveMarkerAtIndex(start, count?)` | Removes up to `count` markers from `start`; returns how many. |

## Stored state

- The markers are runtime state kept by instance id, as Path2D keeps its control points; they are not a DOM property.
  `Length` reads that state, and a write to `Length` is left to the stored property, so it does not change the markers (Inference: the Creator Hub page marks it ReadWrite without saying what a write does).
- The list stays sorted by ascending time with one marker per time.
  `InsertMarkerAtTime` at an existing time replaces that marker and returns `{false, index}`; otherwise it inserts and returns `{true, index}` (Confirmed: Creator Hub describes replacement; Inference: the index is 1-based and names the affected marker).
- Each marker table carries `Time` (a number) and `Value` (a string): Creator Hub says "the time and value", and its saved-data validation names the fields `Time` and `Value`.
- `GetMarkerAtIndex` and `GetMarkers` return new tables, so changing one does not change the curve (Inference, as FloatCurve's keys are copies).
- `RemoveMarkerAtIndex` clamps: a start outside `1..Length` or a non-positive count removes nothing and returns 0 (Inference: Creator Hub only says it removes `count` markers and can remove fewer).
- A destroyed curve's markers are forgotten with the instance.
- Markers are not serialized and are not copied by `Instance:Clone` (Inference: they are runtime state).

## Validation

- A marker string is at most 64 characters and printable (Confirmed: Creator Hub).
  Longer or non-printable strings raise an error and leave the curve unchanged (Inference: the page states the limits but not the failure).
  Printable is taken as ASCII graphic or space (Inference; non-ASCII characters are untested).
- A time that is not finite raises an error (Inference: it would break the chronological order).
- An index is cast as Roblox casts numbers to int, cutting toward zero (`rook-types` `int32`).

## Known limits

- No Studio comparison was run, so no observation is claimed as measured.
- The error wording and the exact printable set are Inference.
- Whether a write to `Length` changes anything in Studio is unresolved.

## Verification

`cargo test --locked -p rook-lua --lib marker_curve` covers empty curves, out-of-range and wrongly typed indices, insertion order, replacement at a duplicate time, copied return values, independent instances, removal clamping and invalid marker strings (7 tests).
It ran with `CARGO_TARGET_DIR=$REPO/out/be212-cargo`, `CARGO_PROFILE_TEST_DEBUG=0`, `CARGO_INCREMENTAL=0` and `-j 3`: 7 passed.
The full rook-lua library suite passed 476 tests with the same settings.
`npm run check` exited 1 because the shared checkout's rook-scene did not compile (`crates/rook-scene/src/look/editable_image_tests.rs`, a concurrent edit): formatting, the quality checks, the lod-bake tests and the architecture and data boundary checks passed before it.
