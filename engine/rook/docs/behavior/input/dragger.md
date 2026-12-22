# Dragger

Error texts and call order were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `dragger_controls`).
Implemented from the Creator Hub snapshot
of 2026-12-18T21:25:37Z (`Dragger`, `AdvancedDragger` and `DraggerService`)
and otherwise verified by Rook tests only.

## The object and its state

- `Dragger` is a creatable helper `Instance` with no properties of its own.
  RbxStamper-style tools create one and feed it mouse data; it does not
  listen to input by itself.
- Each Dragger holds at most one drag. `MouseDown` opens it, `MouseMove`
  moves it, `MouseUp` closes it and `AxisRotate` turns it.
- `AdvancedDragger` is documented as the same implementation, but the
  pinned reflection gives it no methods of its own, so only `Dragger` is
  bound.

## MouseDown

- `MouseDown(mousePart, pointOnMousePart, parts)` requires `mousePart` to
  be a live `BasePart` that is a descendant of `Workspace`, a non-empty
  `parts` array of live `BaseParts` that contains `mousePart`, and a
  `Vector3` local point on `mousePart`.
- The grabbed world point is `mousePart.CFrame * pointOnMousePart`.
  Nothing moves yet: the part starts moving on a later `MouseMove` once
  the cursor passes the break-free threshold.
- A `mousePart` missing from `parts` raises `Mouse part needs to be in the
  list of drag parts when you call Dragger::MouseDown` (measured).
- A `mousePart` outside Workspace raises `Only Part objects in the Workspace
  should be passed to a Dragger:MouseDown function` (measured).
  Any other listed part outside Workspace, or that isn't a BasePart, raises
  the same (Inference).
- A second `MouseDown` on the same Dragger before `MouseUp` raises
  `Call to LuaDragger::mouseDown when already dragging` (measured).
- While a drag is open, camera mouse-pan is meant to be disabled.
  Headless
  Rook has no viewport camera pan driven by the Dragger, so there is
  nothing to disable here; the editor owns its camera.

## MouseMove

- `MouseMove(mouseRay)` must follow `MouseDown`, else it raises
  `Call to LuaDragger::mouseMove without mouseDown` (measured).
- The ray is cast against Workspace parts outside the drag, or against
  the Y = 0 ground plane when it hits nothing.
- Break-free: the distance from the grabbed point to the ray, measured at
  closest approach, must exceed half the grid increment.
  Below that the
  drag stays pending and nothing moves.
- On the first move past the threshold the drag becomes active: the
  joints tying dragged parts to the rest of the geometry are disabled
  (their `Enabled` values are remembered), and each part's CFrame is
  recorded as the base of the drag.
- Movement places the grabbed point at the cursor hit.
  With
  `DraggerService.LinearSnapEnabled` the target is rounded to the
  `LinearSnapIncrement` grid first.
  Without a `DraggerService` in the
  place the increment is 1 stud and snapping is on (Inference).
- A single part is then pushed out of the hit surface along its normal
  until its box touches it, which is the surface snap.
- A group moves rigidly by the same displacement.
  When a candidate
  overlaps other parts, it is lifted in Y by grid steps until it clears,
  and if 64 steps do not clear it the move is dropped and the parts stay
  where they were. `DraggerService.CollisionsEnabled = false` skips the
  check.

## AxisRotate

- `AxisRotate(axis)` does nothing without an active drag, before
  `MouseDown` and before a moving `MouseMove` alike (measured).
- The optional `Axis` argument is `X` (default), `Y` or `Z`, in world
  space, and turns the parts 90 degrees.
- A single part turns about the grabbed point on it.
  A group turns about
  the center of the dragged parts' combined bounds.
- The turn is refused when the result would overlap another part, leaving
  the parts as they were.
- After a turn the new poses become the base of later moves.

## MouseUp and lifecycle

- `MouseUp()` re-enables the joints and reseats their offsets to the pose
  the parts were dropped in, then clears the drag.
  Without a prior
  `MouseDown` it raises `Call to LuaDragger::mouseUp without mouseDown` (measured).
- Destroying the Dragger, or any dragged part, cancels the drag when the
  runtime collects the destroyed instance; the cleanup in `World::forget`
  reseats the surviving parts and re-enables the held joints.
- A `MouseMove`, `AxisRotate` or `MouseUp` that finds its mouse part
  destroyed cancels the drag and reports
  `... failed: the dragged parts no longer exist`.

## Error texts

Roblox documents only that these calls throw.
The texts marked measured are Studio's, the others are Rook's
own wording, and type errors use the shared argument messages
(`Argument 1 missing or nil`, `Unable to cast double to Vector3`).

## Code

`rook-lua/src/api/methods/world_drag.rs` holds the Dragger state, the
grid and collision helpers, the joint hold and release, and the four
methods. `rook-lua/src/tests/dragger.rs` holds the regression tests.

## Limits

No Studio comparison exists yet, so exact snapping, break-free and pivot
behavior is Inference from the documentation.
Collision avoidance and surface placement use axis-aligned bounding boxes,
not the exact part shapes.
Group Y avoidance lifts instead of simulating a physical drop.
The Dragger creates no surface welds when a part comes to rest, so
`DraggerService.JointsEnabled` has nothing to switch.
`DraggerService` is not part of a Rook place unless the place has one, and
its Studio-only properties stay restricted.
Mouse, touch, VR and gamepad input are not distinguished: callers pass rays.
