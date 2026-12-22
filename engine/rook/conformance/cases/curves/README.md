# Curve diagnostics

Independent Luau probes for the `ValueCurve` and `CompositeValueCurve` differences between Studio and Rook.
Each case runs unchanged in Studio and in Rook.
`expected/curves/` stays empty because no exact case has a Studio Play server recording with a known signal mode.
The files under `observed/curves/` are Rook output, not baselines.

## Evidence

All Studio evidence below is from 0.751.0.7511598 and lives under `out/relay-coverage` in the harness repo.

| Capture | Side | Source | Use |
| --- | --- | --- | --- |
| `cycle4/studio1`, `studio2` | Edit | The 13 cases as they were on 2026-12-20 | Repeats agree, not pinned: Edit side, no signal mode |
| `cycle5`, `cycle6` | Edit | Other probes: `value`, `composite`, `binding` | Corroboration |
| `be536-play/run1`, `run2` | Server and client | The cycle 5 `composite` and cycle 6 `binding` probes | Corroboration |
| `go-studio-controls/run1`, `run2` | Server | Corrected diagnostics fixtures | Corroboration |
| `world-batches/curves-play/studio1`, `studio2` | Server and client | Other probes: `composite`, `keyframes` | Corroboration |

An expectation needs the exact case source, a Play server run, a recorded signal mode and two agreeing captures.
None of the 13 cases meets the side and signal mode requirements.

## Cases

| Case | Class | Question |
| --- | --- | --- |
| `value_curve_original_probe` | ValueCurve | Repeats the archived probe step by step, with a FloatCurve running the same inserts and samples as a control |
| `value_curve_ordering` | ValueCurve | Out-of-order inserts, duplicate-time replacement, samples between keys and removal |
| `value_curve_typed_vs_default` | ValueCurve | Number, Vector3, Color3 and string values with explicit Linear, then omitted interpolation |
| `value_curve_empty_and_single` | ValueCurve | Empty curve properties and samples, then one key sampled before, at and after |
| `value_curve_insert_key_vs_value` | ValueCurve | `InsertKeyValue` against `InsertKey` with the same keys, plus the default mode |
| `value_curve_controls` | ValueCurve | Linear inserts on a fresh curve, default keys and refused calls |
| `composite_original_probe` | CompositeValueCurve | Repeats the archived probe: default type, children, identity, X sample, composite sample and invalid time |
| `composite_default_type` | CompositeValueCurve | Default `CurveType`, default children and default sample |
| `composite_axis_order` | CompositeValueCurve | Component names, classes and order for every `CompositeValueCurveType` |
| `composite_empty_vs_filled_axes` | CompositeValueCurve | Vector3 with no keys, one filled axis and all axes, beside each child's own sample |
| `composite_fresh_vs_existing` | CompositeValueCurve | Component creation on a fresh curve against a pre-parented FloatCurve |
| `composite_retype` | CompositeValueCurve | Changing `CurveType` while keyed X, Y and Z children exist |
| `composite_controls` | CompositeValueCurve | A fresh ColorRGB sample, an existing stray child and invalid arguments |

## Coverage

- Ordering: `value_curve_ordering`, `composite_axis_order`, `composite_retype`.
- Typed versus default: `value_curve_typed_vs_default`,
  `value_curve_insert_key_vs_value`, `composite_default_type`.
- Empty and filled axes: `value_curve_empty_and_single`,
  `composite_empty_vs_filled_axes`, `composite_fresh_vs_existing`.
- Positive and negative controls: `value_curve_controls`, `composite_controls`
  and the FloatCurve control in `value_curve_original_probe`.

## Reconciliation on 2026-12-22

The archived cycle 4 sources were replayed twice in current Rook and compared with both Edit captures.
Details are in `out/relay-coverage/be526-reconcile` in the harness repo.

| Case | Edit capture | Rook against Edit | Source since cycle 4 |
| --- | --- | --- | --- |
| `value_curve_original_probe` | Complete | 21 of 21 | Unchanged |
| `value_curve_ordering` | Complete | 14 of 14 | Unchanged |
| `value_curve_typed_vs_default` | Complete | 5 of 5 | Unchanged |
| `value_curve_empty_and_single` | Complete | 9 of 9 | Unchanged |
| `value_curve_insert_key_vs_value` | Complete | 3 of 3 | Unchanged |
| `composite_axis_order` | Complete | 8 of 8 | Unchanged |
| `value_curve_controls` | Stopped at row 1 | Same error text | Rewritten |
| `composite_original_probe` | Stopped at row 5 | 4 rows and the error text | Rewritten |
| `composite_default_type` | Stopped at row 4 | 3 rows and the error text | Rewritten |
| `composite_empty_vs_filled_axes` | Stopped at row 1 | Same error text | Rewritten |
| `composite_fresh_vs_existing` | Stopped at row 1 | Same error text | Rewritten |
| `composite_retype` | Stopped at row 1 | Same error text | Rewritten |
| `composite_controls` | Stopped at row 1 | Same error text | Rewritten |

No measured value differs, so this pass changed no engine code.
The seven stopped cases indexed a component or sample that Studio does not return.
Their error row contained a chunk name and line that differ between hosts, so no recording of them could match.
The rewritten sources report absent components and samples as rows and run to the end.
The cycle 4 captures do not cover the rewritten sources.

## Pending Studio measurements

1. All 13 current sources on the Play server, twice, with the signal mode.
   This is the only step needed before the matching traces can become expectations.
2. `composite_controls` and `composite_original_probe`: the error for `CompositeValueCurve:GetValueAtTime("invalid")`.
   Rook raises `invalid argument #1 to 'GetValueAtTime' (number expected, got string)`, while the measured `ValueCurve` error is `Unable to cast string to float`.
3. `composite_controls`: the missing time error, and whether `CurveType = 5` reads back as `UDim2`.
4. `value_curve_controls`: the missing time error.
5. `composite_retype`: components after retyping to `ColorRGB` with X, Y and Z children.
   Only `Vector2` and `Vector3` were measured.

Typed `ValueCurve` sampling and populated `CompositeValueCurve` sampling cannot be reached from these cases, because a script-created curve stays untyped and unbound in Studio.
They need a saved place or model that already contains populated curves.
None of these may be filled from Rook output.

## Running

```sh
cargo run --locked --offline -j 3 --quiet --bin xtask -- conformance run --filter curves/ --observe
```

To record Studio, run `cargo xtask conformance record --filter curves/` in a Studio playtest twice.
Keep a trace under `expected/curves/` only when both recordings agree and the case ran to its last row.
Then compare it with `cargo xtask conformance run --filter curves/`.
Never copy an observed trace into `expected/`.
