# Dragger

Error texts and call order were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `dragger_controls`).
Implemented from the Creator Hub snapshot
of 2026-12-18T21:25:37Z (`Dragger`, `AdvancedDragger` and `DraggerService`).
Placement, turns and collisions were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/interface-server`, probe `dragger_move`, client and server).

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
  After a `MouseUp` the text is `Call to LuaDragger::mouseMove after mouseUp` (measured).
- The ray is cast against Workspace parts outside the drag, whatever its length (measured).
  Rook stops at 15,000 studs (Inference).
  A ray that hits nothing puts the parts back where the drag started (measured).
- Break-free: the distance from the grabbed point to the ray, measured at
  closest approach, must exceed half the grid increment.
  Below that the
  drag stays pending and nothing moves.
- On the first move past the threshold the drag becomes active: the
  joints tying dragged parts to the rest of the geometry are disabled
  (their `Enabled` values are remembered), and each part's CFrame is
  recorded as the base of the drag.
- The parts rest on the hit surface, and the grabbed point follows the ray at the height it has there (measured).
  With `DraggerService.LinearSnapEnabled` the mouse part's position is rounded to the `LinearSnapIncrement` grid across the surface, never along its normal (measured).
  Without a `DraggerService` in the place the increment is 1 stud and snapping is on (Inference).
- A group moves rigidly by the same displacement.
- Parts that would overlap others are lifted until they clear: a single part by 0.1 along the surface normal, a group by a grid step in Y (measured).
  If 64 steps don't clear them, the parts stay where they were (Inference).
  `DraggerService.CollisionsEnabled = false` skips the check.

## AxisRotate

- `AxisRotate(axis)` does nothing without an active drag, before
  `MouseDown` and before a moving `MouseMove` alike (measured).
- The optional `Axis` argument is `X` (default), `Y` or `Z`, and turns the parts 90 degrees.
- A single part turns about the grabbed point on it: `X` about world -X, `Y` about world +Z and `Z` about world +Y (measured on a floor).
  On a wall the axes may follow the surface, which no capture covers.
- A group turns about the world axis named, through the center of the parts' combined bounds (measured).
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

The break-free distance is Inference from the documentation, and so is every rule on a surface that isn't a floor.
Collision avoidance and surface placement use axis-aligned bounding boxes,
not the exact part shapes.
Group Y avoidance lifts instead of simulating a physical drop.
The Dragger creates no surface welds when a part comes to rest, so
`DraggerService.JointsEnabled` has nothing to switch.
`DraggerService` is not part of a Rook place unless the place has one, and
its Studio-only properties stay restricted.
Mouse, touch, VR and gamepad input are not distinguished: callers pass rays.
