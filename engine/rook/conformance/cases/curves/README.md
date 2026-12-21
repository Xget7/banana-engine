# Curve diagnostics

Minimal independent Luau probes for the two curve differences between the
archived Studio capture and the current Rook build.
Each case runs unchanged in Studio and in Rook.
`expected/curves/` stays empty until a Studio recording exists: the files
under `observed/curves/` are Rook output, not baselines.

## Evidence

- `out/relay-coverage/studio-diagnostics.json` in the harness repo, recorded in
  Studio 0.751.0.7511598, and the original probe
  `fixtures/relay-coverage/diagnostics.luau`.
- `out/relay-coverage/cycle3/comparison.tsv`, rows `server BE-290 value-curve`
  and `server BE-157,BE-180 composite-curves`.
- Studio failed `value-curve` at `diagnostics.luau:9` with
  `attempt to perform arithmetic (sub) on nil and number`.
  Line 9 is the `close` helper, so `ValueCurve:GetValueAtTime(1)` returned nil
  after two linear keys at times 0 and 2.
- Studio failed `composite-curves` at `diagnostics.luau:50`, the assertion
  that `GetComponentCurves()` returned three curves named X, Y and Z after
  `CurveType = Vector3`.
- The rebuilt WASM build passed both probes, so current Rook behavior is the
  other side of each difference.
- Both archived probes stop at the first assertion, so the exact Studio values
  beyond the failing expression are unknown.

## Cases

| Case | Class | Question |
| --- | --- | --- |
| `value_curve_original_probe` | ValueCurve | Repeats the archived probe step by step, with a FloatCurve running the same inserts and samples as a control |
| `value_curve_ordering` | ValueCurve | Out-of-order inserts, duplicate-time replacement, samples between keys and removal |
| `value_curve_typed_vs_default` | ValueCurve | Number, Vector3, Color3 and string values with explicit Linear, then omitted interpolation |
| `value_curve_empty_and_single` | ValueCurve | Empty curve properties and samples, then one key sampled before, at and after |
| `value_curve_insert_key_vs_value` | ValueCurve | `InsertKeyValue` against `InsertKey` with the same keys, plus the default mode |
| `value_curve_controls` | ValueCurve | A known-good linear sample and refused invalid calls |
| `composite_original_probe` | CompositeValueCurve | Repeats the archived probe: default type, children, identity, X sample, composite sample and invalid time |
| `composite_default_type` | CompositeValueCurve | Default `CurveType`, default children and default sample |
| `composite_axis_order` | CompositeValueCurve | Component names, classes and order for every `CompositeValueCurveType` |
| `composite_empty_vs_filled_axes` | CompositeValueCurve | Vector3 with no keys, one filled axis and all axes, beside each child's own sample |
| `composite_fresh_vs_existing` | CompositeValueCurve | Component creation on a fresh curve against a pre-parented FloatCurve |
| `composite_retype` | CompositeValueCurve | Changing `CurveType` after children exist, including reuse and leftover children |
| `composite_controls` | CompositeValueCurve | A known-good ColorRGB sample, an existing stray child and invalid arguments |

## Coverage

- Ordering: `value_curve_ordering`, `composite_axis_order`, `composite_retype`.
- Typed versus default: `value_curve_typed_vs_default`,
  `value_curve_insert_key_vs_value`, `composite_default_type`.
- Empty and filled axes: `value_curve_empty_and_single`,
  `composite_empty_vs_filled_axes`, `composite_fresh_vs_existing`.
- Positive and negative controls: `value_curve_controls`, `composite_controls`
  and the FloatCurve control in `value_curve_original_probe`.

## Current Rook observations

- ValueCurve accepts two number keys, reports `Length 2` and `ValueType number`,
  and samples 4 at time 1.
  The FloatCurve control samples 4 with the same keys.
- CompositeValueCurve defaults to NumberRange with children Min and Max.
  Vector3 returns X, Y, Z in that order, and an axis without keys samples as 0.
- `GetValueAtTime` with a string time raises
  `invalid argument #1 to 'GetValueAtTime' (number expected, got string)` for
  both classes.
- The exact lines are in `observed/curves/`.

## Pending Studio measurements

1. ValueCurve: does `InsertKeyValue` return true and leave `Length` at 2?
2. ValueCurve: which string does `ValueType` report after the inserts?
3. ValueCurve: what does `GetValueAtTime` return at -1, 0, 1, 2 and 3, and is
   only time 1 nil?
4. ValueCurve: does `InsertKey` behave differently from `InsertKeyValue`?
5. ValueCurve: does a FloatCurve with the same keys sample 4?
6. CompositeValueCurve: what is the default `CurveType`?
7. CompositeValueCurve: how many children, with which names, does
   `GetComponentCurves` return for a fresh Vector3 curve, and does a second call
   return the same instances?
8. CompositeValueCurve: which `CompositeValueCurveType` entries differ in
   count, name or order?
9. CompositeValueCurve: what does `GetValueAtTime` return for empty and
   partially filled axes?
10. CompositeValueCurve: what happens on `CurveType` changes and with a
    pre-existing child curve?

None of these may be filled from Rook output.

## Running

```sh
cargo run --locked --offline -j 3 --quiet --bin xtask -- conformance run --filter curves/ --observe
```

To record Studio later, run `cargo xtask conformance record --filter curves/`
in a Studio playtest, keep the result under `expected/curves/`, and compare it
with the observed trace.
Never copy an observed trace into `expected/`.
