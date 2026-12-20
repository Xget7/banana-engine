# Path2D curves

Not yet checked against Studio: written on 2026-12-18 from creator-docs
Path2D, the 2D paths guide and Rook's tests.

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
returns the 1-based point and raises `Control point index out of range`
when `index` is below 1 or past the end. `SetControlPoints(array)`
replaces all points (an empty array clears them); a non-table argument
is `invalid argument #1 to 'SetControlPoints' (table expected, got
<type>)`, and an entry that is not a `Path2DControlPoint` raises
`Unable to cast <type> to Path2DControlPoint` without changing the
existing points. `InsertControlPoint(index, point)` inserts at 1-based
`index` (1 through count + 1), `UpdateControlPoint(index, point)`
replaces an existing point, and `RemoveControlPoint(index)` removes one;
a non-`Path2DControlPoint` point is the standard
`invalid argument #2 to '<name>' (Path2DControlPoint expected, got
<type>)`.

Each successful mutation fires `ControlPointChanged()` once.
A warning
(non-fatal, logged to output as a warning and leaving the points and
event count unchanged) is emitted for an out-of-bounds Insert/Update/
Remove index, for inserting or setting beyond 100 points:
`Path2D:<method> index out of bounds` / `... index out of range` /
`Path2D:SetControlPoints cannot have more than 100 control points`.
Creator-docs conflict between 50 in the mutator prose and the explicit
100 hard limit in `GetMaxControlPoints`; Rook follows the 100 limit
(Inference). `SelectedControlPointData` is absent from the pinned
0.744 reflection database (its `Path2DControlPoint` value type has no
stored property entry) and creator-docs mark it RobloxScriptSecurity;
game scripts keep `SelectedControlPointData is not a valid member of
Path2D "Path2D"`.
Calling methods on another class gives
`<name> is not a valid member of Frame "Frame"`, and a dotted call gives
`Expected ':' not '.' calling member function <name>`.

## Curve queries

Each pair of consecutive control points is one cubic Bezier section as
the 2D paths guide states: `P0` is the first position, `P1 = P0 +
first.RightTangent`, `P2 = second.Position + second.LeftTangent`, `P3`
is the second position, with `B(t) = (1-t)^3 P0 + 3(1-t)^2 t P1 +
3(1-t)t^2 P2 + t^3 P3`. `Closed` adds a final section from the last
point back to the first only when there are at least 3 points; with 2
points it changes nothing. `GetPositionOnCurve`, `GetPositionOnCurveArcLength`,
`GetTangentOnCurve` and `GetTangentOnCurveArcLength` raise `Path2D must
have at least 2 control points` when fewer exist. `t` is clamped to
[0, 1] (Inference; the docs only describe values in that range), and
sections share the parameter range equally.

`GetPositionOnCurve(t)` evaluates the x and y `UDim` scale and offset
components independently with the Bezier weights (offsets cast toward
zero through Roblox's integer conversion), so a path built from scale
UDim2s returns scale UDim2s and scaling a parent keeps the same
relative position. `GetLength()`, the tangent methods and
`GetBoundingRect()` resolve control points and tangents against the
nearest ancestor GUI container's `AbsoluteSize` in pixels (laying that
container out first; an unparented path resolves against 1 x 1).
Length
sums the section lengths with 8-point Gauss-Legendre integration;
arc-length queries map the target distance by bisecting the partial
length of the section.
Tangents return the derivative with respect to
the whole path parameter `t` in pixel space (multiplied by the section
count), not a unit vector (Inference); arc-length tangents evaluate
that derivative at the mapped parameter. `GetBoundingRect()` returns
the exact cubic extrema (endpoints plus derivative roots) expanded by
half of `Thickness` on each side, or a zero Rect with no control points;
one point gives its point expanded.

Code: `rook-lua`'s `api/methods/gui/path2d.rs` (`Paths`, methods and
curve math), wired in `api/methods/gui.rs`, `runtime/world.rs`
(`World.paths`, cleanup in `forget_keeping_scripts`), `api/properties.rs`
(`Thickness` clamp) and `types/gui/udim.rs`.

Evidence, recorded 2026-12-18 for BE-230: before the change the probe
raised `Path2D:<name> is not implemented in Rook yet` for every listed
method (`out/be230-before.log`).
After the change:

- `cargo test -p rook-lua --lib tests::gui::path2d` passed 3 tests:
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
Next tests: compare curve samples, tangents, bounds and
warning/error text against Studio, then draw strokes and persist
control points.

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
