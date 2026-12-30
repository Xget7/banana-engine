# EulerRotationCurve

Not yet checked against Studio: written on 2026-12-20 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`EulerRotationCurve` is an `Instance` that represents a rotation through three `FloatCurve` children, one per Euler angle.
The implementation lives in `rook_lua_characters`'s `methods::animation::euler_rotation_curve`; it keeps no state of its own beyond `RotationOrder`.
It reuses `Vector3Curve`'s channel lookup and `FloatCurve`'s sampler.

## Members

Creator Hub documents these five methods and `RotationOrder`, and the API dump declares the same ones.

| Member | Behavior |
| --- | --- |
| `RotationOrder` | Read-write `Enum.RotationOrder`, default `XYZ`. |
| `GetAnglesAtTime(time)` | Samples X, Y and Z; an array of three values, nil where a channel is missing or has no key. |
| `GetRotationAtTime(time)` | Composes the three angles in `RotationOrder`; a channel with no value counts as zero. |
| `X()` | The first `FloatCurve` child named `X`, created empty and parented when none exists. |
| `Y()` | The same for `Y`. |
| `Z()` | The same for `Z`. |

## Channels

- A channel is a direct child that is a `FloatCurve` **and** is named after the axis (Confirmed: Creator Hub says "the first child instance of type FloatCurve named `X`").
  A child of another class with that name, or a `FloatCurve` parented elsewhere, is ignored (Inference from the wording).
- With several matching children the first in child order wins (Confirmed: "the first child instance").
- A created channel is named for its axis and parented to the curve, so it appears in `GetChildren()` and is destroyed with its parent (Inference).
- Repeated calls return the same instance while it stays a matching child.

## Sampling

- Each channel is sampled exactly as `FloatCurve:GetValueAtTime` samples a curve, through the shared sampler: Constant holds, Linear interpolates, and Cubic is a Hermite spline with the left key's right tangent and the right key's left tangent, 0 when nil.
- `GetAnglesAtTime` returns a Luau array in X, Y, Z order, with nil entries left unset (Confirmed: Creator Hub).
- `GetRotationAtTime` treats a nil channel as zero and composes the rotation as `Enum.RotationOrder` says, using the same mapping as `CFrame.fromEulerAngles` (Confirmed: Creator Hub).
- A NaN time returns nil for all three channels, and therefore the identity rotation (Inference: creator-docs does not define it).
- `GetAnglesAtTime` and `GetRotationAtTime` do not create a missing channel.

## Known limits

- No Studio comparison was run for this ticket, so no observation is claimed as measured.
- The array shape with nil holes (whether Studio sets all three indices, or how `#` behaves) is not measured; the tests read each index individually.
- The exact error wording for a bad time argument is Inference; the tests assert only that the call fails.
- Channel keys are `FloatCurve` runtime state, so they are not serialized or copied by `Instance:Clone`.

## Verification

`cargo test --offline --locked -j 3 -p rook-lua-characters --lib rotation_curve` covers channel creation and reuse, class and parent filtering, sampling with nil channels, all rotation orders, empty channels as zero, and the invalid calls.
Result on 2026-12-20 in the shared checkout: 9 passed, 0 failed (3 of them EulerRotationCurve tests).
A `curve`-filtered run of the same suite is 28 passed, 0 failed, including the existing FloatCurve, MarkerCurve, Vector3Curve and Path2D curve tests.
No Studio comparison was run, so the Studio half of the acceptance criteria stays open.
The results are recorded on Desk ticket BE-178.
