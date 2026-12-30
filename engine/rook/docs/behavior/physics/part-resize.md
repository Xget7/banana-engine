# BasePart:Resize

Measured in Studio Edit 0.751.0.7511598 on 2026-12-20 against headless Rook.
The automated tests run offline.

## Declaration

Creator Hub declares `BasePart:Resize(normalId: NormalId, deltaAmount: int): boolean`, and the deprecated `BasePart:resize` with the same parameters.
The pinned reflection database agrees: both members take `deltaAmount` as `int`.
`BasePart.ResizeIncrement` is documented as 1 and as 2 for a TrussPart.

## Rounding

Studio converts `deltaAmount` to the declared integer before it checks the increment, the limits or the truss rules.
The conversion rounds to the nearest integer with a tie going away from zero.

| Given | Used |
| --- | --- |
| -2.5 | -3 |
| -1.5 | -2 |
| -0.99 | -1 |
| -0.5 | -1 |
| -0.49 | 0 |
| 0.49 | 0 |
| 0.5 | 1 |
| 0.99 | 1 |
| 1.5 | 2 |
| 2.5 | 3 |

A rounded delta of 0 returns `false` and leaves `Size` and `CFrame` unchanged.
So a delta of 0.5 acts like 1, and -0.5 acts like -1, while 0.49 acts like 0 and is refused.

Rook performs the same conversion in the `Resize` Lua binding with the standard `f64::round`, which rounds halves away from zero, and leaves the physics code's increment check, limits and truss rules unchanged.
The deprecated `resize` alias shares that binding.

## Size, position and limits

- The part moves by half the rounded delta along the face normal, even when `Size` stops at a limit, so the requested face lands where asked and the opposite face only stays put while the size can follow.
- `Size` on the resized axis follows the current size plus the rounded delta, clamped to 0.001 through 2048.
- A TrussPart keeps a 2-stud cross section around its longest axis (X before Y before Z on a tie) and its span is capped at 512.
  Every face is accepted, and the measured increment is 1 even though Creator Hub documents 2 for a truss.
- A resize blocked by an overlapping collidable part, or refused by the increment check, changes nothing.

## Evidence

- The cycle 13 probe resizes Part, WedgePart and TrussPart on Right, Bottom and Front by -5, -2, -1, 0, 1, 2 and 3 at a rotated CFrame.
  All 63 lines match Studio, and all opposite faces stay fixed.
- The cycle 14 probe adds -1.5, -0.99, -0.5, -0.1, 0.1, 0.5, 0.99, 1.5 and 2.5 on Right, plus three repeated -5 and 5 resizes from Size 2 and 2047.
  All 45 lines match Studio, including the minimum, maximum and truss cap.
- Regression tests: `cargo test -p rook-lua-space --lib tests::base_part`.
  The fractional case is `resize_rounds_fractional_deltas_away_from_zero`; it failed before the binding change and passes after it.
  The full `rook-physics` and `rook-lua` suites pass.

## Argument conversion on 2026-12-20

The server and client captures in the harness under
`out/relay-coverage/world-batches/physics-play` show that both
`Resize` and `resize` reject a nonnumeric string with
`Unable to cast string to int`.
The `part_surface_resize` and
`part_inertia` probes also measured string and Array conversion failures
for Vector3 arguments.
Rook now uses the shared cast diagnostics.
Numeric strings remain outside the captured inputs.

## Limits and Inference

- No new Studio run was made here; the Studio values are the recorded 0.751.0.7511598 baselines, printed to thousandths.
- Deprecated `resize` is assumed to round like `Resize`; its fractional input was not separately recorded.
- Deltas large enough to leave the exact integer range, and the exact conversion of NaN or infinity, are unmeasured; non-finite input is refused.
- Collision blocking, `CanCollide` bypass, weld reseating, and destroyed parts are unchanged and covered by the existing tests.
- The truss axis tie order and the 512 cap come from the existing `truss_size` model.

## Read-only part properties

Rook works these out when a script reads them (creator-docs; not measured).

- `ExtentsCFrame` is the part's `CFrame` and `ExtentsSize` its `Size`.
- `Mass`, `CenterOfMass` and `CurrentPhysicalProperties` come from the part's shape, material and `CustomPhysicalProperties`.
- `SpecificGravity` is the density of the part's material relative to water.
- `ResizeIncrement` is 2 for a TrussPart and 1 for the others, and `ResizeableFaces` holds the faces `Resize` can move.

`CurrentPhysicalProperties` does not consider a MaterialVariant.
The queued harness probe `part-properties/part_derived` measures all of them.
