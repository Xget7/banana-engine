# Fresh default ValueCurve

Checked against Studio Edit 0.751.0.7511598 on 2026-12-20 from the harness relay-coverage cycle 5 traces, two independent runs that agree.
The Studio evidence is `out/relay-coverage/cycle5/run1` and `run2`, each with `cases/probes/value.luau` as the probe and `studio/value.txt` as the captured rows.
The general class behavior lives in [value-curve.md](value-curve.md); this guide records only what a fresh, untyped `ValueCurve` does.
Everything not in the measured rows below is marked Inference.

## Measured rows

The probe creates `Instance.new("ValueCurve")` and prints `Length/ValueType/GetValueAtTime(1)` for state, the return of each write, and `Time/Value` for `GetKeyAtIndex(0..3)`.
Both Studio runs returned:

```
empty true 0/nil/nil
set true 0
filled true 0/nil/nil
key0 true 0/nil
key1 true 0/nil
key2 true 0/nil
key3 true 0/nil
mixed true 0
afterMixed true 0/nil/nil
clear true 0
cleared true 0/nil/nil
reinsert true 0
final true 0/nil/nil
```

## What a fresh curve does

- A fresh `ValueCurve` has no value type: `Length` is 0, `ValueType` is nil and `GetKeys` is empty (Measured: `empty`).
- `SetKeys` with a non-empty array returns 0 and adds nothing, so `Length` stays 0 and `ValueType` stays nil (Measured: `set` then `filled`).
  The keys in that array were numbers with `Linear` interpolation, so `SetKeys` does not use the first key to give an empty curve a type.
- `SetKeys` with mixed value types also returns 0 and changes nothing (Measured: `mixed` then `afterMixed`).
- `SetKeys({})` returns 0 (Measured: `clear`), and the curve is still empty (Measured: `cleared`).
- `GetKeyAtIndex` on the empty curve returns a default key for indices 0, 1, 2 and 3 (Measured: `key0` to `key3`).
  Each default key has `Time` 0 and `Value` nil.
  The earlier cycle 4 capture measured the same default key's `Interpolation` as `Enum.KeyInterpolationMode.Constant`.
- `InsertKeyValue` still adds nothing: the length of its returned array is 0 (Measured: `reinsert`), and the curve stays empty (Measured: `final`).
- `GetValueAtTime` returns nil at every time on the empty curve (Measured: `empty`, `filled`, `afterMixed`, `cleared` and `final` all sample time 1 as nil).

## Typed curves

A script cannot give a Studio curve a value type, so Studio has no measurable typed `ValueCurve` from this probe.
Rook still keeps the typed behavior for a curve that already has keys: insertion and replacement, `SetKeys` replacement and clearing, removal, index lookup, bracketing and sampling all work once the first key exists.
The Rook tests reach that state with an internal fixture that stores typed keys directly, the same state a loaded or internally populated curve would have, rather than through a script call.
The typed expectations are Inference for Studio because the probe could not produce one.

## Known limits

- Only the rows above were measured.
  Whether a refused `SetKeys` prints a warning is unknown, because the probe's `log` captures returned values and not warnings.
- Indices 0, 1, 2 and 3 were measured on the empty curve; other indices returning the same default key is Inference.
- The typed behavior, including an out-of-range `GetKeyAtIndex` on a non-empty curve, is Inference for Studio.
- Whether Studio stores key times and values as single precision is unresolved.
- `ValueType` strings follow `typeof`; the empty curve's `"nil"` is measured through the property default.

## Verification

`cargo test --offline --locked -j 3 -p rook-lua-characters --lib value_curve` covers the fresh-default refusals, the default key at indices 0 to 3, the empty-curve answers, and typed curves seeded internally for insertion order, replacement, mixed-type refusals, `SetKeys` replacement and clearing, removal, index bracketing and Constant, Linear and Cubic sampling.

The exact cycle 5 probe was replayed through `cargo --offline --locked xtask conformance run --filter probes/be534_value --observe` as a temporary private case and matched both Studio runs on all 13 rows.

Result on 2026-12-20, shared checkout: the `value_curve` filter is 10 passed, 0 failed (8 ValueCurve tests and 2 CompositeValueCurve tests); the full `rook-lua --lib` run was 701 passed, 0 failed.
