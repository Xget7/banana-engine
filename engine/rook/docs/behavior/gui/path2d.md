# Path2D curves

Written on 2026-12-18 from creator-docs Path2D, the 2D paths guide and
Rook's tests, then corrected against the Studio differential recorded
on 2026-12-20.

A `Path2D` is created under any `GuiObject` or collector (it may sit
inside Folders).
Its stored visual properties already read their
defaults and are scriptable: `Closed` false, `Thickness` 1 (clamped to
[0, 100] on writes and in queries), `Visible` true, `ZIndex` 1,
`Color3` black.
Rook does not draw Path2D strokes yet; control-point
queries work whether `Visible` is true or false, as creator-docs
describe.
Control points are runtime state per DataModel in
`World.paths` (`Paths`); they are not cloned or saved to places yet.

## Control points and failures

`GetMaxControlPoints()` returns 100. `GetControlPoints()` returns an
array of `Path2DControlPoint` copies in order; `GetControlPoint(index)`
returns the 1-based point and raises `Path2D:GetControlPoint() at index 9
access out of bounds` when `index` is below 1 or past the end (measured).
A fractional index rounds to the nearest integer before the bounds check
(`GetControlPoint(0.5)` returns point 1), measured in Studio on
2026-12-20; Rook applies the same conversion to Insert, Update and Remove
(Inference). `SetControlPoints(array)`
replaces all points (an empty array clears them); a non-table argument
is `Unable to cast <kind> to Array`, and an entry that is not a `Path2DControlPoint` raises
`Variant cast failed` (measured on 2026-12-22) without changing the
existing points. `InsertControlPoint(index, point)` inserts at 1-based
`index` (1 through count + 1), `UpdateControlPoint(index, point)`
replaces an existing point, and `RemoveControlPoint(index)` removes one;
a non-`Path2DControlPoint` point is the standard
`Unable to cast <kind> to Path2DControlPoint`.

Each successful mutation fires `ControlPointChanged()` once.
A warning
(non-fatal, logged to output as a warning and leaving the points and
event count unchanged) is emitted for an out-of-bounds Insert index, and for
inserting or setting beyond 100 points (Inference):
`Path2D:<method> index out of bounds` / `... index out of range` /
`Path2D:SetControlPoints cannot have more than 100 control points`.
Creator-docs conflict between 50 in the mutator prose and the explicit
100 hard limit in `GetMaxControlPoints`; Rook follows the 100 limit
(Inference).
Reading or writing `SelectedControlPointData` raises `The current thread cannot read 'SelectedControlPointData' (lacking capability RobloxScript)` or `cannot write`, from the security the API dump and creator-docs declare (Inference, see [Member access](../scripting/member-access.md)).
Calling methods on another class gives
`<name> is not a valid member of Frame "Frame"`, and a dotted call gives
`Expected ':' not '.' calling member function <name>`.

## Curve queries

Each pair of consecutive control points is one Bezier section.
`P0` is the first position and `P3` the second.
A section with both tangents zero is a straight line in Studio
(a two-point path with no tangents reaches 25 of 100 at t = 0.25, not
the 15.6 a zero-derivative cubic gives), so Rook interpolates it
linearly.
A section with exactly one nonzero tangent is a quadratic in Studio,
controlled by the handled endpoint plus that tangent
(`C = P0 + first.RightTangent` or `C = P1 + second.LeftTangent`),
measured on 2026-12-20 for an outgoing handle (see the cycle 12 section
below); the incoming-only case is Inference.
Only a section with both tangents nonzero is the cubic the 2D paths
guide describes: `P1 = P0 + first.RightTangent`,
`P2 = second.Position + second.LeftTangent` and
`B(t) = (1-t)^3 P0 + 3(1-t)^2 t P1 + 3(1-t)t^2 P2 + t^3 P3`.
`Closed` adds a final section from the last
point back to the first only when there are at least 3 points; with 2
points it changes nothing. `GetPositionOnCurve`, `GetPositionOnCurveArcLength`,
`GetTangentOnCurve` and `GetTangentOnCurveArcLength` raise
`Path2D:GetPositionOnCurve() attempting to query with zero segments`, each with
its own name, when fewer than 2 points exist (measured for the first three).
Once a section exists, every curve query also requires an ancestor
`GuiObject` or collector and raises `Attempting to use Path2D with
invalid parent` otherwise (measured for position queries; applied to
the tangent, length and bounds queries as Inference). `t` is clamped to
[0, 1] (Inference; the docs only describe values in that range), and
sections share the parameter range equally.

`GetPositionOnCurve(t)` evaluates the x and y components independently
with the Bezier weights.
Inside a parent with a nonzero `AbsoluteSize`,
each control-point component is normalized to scale first
(`scale + offset / size`) and the result is a pure scale `UDim2` with a
zero offset: a 400x200 Frame returns `0.125, 0, 0.15, 0` for an offset
point `(10, -10)`, measured in Studio on 2026-12-20.
On a zero-size axis
the `UDim` scale and offset are kept and the offset is cast toward zero
through Roblox's integer conversion, as measured in cycle 12.
`GetLength()`, the tangent methods and
`GetBoundingRect()` resolve control points and tangents against the
nearest ancestor GUI container's `AbsoluteSize` in pixels (laying that
container out first).
Length is found by halving each section in double precision: a span ends where the two chords through its middle are no more than 1e-5 pixels longer than its own chord, and adds those two chords plus a third of the difference (at most 16 halvings).
A section that folds back with its middle on the chord therefore reads shorter than it is: the quadratic (50, 100), (350, 100), (150, 100) is 250, the cubic (50, 100), (350, 100), (-50, 100), (150, 100) is 100, and the S-curve (50, 100), (110, 180), (290, 20), (350, 100) is 300 (measured).
The tolerance is inferred: every captured length agrees with it.
Arc-length queries follow the [stepped rule below](#arc-length-steps-and-bounds-on-2026-12-22).
Tangents return the derivative with respect to the section's own parameter in pixel space, not scaled by the section count and not a unit vector (measured).
Arc-length tangents evaluate that derivative at the mapped parameter. `GetBoundingRect()` returns
the exact cubic extrema (endpoints plus derivative roots) in screen
pixels, as [measured below](#arc-length-steps-and-bounds-on-2026-12-22).

Code: `rook-lua`'s `api/methods/gui/path2d.rs` (`Paths`, methods and
curve math), wired in `api/methods/gui.rs`, `runtime/world.rs`
(`World.paths`, cleanup in `forget_keeping_scripts`), `api/properties.rs`
(`Thickness` clamp) and `types/gui/udim.rs`.

Evidence, recorded 2026-12-18 for BE-230: before the change the probe
raised `Path2D:<name> is not implemented in Rook yet` for every listed
method (`out/be230-before.log`).
After the change:

- `cargo test -p rook-lua-interface --lib tests::gui::path2d` passed 3 tests:
  defaults and max/empty behavior; Set/Get/Insert/Update/Remove,
  `ControlPointChanged` counts, out-of-bounds and limit warnings with no
  mutation, bad argument/class/dotted errors, 100 allowed points and
  `SelectedControlPointData` denial; linear scaled path positions,
  length, tangents and bounds resolving and reflowing against a resized
  parent, thickness clamping, hidden path querying, closed 3-point loop
  length/bounds, multi-section sampling and the arch curve's derivative
  endpoints/arc-length midpoint, plus state cleanup.
- `cargo test -p rook-engine tests::gui::path2d` passed 1 test on two
  viewports (320x600 and 1920x1080): a Path2D under a scaled panel
  reflowed its length, bounding rect, sampled marker position and
  tangent when the panel resized, fired its event per update, stayed
  queryable while panel/path hidden and kept TextBox focus.
- Strict Clippy reports only a concurrent unrelated `rook-lua`
  `physics/movers.rs` match-arm lint; formatting passed for the changed
  files.

Limits: Path2D strokes are not rendered; control points are not
serialized to places or copied by Clone; whether Studio truncates or
rounds interpolated UDim2 offsets, normalizes tangents, clamps `t` or
logs warnings for invalid indices is Inference pending Studio 0.749+
comparison.
Next tests: compare tangent, bounds and warning/error text against
Studio, then draw strokes and persist control points.

## Distance inversion on 2026-12-19

The [arc length position query](https://create.roblox.com/docs/reference/engine/classes/Path2D#GetPositionOnCurveArcLength) needs the parameter that reaches the requested distance.
Scaling all control points by the same fraction made the old partial length proportional to the parameter.
A straight cubic with x(t) = 128t³ has total length 128 pixels.
At one eighth of its length, x must equal 16 and t must equal 0.5.
The old WASM build failed this case.
It also returned x = 59 at the midpoint of a symmetric 120-pixel arch whose midpoint is x = 60.

The solver now integrates speed over the interval from zero to the candidate parameter and stops when the distance agrees within single-precision tolerance.
The arch and straight path exercise the numeric API.
Stroke rendering, serialized control points and Studio tangent conventions remain separate checks.

## Studio differential on 2026-12-20

The cycle 10 relay comparison (harness `out/relay-coverage/cycle10`)
ran `parent` and `path` probes in Studio 0.751.0.7511598 Edit and in Rook.
Before the repair the two Path2D probes matched 37 of 52 observations.
Three kinds of mismatch remained:

- A detached `Path2D` returned curve positions in Rook, while Studio raised
  `Attempting to use Path2D with invalid parent` for every position and
  arc-length query.
- `GetControlPoint(0.5)` raised in Rook, while Studio returned point 1
  (its X offset 0); point 2 returned 100, so the index rounds rather than
  truncating.
- A zero-tangent two-point line at t = 0.25 returned 15 in Rook (a cubic
  with zero end derivatives) and 25 in Studio (uniform along the line).

The repair rounds index arguments, requires an ancestor GUI container for
curve queries, and evaluates a section with two zero tangents as a straight
line while any nonzero tangent keeps the cubic.
Replaying the identical probe files with `cargo xtask conformance run
--observe` matched every logged row of both Studio captures, ignoring only
the version and run headers.
`cargo test --locked --offline -j 3 -p rook-lua-interface --lib tests::gui::path2d`
passed 4 tests and `cargo test --locked --offline -j 3 -p rook-engine
tests::gui::path2d` passed 1 test.
The tests add controls for the rounded index and the detached parent error.

Limits: the interpolation evidence is one sample per query on a single
zero-tangent section; tangents, bounds and length on a detached path were
not measured, nor were sections with only one zero tangent.
Stroke rendering, serialized control points and play contexts remain
unverified.

## One-handle sections on 2026-12-20

The cycle 12 Studio capture (harness `out/relay-coverage/cycle12/run1`,
probe `cases/probes/curve.luau`, Studio 0.751.0.7511598 Edit) measured a
two-point path whose first point has only a `RightTangent` and whose
second point has none, for handles of 10, 50 and 100 pixels.
Its positions lie on the quadratic with `C = P0 + RightTangent`, not on
the cubic through `P1 = P0 + right` and `P2 = P3`: with a 50-pixel
handle, t = 0.5 is (50, 25) rather than (68, 18), and the tangents at
t = 0 and t = 1 are (100, 100) and (100, -100) rather than (150, 150)
and (0, 0).
A zero handle still gives the uniform line and two handles still give
the cubic.

Rook now classifies each section: both tangents zero is a line, exactly
one nonzero is a quadratic, both nonzero is a cubic.
`GetPositionOnCurve` applies the quadratic weights directly to the UDim
scale and offset components, before the integer offset conversion.
The pixel-space queries (length, tangents, arc length and bounding
rect) elevate the quadratic exactly to a cubic
(`P1 = P0 + 2/3 (C - P0)`, `P2 = P3 + 2/3 (C - P3)`), which preserves
its position and derivative at every parameter, so the existing cubic
integration and extrema code needs no quadratic branch.

The 2026-12-19 distance inversion case was a one-handle section, so its
`x(t) = 128t^3` premise is now `x(t) = 128t^2`; the test checks the same
inversion property with the corrected function.

Evidence:
`cargo test --locked --offline -j 3 -p rook-lua-interface --lib tests::gui::path2d`
passed 5 tests (including `one_handle_sections_use_quadratic_curves`
for outgoing and incoming handles, two-handle cubic and zero-handle
line, with positions, tangents, arc length, length and bounds);
`-p rook-engine tests::gui::path2d` passed 1 test; the full `rook-lua`
lib suite passed 747 and `rook-engine` 282.
Replaying the cycle 10 `parent` and `path` captures and the cycle 12
`curve` capture against their Studio traces with
`cargo xtask conformance run --dir <folder> --filter probes` passed 3
of 3 (harness `out/relay-coverage/cycle12-be230-followup/replay.log`),
and `scripts/fixtures/path2d.luau` runs with no errors through
`cargo xtask run-headless`.

On 2026-12-20, two independent native replays matched Studio Edit
0.751.0.7511598 on all 40 incoming and 40 outgoing position and tangent
observations per run, including the zero-handle controls.
The 52 earlier
parent and path observations also matched in both runs.
The incoming
captures are in the harness under `out/relay-coverage/cycle12/validation`
and the native traces under `out/relay-coverage/cycle12/be230-{1,2}`.

The probes used offset coordinates.
Scale components, tangent conventions
outside these samples, stroke rendering, serialized control points and
play contexts remain unverified.

## Sized Frame conversion on 2026-12-20

The cycle 14 relay capture (harness `out/relay-coverage/cycle14`) ran two
Path2D probes inside a 400x200 Frame: `run1/cases/probes/path.luau` with
mixed scale and offset control points, and
`validation/run1/cases/probes/pure.luau` with offset-only points.
Studio 0.751.0.7511598 Edit returned pure scale coordinates with a zero
offset for every `GetPositionOnCurve` sample, while Rook returned the
control points' scale and offset unchanged: `path` pos11 was
`125,0,150,0` in Studio and `100,10,200,-10` in Rook, and `pure` pos11
was `25,0,-50,0` against `0,10,0,-10`.
Before the repair all 15 position rows of each probe mismatched (30 of
30); tangents already matched (30 of 30), and the lengths matched except
`path` length3 and `pure` length2/3.

The repair normalizes every control-point `UDim` component to scale
(`scale + offset / size`) before the Bezier weights when that axis of the
nearest GUI container has a nonzero `AbsoluteSize`, and returns a zero
offset.
On a zero-size axis it keeps the scale and offset and truncates
the offset, which preserves the cycle 12 measurement (`pos32 25,18` for a
50-pixel handle).
Evaluating in normalized space also keeps the fractional
offset Studio uses: `path` pos32 is `102,134`, not the `102,139` that
normalizing the already-truncated `UDim2` gives.

Evidence:

- Red/green test `path2d_position_converts_to_scale_in_sized_parent`
  (`rook-lua`): it failed first with Rook's `0,10,0,-10` rows and passes
  after the repair, covering the `pure` line samples, a one-handle
  quadratic and a zero-size Frame that keeps `0,10,0,-10` / `0,35,0,15`.
- `cargo test --locked --offline -j 3 -p rook-lua-interface --lib tests::gui::path2d`
  passed 6 tests; the full `rook-lua` lib suite passed 753;
  `-p rook-engine tests::gui::path2d` passed 1.
- Replaying the two probes against the saved Studio traces in
  `out/relay-coverage/cycle14-be230-followup` (harness, `replay.log`)
  matches all positions and tangents.
  The probe cases still report
  failures for the length rows below.

Lengths were checked separately from positions: `GetLength` stays in pixel
space and did not change with this repair.
Its 8-point Gauss-Legendre
integration overestimates the true arc length of these sections by up to
0.4%: `path` length3 is 411153 against Studio's 409514 (409.514 computed
independently), `pure` length2 is 100381 against 100318 (100.318) and
length3 135232 against 135141 (135.141).
These residuals are reported, not
repaired here.

Limits: only `GetPositionOnCurve` was measured in a sized Frame; the
arc-length position query uses the same conversion as Inference, as do
one axis at zero size while the other is sized.
Tangent, length and bounds
conventions outside the captures, stroke rendering, serialized control
points and play contexts remain unverified.

## Bounded adaptive length on 2026-12-20

The cycle 14 followup left three `GetLength` rows above Studio: `path`
length3 411153, `pure` length2 100381 and length3 135232 against 409514,
100318 and 135141.
Those are the exact arc lengths: a 100,000-chord
polyline of the same control points gives 409.5141, 100.3183 and
135.1413.
The single 8-point Gauss-Legendre rule over a whole section
loses accuracy when the speed varies sharply, as it does for a one-handle
quadratic whose control point lies close to the chord.

Length now integrates each section's speed in double precision with a
bounded adaptive rule.
The 8-point Gauss-Legendre estimate on an interval
is compared with the sum of the two half intervals; the interval is split
until they agree within `1e-9 * (1 + length)` or 12 splits deep.
The
recursion cap bounds the work on a cusp or a degenerate section, and the
accepted value is the finer half-interval sum.
Straight sections keep
their exact length because their speed is constant, and the arc-length
mapping still bisects the partial length with the same single-precision
stopping tolerance, so its parameterization is unchanged apart from the
more accurate distances.

Evidence:

- `path2d_length_matches_dense_polyline` (`rook-lua` tests) is an
  independent numerical control with no hardcoded lengths: it compares
  `GetLength` against a 2400-chord polyline built from
  `GetPositionOnCurve` for a line (also checked against the exact
  Euclidean distance), a one-handle quadratic, a near-cusp quadratic, a
  two-handle cubic and a closed three-point loop, and checks each
  arc-length query by walking that polyline to the returned point.
- `cargo test --locked --offline -j 3 -p rook-lua-interface --lib tests::gui::path2d`
  passed 7 tests and `-p rook-engine tests::gui::path2d` passed 1.
- The six saved Studio captures replay exactly (`cargo xtask conformance
  run --dir out/relay-coverage/cycle14-be230-length --filter probes`):
  cycle 10 `parent` and `path`, cycle 12 `curve` and validation
  `incoming`, cycle 14 `path` and validation `pure`; 6 passed, 0 failed
  (`replay.log`).
  The three length rows print 409514, 100318 and 135141.

Residuals: the tolerance, the depth cap and evaluating
`GetPositionOnCurve`-equivalent positions in single precision bound how
small an error the control can detect; a section with an exact cusp relies
on the depth cap rather than a formal error bound.
Stroke rendering,
serialized control points, play contexts and tangent or bounds conventions
outside the captures remain unverified.

## Arc length steps and bounds on 2026-12-22

The `path2d_curve` probe (harness
`out/relay-coverage/world-batches/ui-runtime-play`, Studio 0.751.0.7511598
Play) sampled a two-handle cubic in a 400x200 Frame at the screen's corner.

- `RemoveControlPoint` and `UpdateControlPoint` with an index out of bounds
  raise `Path2D:<name>() at index 99 access out of bounds` (measured).
- With no points `GetBoundingRect` runs from the lowest to the highest
  single-precision number (measured).

The rules below also explain every row of `path_shapes` in `out/relay-coverage/studio-queue/input-state` (same Studio, client and server), which adds a near-cusp quadratic, a folded line, a true cusp, several sections, thicknesses and a turned, offset Frame.

- An arc-length query takes 32 classic Runge-Kutta steps of du/ds = 1/speed from the start of the section that holds the distance, over the exact section length and without a clamp (measured).
  The steps fall short of the end where the speed drops, and run past it after a cusp: a cusp cubic from x = 50 to 250 reads x = 599.8 at t = 1.
- A straight section maps distance exactly, as the cycle 10 captures need.
- `GetBoundingRect` takes the Frame's last layout, so a Size written in the same step doesn't count (measured).
- A container that has never been laid out is laid out by the first query (measured).
- The top bar inset is added on the client, and on the server only for a ScreenGui that ignores it, so the server's rectangle does not move when `IgnoreGuiInset` is set (measured).
  The curve turns with the Frame about its center (measured).
- The bounds grow on each side by half the Thickness plus 0.5, and by nothing at Thickness 0 (measured).
- The bounds are in screen pixels: 58 below the Frame's own coordinates under a ScreenGui on a client, and level with them on the server (measured).
- Where the steps reach no finite parameter, as from a start with zero speed, Rook inverts the exact length instead (Inference).

Two rows of `path2d_curve` in `out/relay-coverage/studio-queue/interface-server` still differ in the third decimal: the arc-length tangent at t = 1 is (-50.036, 5.407) in Studio and (-50.038, 5.406) in Rook, and one component at 0.75 is 428.405 against 428.406.
The parameter there differs by about 1e-6, which a rounding step inside Studio's single-precision arithmetic would give, and no variant tried reproduces it.
Single-precision steps over a length halved until two chords add no more than 0.001 reproduce both rows, but that tolerance loses the turn of the measured near-cusp section (250 rather than 260), so it isn't Studio's rule.
