# CompositeValueCurve component association

Checked against Studio Edit 0.751.0.7511598 on 2026-12-20 from the harness relay-coverage cycle 5 and cycle 6 traces, two independent runs that agree in each cycle.
The cycle 5 evidence is `out/relay-coverage/cycle5/run1` and `run2`, each with `cases/probes/composite.luau` as the probe and `studio/composite.txt` as the captured rows.
The cycle 6 evidence is `out/relay-coverage/cycle6/run1` and `run2`, each with `cases/probes/binding.luau` as the probe and `studio/binding.txt` as the captured rows.
The general ValueCurve behavior lives in [value-curve.md](value-curve.md); this guide records only component association, retyping and loaded-binding limits.

## Measured rows

### Manual children and retyping (cycle 5)

The probe creates `Instance.new("CompositeValueCurve")`, sets `CurveType` to `Vector3`, then parents three `FloatCurve` children, names them `X`, `Y` and `Z`, inserts one key in each and prints `GetChildren()/GetComponentCurves()/GetValueAtTime(1)`.
It then retypes to `Vector2`, back to `Vector3`, clears the children and destroys the curve.
Both Studio runs returned:

```
empty true 0/0/nil
X true 1/0/nil
Y true 2/0/nil
Z true 3/0/nil
retype true 3/0/nil
restore true 3/0/nil
cleared true 0/0/nil
```

The child count grows to three and stays three through retyping (Measured).
Every `GetComponentCurves()` result is empty and every sample is nil (Measured).

### Naming orders and clones (cycle 6)

The binding probe repeats the three keyed `X`, `Y` and `Z` children twice, once with each child named before it is parented and once with it parented before it is named.
Each pass prints the curve's state, clones it and prints the clone's state.
Both Studio runs returned:

```
nameFirsttrue true 3/0/nil
clone true 3/0/nil
nameFirstfalse true 3/0/nil
clone true 3/0/nil
```

Both naming orders leave three children and zero components (Measured).
Cloning such a curve keeps the children and still returns zero components and nil samples (Measured).

## What serialization carries

- `CompositeValueCurve` has `CurveType` as its only own serialized property: an enum of `CompositeValueCurveType`, read-write, can load and save (Evidence: pinned API data and the local Creator Hub declaration).
- `FloatCurve` serializes `ValuesAndTimes` as a hidden, non-scriptable binary string and exposes `Length` as a read-only, non-serialized count (Evidence: pinned API data).
- No property names a component role, stores a component reference or links a child to a parent component (Evidence: the same property list).
- The only serialized association between a composite curve and its components is therefore the ordinary instance tree, a direct child `FloatCurve` with a component name (Inference: no place containing a `CompositeValueCurve` was available to inspect).
- The Studio probes parent, name and clone children at runtime, so they measure runtime-created children only and do not establish what a loaded curve does.

## Rook model

- Script-created children never become components, whether they are named before or after parenting, keyed or not, or copied by `Instance:Clone`.
- A `CompositeValueCurve` present in the DOM when a DataModel's runtime starts, as from loading a place or model, binds its direct `FloatCurve` children whose names match the loaded `CurveType` component names, in child order.
  A child of another class with a component name is not bound, and a nested curve is not a component.
- When several bound children share a name, the first in child order is the component.
- Retyping changes only the names looked up, and only among the bound instances.
  A type whose component names match no bound child returns no components, while names shared by two types such as `X` and `Y` keep the same instances.
- A bound child is returned only while it is still a direct `FloatCurve` child of the curve and its current name matches the component.
  Detaching, reparenting or renaming removes it from the result of `GetComponentCurves()`, and restoring the parent and name returns the same bound instance.
- `GetComponentCurves()` returns the matching bound components in the documented order and creates none.
- `GetValueAtTime(time)` returns nil when no bound component matches or when `time` is NaN.
  Otherwise it samples each bound component and composes the value; a missing component and a component with no key both count as 0.
- Bindings are runtime state, not copied by `Instance:Clone`, so a clone of a loaded curve is unbound in Rook (Inference; unmeasured in Studio).

The cycle 5 and cycle 6 probes give Rook the same rows as Studio:

```
empty true 0/0/nil
X true 1/0/nil
Y true 2/0/nil
Z true 3/0/nil
retype true 3/0/nil
restore true 3/0/nil
cleared true 0/0/nil
nameFirsttrue true 3/0/nil
clone true 3/0/nil
nameFirstfalse true 3/0/nil
clone true 3/0/nil
```

## Limits

- Studio returned no components for runtime-created children in both naming orders, after key insertion, through retyping and in clones (Measured).
- The serialized property list does not explain that result, because it holds no binding state (Inference).
- Unmeasured in Studio: a curve loaded from a place or model with components, a curve parented into a DataModel before or after creating children, whether `GetComponentCurves()` ever creates a component in this build, partial binding, retyping or cloning a loaded bound curve, and a NaN time.
- Rook binds curves only at runtime start from a loaded DOM, which covers place and model loading.
  Instances added to a running DataModel by `SerializationService:DeserializeInstancesAsync` or `InsertService` are not bound, and Rook does not load `FloatCurve` keys from `ValuesAndTimes`, so keys on loaded children must be inserted or set before sampling.
- Rook returns nil for a NaN time, which is Inference from the same choice in `Vector3Curve`; its guard also keeps a populated bound curve away from the sampler.
- The default `CurveType` is `NumberRange` (Measured in Studio and stored in the API data).

## Verification

`cargo test --offline --locked -j 3 -p rook-lua-characters --lib composite_value_curve` covers the default type and absence of creation for every curve type, repeated calls, both manual naming orders, retyping, clones, class filtering, duplicate names, invalid times and the NaN guard.
It also loads curves through `rook_formats` binary save and load before starting the runtime, then covers every composed value shape, loaded class filtering, first duplicate, retyping, detaching and partial components.

On 2026-12-20 in the shared checkout, before the change the two manual-child tests failed with the old populated rows and after the change all 5 composite tests passed.
The full `rook-lua --lib` run was 779 passed, 0 failed, and `cargo fmt -p rook-lua -- --check` was clean.
A native replay of the exact cycle 5 `composite.luau` and cycle 6 `binding.luau` probes through `xtask conformance run --observe` matched all 7 and 4 Studio rows respectively, recorded under `out/relay-coverage/be536-manual-children/native`.
