# RotationCurve

Checked against Studio 0.751.0.7511598 on 2026-12-20 for key construction, insertion, lookup, removal, time bracketing, `SetKeys`, empty-curve sampling and interpolation modes.
The measured traces come from detached instances in ordinary server and client scripts repeated twice, plus the earlier Edit-mode captures listed below.
Everything not covered by those traces was written from creator-docs and the local Creator Hub snapshot (updated 2026-12-18) and is marked Inference.

`RotationCurve` is an `Instance` holding a sorted list of `RotationCurveKey` values.
The implementation lives in `rook_lua_characters`'s `methods::animation::rotation_curve`, with the key datatype in `rook_lua`'s `types::rotation_curve` and the tests in `tests::animation::rotation_curve`.
The keys are runtime state, kept by instance id like `FloatCurve`'s, and are forgotten when the instance is destroyed.

## Members

Creator Hub documents these seven methods plus `Length`, and the API dump declares the same ones.

| Member | Behavior |
| --- | --- |
| `Length` | Number of keys. Read from the runtime key list; a write raises an error and leaves the keys unchanged (measured). |
| `GetKeyAtIndex(index)` | A copy of a key. Studio rounds `index` to the nearest integer, a tie away from zero, then reads key `index - 2`: rounded 2 is the first key and rounded 1 raises an error, so rounded inputs 2 through `Length + 1` are valid (measured). Boolean `true` is read as numeric `1` (measured as an error); `false` as `0` (Inference). |
| `GetKeyIndicesAtTime(time)` | Two indices bracketing `time` (see below). Measured in Studio. |
| `GetKeys()` | A Luau array with a copy of every key, in time order. |
| `GetValueAtTime(time)` | The rotation sampled at `time`, as a `CFrame`, or `nil` on an empty curve (measured in Studio 0.751). |
| `InsertKey(key)` | Inserts or replaces a key; returns `{added, index}` with a 0-based index (measured). |
| `RemoveKeyAtIndex(startingIndex, count?)` | Rounds `startingIndex`, then removes up to `count` keys from it and returns how many were removed. A rounded start below 1 raises `Invalid argument provided: startingIndex.`; a start past the end removes nothing and returns 0 (measured). |
| `SetKeys(keys)` | In Studio 0.751 rejects every non-empty array with `Variant cast failed` and leaves the keys unchanged; an empty array returns 0 (measured, see below). |

## Keys

- A key is a `RotationCurveKey`: `Time`, `Value` (a `CFrame`), `Interpolation`, `LeftTangent` and `RightTangent`.
- `RotationCurveKey.new(time, cframe, interpolation?)` defaults `Interpolation` to `Enum.KeyInterpolationMode.Cubic`.
  `Time` defaults to `0`, `Value` to `CFrame.identity`, and both tangents start unset.
  A non-`CFrame` value argument falls back to `CFrame.identity` in Studio 0.751 (measured for a string; Inference for other non-`CFrame` values).
- `LeftTangent` and `RightTangent` read `0` when unset in Studio 0.751, even though Creator Hub says they return `nil` when not explicitly assigned (measured on keys read back through `GetKeys`).
- `RightTangent` can only be set on a cubic key and raises otherwise; changing a key away from cubic clears it.
  `LeftTangent` can be set on any key, because the preceding segment may be cubic (Confirmed: Creator Hub).
- Keys are kept sorted by ascending time, with no two keys at the same time.
  `InsertKey` replaces the key at an equal time and returns `false` with the existing 0-based index; otherwise it returns `true` and the new 0-based position (measured).
- `GetKeyAtIndex` and `GetKeys` return copies: editing them does not change the curve.
- `GetKeyIndicesAtTime` returns `{0, 0}` for an empty curve and `{1, 1}` for one key (measured).
  With two or more keys it returns the 1-based pair `(a, a + 1)` for the segment that brackets `time`: `a` is the last key at or before `time`, clamped to the first segment before the first key and to the last segment from the last key onward, and `a + 1` is the key after it (measured).
  At an exact key time the segment starting at that key is selected, except at the last key where the last segment is used (measured).
  Creator Hub's prose describes the keys themselves, which disagrees with Studio at exact key times and past the last key.
  Boolean `true` is read as numeric `1` (measured on a two-key curve); NaN and both infinities follow the same comparisons and return the clamped pair on that curve (measured).
- `RemoveKeyAtIndex` rounds `startingIndex` to the nearest integer, a tie away from zero, like `MarkerCurve` (measured for `0.5`, which selects index 1).
  A rounded start below 1 raises an error; a start past `Length`, including positive infinity, removes nothing and returns 0 (measured); NaN raises (measured).
  Boolean `startingIndex` and `count` `true` are read as numeric `1` (measured).
  A count of `0` removes nothing and a large count clamps to the remaining keys (measured for `0`; Inference for a large count).
  A negative count raises an error and leaves the curve unchanged (measured for `-2`; error wording is Inference).
- `SetKeys` behavior in Studio 0.751.0.7511598 differs from the Creator Hub contract.
  Creator Hub documents `SetKeys(keys: Array): int` accepting an array of `RotationCurveKey`, sorting by ascending time, removing duplicate times stably, removing old keys first and returning the count inserted.
  In Studio 0.751, missing or `nil` argument gives `Argument 1 missing or nil`; a string, number or boolean gives `Unable to cast string to Array`, `Unable to cast double to Array` or `Unable to cast bool to Array`; a dictionary-shaped table gives `Unable to cast Dictionary to Array`; every non-empty array, including arrays of `RotationCurveKey`, `FloatCurveKey`, scalars or mixed entries, raises `Variant cast failed` (measured on server and client twice).
  Every one of those errors leaves the existing keys, length and sampled value unchanged (measured).
  An empty array succeeds and returns `0`; on an empty curve it stays empty (measured), and clearing a populated curve is Inference from the documented old-key removal.
  The earlier Studio 0.751 capture `out/relay-coverage/rotation-studio` repeated the same 12-row rejection result, and the isolation evidence in `out/relay-coverage/rotation-isolate/EVIDENCE.md` records it.
  In the same Studio 0.751 Play session the paired `FloatCurve:SetKeys` control accepted `FloatCurveKey` arrays, so this is a version-specific disagreement between the documented `Array` contract and the 0.751 `RotationCurve` runtime, not a general array shape rule.

## Sampling

- Only the rotational part of each key's `CFrame` is used; the position is ignored, and `GetValueAtTime` returns a `CFrame` with zero position (Confirmed: Creator Hub).
- An empty curve returns `nil` in Studio 0.751, contrary to Creator Hub's claim that empty rotation curves are evaluated as `CFrame.identity` (measured on server and client twice).
  Before the first key and after the last, the end rotations hold (Inference, as the `FloatCurve` sampler; measured for `-inf`, `+inf` and boolean `true` time).
- A NaN time on a non-empty curve returns the first key's rotation in Studio 0.751 (measured on a two-key curve).
- `Constant` holds the left key's rotation.
- `Linear` is spherical linear interpolation between the two rotations (Confirmed: Creator Hub; measured on positive and negative times, and shortest-arc wrap from 350 to 10 degrees reads 0 at the midpoint).
- `Cubic` is a Hermite spline over the shortest-arc angle between the two rotations.
  Unset tangents act as `0`, giving smoothstep for unset keys on spans 1 and 2 (measured).
  The tangent values act as slopes relative to the shortest-arc angle over the normalized span: with keys 10 and 100 degrees at times 0 and 1, first `RightTangent = 1.5` and second `LeftTangent = -1.5`, the measured samples at `0.25`, `0.5` and `0.75` are `49.375`, `88.75` and `111.25` degrees (measured).
  This implementation multiplies each tangent by the shortest-arc angle and evaluates the Hermite basis in normalized time.
  The measured trace covers one span of 1 second and one 90-degree pair; behavior for other spans, angles and multi-axis rotations is Inference.
- Boolean `true` as the time argument is read as numeric `1` (measured); `false` as `0` is Inference.
- A failed method call leaves the curve's keys and samples unchanged (measured for `SetKeys`, removal, lookup and invalid arguments).

## Known limits

- Creator Hub disagrees with Studio 0.751 on empty-curve sampling (`nil` measured versus identity documented), unset tangent getters (`0` measured versus `nil` documented) and `SetKeys` array acceptance (`Variant cast failed` measured versus documented sorting and insertion).
- Error wording for an out-of-range `GetKeyAtIndex` and some count or invalid-argument errors is Inference; the measured `Invalid argument provided: startingIndex.` and `SetKeys` wording above are asserted by the tests.
- `RotationCurveKey` constructor fallback to `CFrame.identity` is measured for a string value; other non-`CFrame` value types are Inference.
- The cubic tangent scale and span dependence are measured only for the one span-1, 90-degree, single-axis pair above; other spans, angles, multiple axes and interactions with shortest-arc wrap are Inference.
- NaN sampling is measured on one non-empty two-key curve; NaN key times are not defined.
- `ValuesAndTimes` is marked unavailable in the engine inventory and is not implemented.
- The `rotation-play` fixture also runs paired `FloatCurve` control rows.
  After the RotationCurve repair every RotationCurve row in `rotation-play` matches Studio, while the paired FloatCurve control rows in `setkeys_error_state` still differ in error wording and dictionary handling in this checkout and are outside the RotationCurve-only scope.

## Studio measurements

- `out/relay-coverage/cycle16-be244-be194/studio/{rotation,order,indices,boundary}.txt` and `native-replay` in the harness: detached Edit-mode traces repeated identically in two runs; insertion, lookup, bracketing, removal and boundary tables matched.
- `out/relay-coverage/rotation-studio`: Studio 0.751.0.7511598 Edit-mode SetKeys isolation, all 12 rows repeated across two runs and server/client controls; `SetKeys({ RotationCurveKey })` raised `Variant cast failed` and `InsertKey` succeeded.
- `out/relay-coverage/rotation-isolate`: prior detached probe fixtures and evidence documenting the documented `SetKeys` array shape versus the Studio 0.751 rejection.
- `out/relay-coverage/rotation-followup`: prior Rook-only synthetic fixtures covering negative fractional times, Constant and Cubic modes, shortest-arc wrap, mixed modes, invalid arguments, removal counts and negative controls.
- `out/relay-coverage/rotation-play`: immutable Studio 0.751.0.7511598 Play traces from ordinary server and client scripts repeated twice.
  It pins `SetKeys` rejection with `Variant cast failed`, error wording and preserved state, empty-curve `nil`, NaN and boolean times, non-`CFrame` key value fallback, removal edges, measured tangents, Constant/Linear/Cubic sampling and negative controls.
- `out/relay-coverage/rotation-play/native.log` and the rerun after the repair: all RotationCurve rows match the Studio expected traces; the only remaining diffs are the paired FloatCurve control rows in `client/probes/setkeys_error_state` and `server/probes/setkeys_error_state`.

## Verification

The focused Rook test run covers key construction and default tangent getters, insertion order and replacement, 0-based insertion indices, `Length`, copies, failed `SetKeys` state preservation, empty-array clearing, index rounding and offset, time bracketing, each interpolation mode, shortest-arc wrap, measured tangent samples, empty-curve `nil`, NaN and boolean time arguments, non-`CFrame` constructor fallback, removal edges and the invalid inputs.

- `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline -j 3 -p rook-lua-characters --lib animation::rotation_curve`: 8 passed, 0 failed (further checks and total in the ticket notes).
- `cargo xtask conformance run --dir $HARNESS_ROOT/out/relay-coverage/rotation-play`: 6 passed, 2 failed; both remaining failures are the paired FloatCurve control rows in `setkeys_error_state` listed under Known limits.
- The results and exact counts are recorded on Desk ticket BE-244.
