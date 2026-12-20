# RotationCurve

Not yet checked against Studio: written on 2026-12-20 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`RotationCurve` is an `Instance` holding a sorted list of `RotationCurveKey` values.
The implementation lives in `rook_lua`'s `methods::animation::rotation_curve`, with the key datatype in `types::rotation_curve` and the tests in `tests::animation::rotation_curve`.
The keys are runtime state, kept by instance id like `FloatCurve`'s, and are forgotten when the instance is destroyed.

## Members

Creator Hub documents these seven methods plus `Length`, and the API dump declares the same ones.

| Member | Behavior |
| --- | --- |
| `Length` | Number of keys. Read from the runtime key list; a write does not change it (Inference: Creator Hub marks it ReadWrite without saying what a write does). |
| `GetKeyAtIndex(index)` | A copy of the key at `index`; an index outside `1..Length` raises an error. |
| `GetKeyIndicesAtTime(time)` | Two indices bracketing `time` (see below). |
| `GetKeys()` | A Luau array with a copy of every key, in time order. |
| `GetValueAtTime(time)` | The rotation sampled at `time`, as a `CFrame?`. |
| `InsertKey(key)` | Inserts or replaces a key; returns `{added, index}`. |
| `RemoveKeyAtIndex(startingIndex, count?)` | Removes up to `count` keys from `startingIndex`; returns how many were removed. |
| `SetKeys(keys)` | Replaces every key; returns how many remain. |

## Keys

- A key is a `RotationCurveKey`: `Time`, `Value` (a `CFrame`), `Interpolation`, `LeftTangent` and `RightTangent`.
- `RotationCurveKey.new(time, cframe, interpolation?)` defaults `Interpolation` to `Enum.KeyInterpolationMode.Cubic`.
  `Time` defaults to `0`, `Value` to `CFrame.identity`, and both tangents start unset (`nil`).
- `RightTangent` can only be set on a cubic key and raises otherwise; changing a key away from cubic clears it.
  `LeftTangent` can be set on any key, because the preceding segment may be cubic (Confirmed: Creator Hub).
- Keys are kept sorted by ascending time, with no two keys at the same time.
  `InsertKey` replaces the key at an equal time and returns `false` with the existing index; otherwise it returns `true` and the new index.
- `SetKeys` sorts a stable order by time and drops duplicates, keeping the later one (Confirmed: Creator Hub says sorted and removed stably; Inference: which duplicate survives).
- `GetKeyAtIndex` and `GetKeys` return copies: editing them does not change the curve.
- `GetKeyIndicesAtTime` returns the last key at or before `time` (or the lesser of `1` and the length), then the first key at or after `time` (or the length) (Confirmed: Creator Hub).
- `RemoveKeyAtIndex` returns `0` for a start outside `1..Length` or a count below `1`, and clamps a count past the end (Inference: Creator Hub only describes the normal path).

## Sampling

- Only the rotational part of each key's `CFrame` is used; the position is ignored, and `GetValueAtTime` returns a `CFrame` with zero position (Confirmed: Creator Hub).
- An empty curve is `CFrame.identity` (Confirmed: Creator Hub).
  Before the first key and after the last, the end rotations hold (Inference, as the `FloatCurve` sampler).
- `Constant` holds the left key's rotation.
- `Linear` is spherical linear interpolation between the two rotations (Confirmed: Creator Hub).
- `Cubic` is a Hermite spline over the shortest-arc angle between the two rotations, with the left key's `RightTangent` and the right key's `LeftTangent` as slopes in radians per second, `0` when unset (Inference: Creator Hub names a cubic Hermite spline and a tangent slope but no unit or parameterization).
- A NaN time returns the identity (Inference: creator-docs does not define it, and NaN is unordered against every key).

## Known limits

- No Studio comparison was run for this ticket, so no observation is claimed as measured.
- The tangent unit and the cubic parameterization above are Inference; Studio could use a different rotation spline.
- The exact error wording for an out-of-range index or a bad argument is Inference; the tests assert only that the call fails.
- `ValuesAndTimes` is marked unavailable in the engine inventory and is not implemented.

## Verification

`cargo test --offline --locked -j 3 -p rook-lua --lib rotation_curve` covers the key datatype, insert and replace ordering, `Length`, copies, removal, `SetKeys` sorting and duplicate removal, index bracketing, each interpolation mode, end values and the invalid inputs.
The results are recorded on Desk ticket BE-244.
