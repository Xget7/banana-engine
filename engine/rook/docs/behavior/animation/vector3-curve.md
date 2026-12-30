# Vector3Curve

Not yet checked against Studio: written on 2026-12-20 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`Vector3Curve` is an `Instance` that groups three `FloatCurve` children, one per axis.
The implementation lives in `rook_lua_characters`'s `methods::animation::vector3_curve` and `tests::animation::vector3_curve`; it keeps no state of its own.

## Members

Creator Hub documents these four methods, and the API dump declares the same four.

| Member | Behavior |
| --- | --- |
| `GetValueAtTime(time)` | Samples the X, Y and Z channels at `time`; an array of three entries, nil where a channel is missing or has no key. |
| `X()` | The first `FloatCurve` child named `X`, created empty and parented when none exists. |
| `Y()` | The same for `Y`. |
| `Z()` | The same for `Z`. |

## Channels

- A channel is a direct child that is a `FloatCurve` **and** is named after the axis (Confirmed: Creator Hub says "the first child instance of type FloatCurve named `X`").
  A child of another class with that name is ignored, and so is a `FloatCurve` named `X` that is parented elsewhere (Inference from the wording).
- Names are matched case-sensitively (Inference: instance names are case-sensitive).
- With several matching children the first in child order wins (Confirmed: "the first child instance").
- A created channel is named for its axis and parented to the `Vector3Curve`, so it appears in `GetChildren()` and is destroyed with its parent (Inference: Creator Hub says "child" and the example keeps it as a child).
- Repeated calls return the same instance while it stays a matching child (Confirmed: the method "returns" the curve).
- `X`, `Y` and `Z` take no arguments; extra arguments are ignored, as for other Luau methods.
  A dot call without `self`, or with another instance as `self`, raises `Expected ':' not '.' calling member function <name>` (measured Rook behavior for method dispatch).

## Sampling

- Each channel is sampled exactly as `FloatCurve:GetValueAtTime` samples a curve, through the shared sampler (Confirmed: the channels are `FloatCurve`s; the Creator Hub example calls the result cubic interpolation with auto tangents).
  Constant holds the left value, Linear interpolates, and Cubic is a Hermite spline with the left key's right tangent and the right key's left tangent, 0 when nil.
- The result is a Luau array of three entries in X, Y, Z order.
  A missing channel, or one with no key, leaves its entry nil (Confirmed: Creator Hub).
- Before the first key and after the last, the end values hold, so `math.huge` returns the last values and `-math.huge` the first (Inference, inherited from the FloatCurve sampler).
- A NaN time returns nil for all three channels (Inference: creator-docs does not define it, and NaN is unordered against every key, so it is treated as matching no key rather than indexing the key list).
- `GetValueAtTime` does not create a missing channel (Confirmed: Creator Hub says a missing curve is evaluated as nil).

## Known limits

- No Studio comparison was run for this ticket, so no observation is claimed as measured.
- The array shape with nil holes (whether Studio sets all three indices, or how `#` behaves) is not measured; the tests read each index individually.
- Whether Studio accepts a non-finite time, and what it returns, is unmeasured; the infinity and NaN behavior above is Inference.
- The exact error wording for a bad time argument is Inference; the tests assert only that the call fails.
- Channel keys are `FloatCurve` runtime state, so they are not serialized or copied by `Instance:Clone`; the children themselves are ordinary instances and do clone.

## Verification

`cargo test --locked -p rook-lua-characters --lib vector3_curve` covers channel creation, reuse, first-match and class filtering, sampling of three independent channels with nil entries, end values, infinity and NaN, clearing a channel, and the invalid calls.

Result on 2026-12-20 in the shared checkout with `CARGO_TARGET_DIR=out/integration-only`: the three Vector3Curve tests pass (a `curve`-filtered run is 19 passed, 0 failed, including the existing FloatCurve, MarkerCurve and Path2D curve tests).
Before the implementation the same tests failed with `Vector3Curve:X is not implemented in Rook yet` and `Vector3Curve:GetValueAtTime is not implemented in Rook yet`.
The integration into the shared animation registry was applied for the run and is delivered as `out/BE291.patch`; the shared files themselves were left as they were found.
Several earlier attempts did not compile because other sessions were concurrently editing `rook-dom`, `rook-gui` and `rook-lua` content files; the recorded run succeeded once those edits settled.
No Studio comparison was run, so the Studio half of the acceptance criteria stays open.
