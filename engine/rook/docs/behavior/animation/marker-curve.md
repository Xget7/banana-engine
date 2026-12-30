# MarkerCurve

Checked against Studio 0.751 on 2026-12-20.
Insertion, lookup and removal were compared (see [Studio measurements](#studio-measurements)).
Everything else was written on 2026-12-19 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with anything unmeasured marked Inference.

`MarkerCurve` is an `Instance` holding a chronological list of string markers, each at a time.
The implementation lives in `rook_lua_characters`'s `methods::animation::marker_curve` (the markers and methods), `properties::marker_curve` (`Length`) and `tests::animation::marker_curve`.

## Members

Creator Hub documents these four methods and the `Length` property, and the API dump declares the same.

| Member | Behavior |
| --- | --- |
| `Length` | Number of markers. |
| `GetMarkerAtIndex(index)` | Copy of the table at the 1-based index; the index rounds to the nearest integer; out of range raises `MarkerCurve index is out of range`. |
| `GetMarkers()` | Array of copies, in time order. |
| `InsertMarkerAtTime(time, marker)` | Adds or replaces at `time`; returns `{added, index}` with a 0-based index. |
| `RemoveMarkerAtIndex(start, count?)` | Rounds `start`, then removes up to `count` markers from it; returns how many. A start below 1 raises `Invalid argument provided: startingIndex.` |

## Stored state

- The markers are runtime state kept by instance id, as Path2D keeps its control points; they are not a DOM property.
  `Length` reads that state, and a write to `Length` is left to the stored property, so it does not change the markers (Inference: the Creator Hub page marks it ReadWrite without saying what a write does).
- The list stays sorted by ascending time with one marker per time.
  `InsertMarkerAtTime` at an existing time replaces that marker and returns `{false, index}`; otherwise it inserts and returns `{true, index}`.
  The index is 0-based, while `GetMarkerAtIndex` is 1-based (measured in Studio Edit 0.751).
- Each marker table carries `Time` (a number) and `Value` (a string): Creator Hub says "the time and value", and its saved-data validation names the fields `Time` and `Value`.
- `GetMarkerAtIndex` and `GetMarkers` return new tables, so changing one does not change the curve (Inference, as FloatCurve's keys are copies).
- An index rounds to the nearest integer before use, a tie away from zero (measured: `0.5` reads index 1, `1.5` removes from index 2).
- `RemoveMarkerAtIndex` clamps the count: a start past `Length` or a non-positive count removes nothing and returns 0 (measured for a start past the end; Inference for a non-positive count).
  A start that rounds below 1 raises instead.
- A destroyed curve's markers are forgotten with the instance.
- Markers are not serialized and are not copied by `Instance:Clone` (Inference: they are runtime state).

## Validation

- A marker string is at most 64 characters and printable (Confirmed: Creator Hub).
  Longer or non-printable strings raise an error and leave the curve unchanged (Inference: the page states the limits but not the failure).
  Printable is taken as ASCII graphic or space (Inference; non-ASCII characters are untested).
- A time that is not finite raises an error (Inference: it would break the chronological order).
- The exact error wording for a bad marker or time is local to Rook (Inference).

## Studio measurements

Each probe ran in Studio Edit 0.751.0.7511598 against a fresh `MarkerCurve`, and the saved traces are `out/relay-coverage/cycle15/run1/studio/marker.txt` and `out/relay-coverage/cycle15/validation/run1/studio/removal.txt` in the harness.
The native replay is `out/be212-marker/conformance` in the engine checkout.

- Insert: returns `{true, 0}`, `{true, 0}`, `{false, 1}`, `{true, 0}`, `{true, 1}`, `{true, 3}` for times `1, 0.5, 1, -1, 0, 0.501`, with `Length` 1 to 5.
  The index counts from 0 and names the affected marker.
- Lookup: `GetMarkerAtIndex` for `-1` and `0` raises; `0.5` and `1` read the first marker; `2` to `5` read the rest; `6`, `7` and a string raise.
- Removal with count 2 on three markers: `-1`, `0`, `0.49` raise and leave all three; `0.5` removes two leaving `[v3]`; `1.5` and `2` remove two leaving `[v1]`; `3` removes one leaving `[v1,v2]`; `4` removes none and leaves all three.

## Known limits

- The exact wording for a bad marker, a non-finite time, a non-numeric index and a non-positive count is Inference; only the two out-of-range messages above were measured.
- Rounding of negative halves (for example `-0.5`) and of indices beyond the measured range is Inference from the away-from-zero rule.
- Whether a write to `Length` changes anything in Studio is unresolved.
- The printable set for marker strings and the handling of non-ASCII text are unmeasured.
- Server and client execution were not compared for this class.

## Verification

`cargo test --locked --offline -j 3 -p rook-lua-characters --lib marker_curve` covers empty curves, out-of-range and wrongly typed indices, fractional index rounding, insertion order and 0-based positions, replacement at a duplicate time, copied return values, independent instances, removal rounding and clamping, the two measured error messages and invalid marker strings (10 tests).
Red before the repair: 6 failed and 4 passed.
Green after: 10 passed, and the full rook-lua library suite passed 756 tests in the shared default target.
`cargo xtask conformance run --dir out/be212-marker/conformance --filter probes/` replayed `probes/marker` and `probes/removal` against the saved Studio traces: both failed before (marker insert indices, `get3`, `remove1`, and six removal rows) and both pass after, 2 passed and 0 failed.
