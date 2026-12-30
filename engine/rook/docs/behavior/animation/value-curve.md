# ValueCurve, ValueCurveKey and CompositeValueCurve

Checked against Studio Edit 0.751.0.7511598 on 2026-12-20 for a fresh default `ValueCurve` through the harness relay-coverage cycle 4 traces; written from creator-docs, the API dump and the local Creator Hub snapshot (updated 2026-12-18) otherwise, with everything else marked Inference.
The Studio evidence is `out/relay-coverage/cycle4/studio1` and `studio2` (two independent runs that agree) compared with `rook1/observed/curves` in the harness, plus the archived cycle 3 server probe that failed on nil arithmetic.

`ValueCurve` is an `Instance` holding a sorted list of `ValueCurveKey` values, each a time and an arbitrary supported value. `ValueCurveKey` is a datatype value, not an Instance. `CompositeValueCurve` is an `Instance` that groups named `FloatCurve` children, one per component of a non-unary value.
The implementation lives in `rook_lua`'s `types::value_curve` (the datatype) and `rook_lua_characters`'s `methods::animation::value_curve` (the curve's keys and sampling), `methods::animation::composite_value_curve` (component curves), `properties::value_curve` (`Length` and `ValueType`) and `tests::animation::value_curve` with `tests::animation::composite_value_curve`.

## ValueCurve and ValueCurveKey members

Creator Hub documents these eight methods and the `Length` and `ValueType` properties on `ValueCurve`; the API dump declares the same eight methods.
`ValueCurveKey` has the constructor `new(time, value, interpolation?)` and the properties `Time`, `Value`, `Interpolation`, `LeftTangent` and `RightTangent`.

| Member | Behavior |
| --- | --- |
| `Length` | Number of keys. |
| `ValueType` | The first key's type name, or `"nil"` when the curve has no key. |
| `GetKeyAtIndex(index)` | Copy of the 1-based key at `index`; a default `ValueCurveKey` on an empty curve. |
| `GetKeyIndicesAtTime(time)` | Two 1-based indices bracketing `time`; an array with no entries on an empty curve. |
| `GetKeys()` | Copy of every key, in time order. |
| `GetValueAtTime(time)` | Sampled value, or nil when the curve has no key or the sampled value is nil. |
| `InsertKey(key)` | Adds or replaces at the key's time and returns `{added, index}`; an untyped curve returns an empty array. |
| `InsertKeyValue(time, value, interpolation?)` | Builds a key and inserts it the same way; `interpolation` defaults to `Constant`. |
| `RemoveKeyAtIndex(start, count?)` | Removes up to `count` keys from `start`; returns how many. |
| `SetKeys(keys)` | Replaces every key from an array; returns how many were kept. It is the only script path that gives an empty curve a value type (Inference). |

## Stored state

- The keys are runtime state kept by instance id, as FloatCurve keeps its keys; they are not a DOM property.
  `Length` and `ValueType` read that state, and a write to either is left to the stored property, so it does not change the keys (Inference: Creator Hub marks `Length` ReadWrite and describes `ValueType` as read-only without saying what a write does).
- A curve's value type is the type of its first key; a curve with no key has none, and `ValueType` then reports `"nil"`.
  Studio 0.751 measured that `InsertKey` and `InsertKeyValue` refuse every key on such a curve: both return an array with no entries, `Length` stays 0 and `ValueType` stays nil.
  `ValueType` cannot be assigned from a script (`Unable to assign property ValueType. Property is read only`, measured).
  `SetKeys` is not gated on an existing type here, so it can type an empty curve; that path is Inference because Studio did not run it.
- `InsertKey` and `InsertKeyValue` keep the list sorted by ascending time.
  A key at an existing time replaces it and returns `{false, index}`; otherwise the key is inserted and it returns `{true, index}` (Confirmed: Creator Hub describes replacement; Inference: the index is 1-based and names the inserted key).
- `SetKeys` stable-sorts the array by time and collapses duplicated times, the later key replacing the earlier one (Confirmed: Creator Hub sorts and removes duplicates stably; Inference: which duplicate survives is not documented, and the later one matches `InsertKey`).
  On success the old keys are replaced and the new count is returned; `SetKeys({})` clears the curve and returns 0.
- `RemoveKeyAtIndex` clamps to the available keys: a start outside `1..Length` or a non-positive count removes nothing and returns 0 (Inference: Creator Hub only says it removes `count` keys from `startingIndex`).
- A destroyed curve's keys are forgotten with the instance, and keys are not copied by `Instance:Clone` (Inference: runtime state, and the API dump marks the properties saveable but not loadable).

## Value types

- Every key in one curve holds the same type, compared as `typeof` reports it: all number forms are `number`, and any Enum item is `EnumItem` (Inference: Creator Hub says the types must match without defining the comparison).
- A value is one of the types a property can store: boolean, number, string, Vector3, Vector2, CFrame, Color3, UDim, UDim2, NumberRange, NumberSequence, ColorSequence, Rect, BrickColor, Font or an Enum item.
  Tables, functions, threads and Instances are refused with a script error (Inference: Creator Hub says "any supported Luau type" and lists only storable types).
- `InsertKey` and `InsertKeyValue` refuse a key when the curve has no value type (measured) and when the key's type differs from the curve's existing type.
  A type mismatch prints a warning and returns `{false, -1}`; `SetKeys` prints a warning and returns 0 with the old keys unchanged (Confirmed: Creator Hub says a message is printed; Inference: the exact wording and that `SetKeys` keeps the old keys).
  The no-type refusal returns an empty array and prints nothing (measured return; the warning is Inference because the Studio capture does not show warnings).
- `ValueCurveKey.new` defaults `interpolation` to `Constant` (Confirmed: Creator Hub).
  Missing or unreadable `time` and `value` arguments read as 0 and nil.
- `RightTangent` can be set only while `Interpolation` is `Cubic`, and changing to a non-cubic mode clears it; `LeftTangent` can be set on any key (Confirmed: Creator Hub).
- Keys compare equal when all five fields are equal, with values compared by value (Inference).

## Sampling

- An empty curve returns nil from `GetValueAtTime` at every time (measured in Studio 0.751).
- A non-number time raises `Unable to cast string to float` for a string, which is how Studio casts the `float` parameter (measured for `GetValueAtTime`; applied to every time parameter here as Inference).
- Before the first key and after the last, the end values hold (Inference).
- In a segment the key on the left chooses the mode (Confirmed: Creator Hub):
  - `Constant` holds the left key's value.
  - `Linear` interpolates between the two values.
  - `Cubic` is a cubic Hermite spline from the left value and right tangent to the right value and left tangent, with the tangent scaled by the segment's time span.
- A tangent left nil evaluates as 0 (Confirmed: Creator Hub).
- A type that cannot interpolate holds the left value in every mode, so a string, boolean, Enum item, NumberSequence or ColorSequence curve behaves as `Constant` even when its key says `Linear` or `Cubic` (Confirmed: Creator Hub says non-numerical types revert to Constant; Inference: which types count as numerical).
- Interpolating types are number, Vector2, Vector3, CFrame, Color3, UDim, UDim2, NumberRange and Rect.
  Numbers and vector-like types interpolate each component; a CFrame interpolates its position and slerps its rotation by the segment fraction (Inference: Creator Hub gives no per-component rule, and a scalar tangent is applied to every component).
- At a key's exact time the segment starting at that key is used, so the sampled value is that key's value.
- A NaN time samples nil, because it is unordered against every key (Inference: creator-docs does not define it).

## GetKeyIndicesAtTime

Creator Hub gives the rule directly: the first index is the last key at or before `time`, or the lesser of 1 and the length when none is; the second is the first key at or after `time`, or the length when none is.
An empty curve returns an array with no entries (measured in Studio 0.751), not the `{0, 0}` the documented rule suggests.
The documented input clamp between 0 and the last key's time does not change either index.
`GetKeyAtIndex` on an empty curve returns a default key whose `Interpolation` is `Constant` (measured for index 1; returning it for every index is Inference).
An out-of-range index on a non-empty curve raises, which is Inference because Studio had no typed curve to index.

## CompositeValueCurve

- `CurveType` selects the animated value.
  The default is `NumberRange` (Measured: a fresh curve reads `Enum.CompositeValueCurveType.NumberRange`; the API dump stores the same default, and Creator Hub does not name one).
- `GetComponentCurves()` returns the existing direct `FloatCurve` children named for the components of `CurveType`, in the documented order, and creates none (Measured: a fresh curve returned no components for every `CompositeValueCurveType`; Creator Hub instead says missing curves are created, which Studio Edit 0.751 does not do).
  Only direct `FloatCurve` children count; a child of another class with the same name is not a component (Inference from the documented child type).
- Unclear measurement: Studio also returned no components for a manually parented `FloatCurve` named `X`, `Y` or `Z`, even after keys were inserted, and `GetValueAtTime` returned nil in those probes.
  That contradicts Creator Hub's statement that the named children drive the animation, so Studio may read an internal component list that scripted children do not populate.
  Rook scans the curve's children instead, which keeps real populated curves readable; the manual-child count and sample therefore still differ from Studio.
- The component names by `CurveType`:

| CurveType | Components, in order | Returned value |
| --- | --- | --- |
| `ColorRGB` | R, G, B | Color3 |
| `ColorHSV` | H, S, V | Color3 converted from HSV to RGB |
| `NumberRange` | Min, Max | NumberRange |
| `Rect` | MinX, MaxX, MinY, MaxY | Rect with Min (MinX, MinY) and Max (MaxX, MaxY) |
| `UDim` | Scale, Offset | UDim |
| `UDim2` | ScaleX, OffsetX, ScaleY, OffsetY | UDim2 |
| `Vector2` | X, Y | Vector2 |
| `Vector3` | X, Y, Z | Vector3 |

- `GetValueAtTime(time)` returns nil when no component curve exists (Measured: fresh curves returned nil).
  With at least one component it samples each component curve with FloatCurve's interpolation and combines them; a missing component counts as 0 (Confirmed: Creator Hub).
  A component curve with no key also counts as 0, because FloatCurve samples an empty curve as nil and nil is filled with 0 (Inference).

## Known limits

- CompositeValueCurve was compared in Studio Edit 0.751.0.7511598 on the harness cycle 4 probes: the default type is NumberRange, no components are created, and `GetValueAtTime` is nil with no components.
- Unclear for CompositeValueCurve: Studio returned no components even for manually parented FloatCurves named X, Y and Z with keys, so whether a curve with engine-created components would return them is unmeasured.
- Measured for a fresh `ValueCurve` in Studio 0.751: `InsertKey` and `InsertKeyValue` return an empty array and add nothing, `Length` stays 0, `ValueType` stays nil and is read-only, `GetKeys` is empty, `GetKeyIndicesAtTime` returns no entries, `GetValueAtTime` returns nil at every time, `GetKeyAtIndex(1)` returns a Constant default key, `RemoveKeyAtIndex(2)` returns 0, and `GetValueAtTime("invalid")` raises `Unable to cast string to float`.
- Unmeasured for ValueCurve: `SetKeys` on an untyped curve (kept working here), `GetKeyAtIndex` for other out-of-range indices (still an error here), whether a curve keeps its type after every key is removed (here it does not), and typed insertion and sampling, because a script cannot give a Studio curve a type.
- The error wording for an out-of-range `GetKeyAtIndex`, for a non-cubic `RightTangent` write and for a bad interpolation value is Inference; the tests assert only that the call fails.
- `ValueType`'s exact strings are Inference: they follow `typeof`, and the Studio default for an empty curve is stored as `"nil"` in the property defaults.
- Values are stored as runtime variants, so a table, function, thread or Instance value cannot be held; `ValueCurveKey.Value` for such a value raises an error instead of storing a reference.
- Interpolation is evaluated in f64; the API declares `float`, and whether Studio stores keys as single precision is unresolved.

## Verification

`cargo test --offline --locked -j 3 -p rook-lua-characters --lib value_curve` covers the key datatype and its properties, the fresh-default refusals and empty-curve answers that Studio measured, insertion and replacement order on a `SetKeys`-seeded curve, type refusals with their warnings, removal, `SetKeys` sorting and duplicates, index bracketing, invalid inputs, and independent numerical expectations for Constant, Linear and Cubic sampling (smoothstep `0.15625 0.5 0.84375` with unset tangents, and `0.296875 0.625` with tangents `m0 = 1`, `m1 = 0` on a unit span).
It also covers Vector3 and UDim2 linear interpolation and non-numerical fallback.

`cargo test --offline --locked -j 3 -p rook-lua-characters --lib composite_value_curve` covers the default type, the absence of component creation for every curve type, repeated calls, class filtering, populated-axis sampling for every documented shape and the invalid time.

Result on 2026-12-20, shared checkout: the `value_curve` filter is 9 passed, 0 failed (7 ValueCurve tests and 2 CompositeValueCurve tests); the full `rook-lua --lib` run was 698 passed, 0 failed.
Before the change, a minimal case observed `ValueCurve:GetKeys is not implemented in Rook yet` for the fallback dispatcher.
