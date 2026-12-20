# FloatCurve and FloatCurveKey

Not yet checked against Studio: written on 2026-12-19 from creator-docs, the API dump and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference or Approximation.

`FloatCurve` is an `Instance` holding a sorted list of `FloatCurveKey` values, one numerical value per time. `FloatCurveKey` is a datatype value, not an Instance.
The implementation lives in `rook_lua`'s `types::float_curve` (the datatype), `methods::animation::float_curve` (the curve's keys and sampling), `properties::float_curve` (`Length`) and `tests::animation::float_curve`.

## Members

Creator Hub documents these seven methods and the `Length` property on `FloatCurve`; the API dump declares the same seven methods plus `Length`.

| Member | Behavior |
| --- | --- |
| `Length` | Number of keys. |
| `GetKeyAtIndex(index)` | Copy of the 1-based key at `index`. |
| `GetKeyIndicesAtTime(time)` | Two 1-based indices bracketing `time`. |
| `GetKeys()` | Copy of every key, in time order. |
| `GetValueAtTime(time)` | Sampled value, or nil when the curve has no key. |
| `InsertKey(key)` | Adds or replaces at the key's time; returns `{added, index}`. |
| `RemoveKeyAtIndex(start, count?)` | Removes up to `count` keys from `start`; returns how many. |
| `SetKeys(keys)` | Replaces every key from an array; returns how many were kept. |

## Stored state

- The keys are runtime state kept by instance id, as Path2D keeps its control points; they are not a DOM property.
  `Length` reads that state, and a write to `Length` is left to the stored property, so it does not change the keys (Inference: the Creator Hub page marks it ReadWrite without saying what a write does).
- `InsertKey` keeps the list sorted by ascending time.
  A key at an existing time replaces it and returns `{false, index}`; otherwise the key is inserted and it returns `{true, index}` (Confirmed: Creator Hub describes replacement; Inference: the index is 1-based and names the inserted key).
- `SetKeys` clears the old keys first, stable-sorts the new ones by time and collapses duplicated times (Confirmed: Creator Hub).
  Which duplicate survives is not documented; the later one in the caller's array replaces the earlier one, matching `InsertKey` (Inference).
- `RemoveKeyAtIndex` clamps to the available keys: a start outside `1..Length` or a non-positive count removes nothing and returns 0 (Inference: Creator Hub only says it removes `count` keys from `startingIndex`).
- A destroyed curve's keys are forgotten with the instance.
- Keys are not serialized and are not copied by `Instance:Clone` (Inference: they are runtime state; the API dump marks `Length` as saveable, not loadable).

## Sampling

- An empty curve returns nil from `GetValueAtTime` (Inference: the return type is `float?`, and Vector3Curve documents a channel with no key as nil; RotationCurve instead documents identity for an empty curve).
- Before the first key and after the last, the end values hold (Inference).
- In a segment the key on the left chooses the mode (Confirmed: Creator Hub):
  - `Constant` holds the left key's value until the next key's time.
  - `Linear` interpolates between the two values.
  - `Cubic` is a cubic Hermite spline from the left value and right tangent to the right value and left tangent, with the tangent scaled by the segment's time span.
- A tangent left nil evaluates as 0 (Confirmed: Creator Hub says an uninitialized tangent uses an effective value of 0).
  The same page also calls it "automatically computed", and a Vector3Curve example calls the result "auto tangents"; what an automatic tangent would be is unresolved, so the explicit 0 is used.
- At a key's exact time the segment starting at that key is used, so the sampled value is that key's value.

## GetKeyIndicesAtTime

Creator Hub gives the rule directly: the first index is the last key at or before `time`, or the lesser of 1 and the length when none is; the second is the first key at or after `time`, or the length when none is.
An empty curve therefore returns `{0, 0}`.

## FloatCurveKey

- `FloatCurveKey.new(time, value, interpolation?)` defaults `interpolation` to `Cubic` (Confirmed: Creator Hub; the 750 release note records the same default).
  Missing or unreadable `time` and `value` arguments read as 0, following the datatype-constructor convention in `Args::Num`.
- `Time`, `Value`, `Interpolation`, `LeftTangent` and `RightTangent` are readable; they are settable except as noted below.
- `LeftTangent` and `RightTangent` start nil.
- `RightTangent` can be set only while `Interpolation` is `Cubic`; otherwise it raises an error (Confirmed: Creator Hub).
- Setting `Interpolation` to a non-cubic mode clears `RightTangent` (Confirmed: Creator Hub).
- `LeftTangent` can be set on any key (Confirmed: Creator Hub).
- Keys compare equal when all five fields are equal (Inference).

## Known limits

- No Studio comparison was run for this ticket, so no observation is claimed as measured.
- The error wording for an out-of-range `GetKeyAtIndex`, for a non-cubic `RightTangent` write and for a bad interpolation value is Inference; the tests assert only that the call fails.
- Interpolation is evaluated in `f64`; the API declares `float`, and whether Studio stores keys as single precision is unresolved.

## Verification

`cargo test --locked -p rook-lua --lib float_curve` covers key construction and properties, insertion and replacement order, removal, `SetKeys` sorting and duplicates, index bracketing, invalid inputs, and independent numerical expectations for Constant, Linear and Cubic (smoothstep `0.15625 0.5 0.84375` with unset tangents, and `0.296875 0.625` with tangents `m0 = 1`, `m1 = 0` on a unit span).

Result on 2026-12-19: 6 passed, 0 failed, run in an isolated archive of `HEAD` plus these files.
The shared checkout's Rook test target did not compile at that time because other sessions' in-flight edits in `rook-dom`, `rook-lua` and `tests/camera.rs` were mutually inconsistent (unrelated `EditableMesh`, input-device and camera symbols); the shared lib target did compile.
Rerun the command in the shared checkout once those edits settle.
