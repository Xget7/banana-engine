# Dragger

Error texts and call order were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `dragger_controls`).
Implemented from the Creator Hub snapshot
of 2026-12-18T21:25:37Z (`Dragger`, `AdvancedDragger` and `DraggerService`).
Placement, turns and collisions were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/interface-server`, probe `dragger_move`, client and server).
Walls, ceilings and slopes were compared with the `dragger_wall` probe of `studio-queue-5/input`.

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
  With a group of parts the ray misses what was added to Workspace in the same frame, until a frame ends or a query such as `Raycast` runs; with one part it hits it (measured, set `drag102`).
  A ray that hits nothing and is level or points up leaves the parts where the last move put them, for one part and for a group; before any move they stay where they are (measured, `be175-group-1226`, `verify-175-next`).
  A ray that hits nothing and points down from Y 0 or above takes the drag to X 0 and Z 0, whatever the grab point, and rests it on Y 0 (measured, `verify-175-next`, `next3`, `next4`, `be175-plane2`).
  After a ray has hit, one part takes that drop only if the ray starts no lower than the plane of the last hit surface, continued under the start of the ray; a hit on a wall sets no such height (measured, `be175-plane`, `be175-plane2`).
  A rising ray keeps that plane, and a drop clears it (measured, `be175-plane`, `be175-plane3`).
  A group takes the drop from under it (measured on a level floor, `be175-plane`).
  With no earlier placement, the mouse part's faces toward +X and +Z land on the grid there (measured on one part); where a face is half a step off, the side chosen is Inference.
  After a hit has placed one part, the drop keeps the rotation it has, turns included, moves it by whole grid steps in X and Z toward 0, halves away from 0, and rests its bounding box on Y 0 (measured, `be175-drop`).
  A further miss leaves it there, and with snapping off the drop is as before a placement (Inference).
  A single part then rests on the highest part under its footprint, including one that can't collide, can't be queried or is invisible (measured, `next4`).
  Parts whose bottom is below the top of the dragged part where the drag started count; one that only touches it there does not (measured, `next6`).
  The first falling miss of a drag settles which parts count (measured, `be175-snapshot`, `be175-snapshot2`, one part).
  Later misses read those again where they are, and drop for the rest of the drag one that no longer counts.
  A part that arrives afterwards is ignored until the next `MouseDown`.
  Studio also lifts past a further part met on the way up (`next6`, `next7`, `next8`); no rule fits those captures, and Rook does not do it.
  A tilted part counts up to the top of its bounding box, which is higher than Studio's contact (Inference).
  A group is only lifted out of parts it would overlap, so it stays under a part that only one part's lift would reach (measured, `next3`).
  A falling ray from below Y 0 moves nothing, before a move or after one (measured on one part, `next4`, `be175-plane3`; a group is Inference).
  A slightly rising miss moved one part 10 studs along the floor in `verify-175-next`, which Rook does not do.
- Break-free: the distance from the grabbed point to the ray, measured at
  closest approach, must exceed half the grid increment.
  Below that the
  drag stays pending and nothing moves.
- On the first move past the threshold the drag becomes active: the
  joints tying dragged parts to the rest of the geometry are disabled
  (their `Enabled` values are remembered), and each part's CFrame is
  recorded as the base of the drag.
- The parts rest on the hit surface, and the grabbed point follows the ray at the height it has there (measured).
- A single part is turned by the smallest rotation that lays its nearest face flat on the surface (measured on a slope).
  Where two faces are equally near, the first of its Right, Top, Back, Left, Bottom and Front faces goes on the surface (measured on 45 degree floors and walls, `be175-face`, `be175-rank`).
  Studio tells faces apart that 44.999 degrees separates, and Rook takes alignments within eight `f32` rounding steps as equal (the width is Inference).
  When a face of one part is exactly halfway between two grid lines, it takes the lower one along the surface's axes (measured on flat floors, `be175-half`).
  At 45 degrees a drop often aims near such a half, and there Studio's choice changes when the whole scene moves (measured, `be175-half`), so it is rounding that Rook does not reproduce.
  Groups keep their rotation (Inference).
- With `DraggerService.LinearSnapEnabled` the mouse part is snapped across the surface so that its faces fall on the `LinearSnapIncrement` grid of the surface part, never along the normal (measured).
  A group dragged over a flat part rests its mouse part on that face, then rises until no part of the group overlaps another part, off the vertical grid.
  This was measured on one floor and on two adjoining slabs, level and with the neighbour 0.5 studs lower or higher (Studio 0.751.0.7511605, 2026-12-28).
  Without a `DraggerService` in the place the increment is 1 stud and snapping is on (Inference).
- A surface facing down takes no drop as the first move of a drag: the parts stay where they are and `AxisRotate` does nothing (measured on a flat ceiling, `interface-input`, `be175-control`, `be175-support`).
  Once a hit or a drop to the origin has moved one part, a ceiling takes it from below and `AxisRotate` turns it there (measured, `be175-control`, `be175-support`; tilted ones are Inference).
  A group goes back to where the drag started (Inference).
- A group moves rigidly by the same displacement.
  On a face square to the world axes its mouse part is snapped across X and Z on the world grid, whatever the grab point: the hit point is rounded first, halves away from 0, then the part's face toward +X or +Z, halves toward the rounded hit from where the part is (measured, `next4`, `next5`, `next7`).
  A half with no direction goes up (measured only at positive coordinates).
  On a tilted face that points up the group's mouse part is snapped across X and Z the same way, and Y is then the lowest at which every dragged part clears the face's plane, whichever way the ray runs (measured on two cubes at 30, 45 and 75 degrees, `be175-tilt`).
  At 75 degrees Studio rests them 0.012 studs lower than that.
  The height of a group dropped on a wall is not modelled.
  A level or rising ray that hits a wall does not move a group, square to the face or oblique, while a falling ray does, down to 0.05 studs over 20 (measured before any move, `angles175`, `walls175`).
  After an earlier move the group stays where that move put it (Inference).
  A slope of 30, 45 or 75 degrees and a wall do the same under a rising, oblique rising or level ray (measured in two sessions, `be175-slope`), and a single part is unmeasured.
  Studio's first move of a group does not see a surface that was created in the same step and never queried or stepped (measured, `studio-queue-14/closing`, `dragger_group_fresh`); Rook sees it, so `dragger_group`, `dragger_group_why`, `dragger_group_first` and the two-part drag of `dragger_wall` are declared differences.
  Its third move at heights 0 and 5 lifts the group to y 11 because the captured place already held two walls there (`studio-queue-17`, `dragger_group_third`); with them Rook answers the same.
- One part that would overlap another on a face that points up rests on top of the part it last rested on, while that part is still under the new place, at that part's present height (measured on level boxes, `be175-control`, `be175-support`, `be175-history`).
  With no such part, or when it would still overlap there, the part stays where it was, as on a drag's first move and after a drop to the origin.
  Once a move is refused this way, later blocked moves are refused too until the part is placed again (measured, `be175-refused`).
  A dragged terrain support, a tilted one and one that can't collide are Inference.
- Otherwise parts that would overlap others are lifted until they clear: a single part by 0.1 along the surface normal, a group by a grid step in Y (measured).
  A group dropped to the origin instead rises to the top of what it would overlap (measured on a 0.2 stud plate, `be175-plane`, `be175-plane2`, `be175-turn2`).
  Parts in a `WorldModel` are not collided with (measured).
  A part with `CanCollide` off counts, whether or not it can be queried, for one part and for a group (measured on level boxes, `be175-nocollide`).
  A turn still passes through it (Inference).
  If 64 steps don't clear them, the parts stay where they were (Inference).
  `DraggerService.CollisionsEnabled = false` skips the check.

## AxisRotate

- `AxisRotate(axis)` does nothing without an active drag, before
  `MouseDown` and before a moving `MouseMove` alike (measured).
- After a miss took one part to the origin it does nothing until a ray hits again; a group still turns (measured, `be175-turn2`, `be175-plane2`).
- The optional `Axis` argument is `X` (default), `Y` or `Z`, and turns the parts 90 degrees.
- A single part turns about its center, in the frame of the face it rests on: `Z` about the normal, `Y` about the face's back direction and `X` about their cross product (measured).
  The back direction is the surface part's +Z on its top and bottom and its +Y on its sides.
- A group turns about world X, world Y or world −Z for `Z`, through the center of the parts' combined bounds (measured, `studio-queue-5/input`, `dragger_wall`).
- The surface the parts rest on never refuses a turn (measured).
  A turn that would overlap any other part leaves the parts as they were (Inference).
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

`rook-lua-space/src/api/methods/world_drag.rs` holds the Dragger state, the
grid and collision helpers, the joint hold and release, and the four
methods. `rook-lua-space/src/tests/dragger.rs` holds the regression tests.

## Limits

The break-free distance is Inference from the documentation.
Collision avoidance and surface placement use each part's oriented box,
not the exact part shapes.
Terrain is met at its solid voxel surface, not at its `Size` box, and water does not block.
A captured group drag against a wall ended far from the ray in Studio and no rule explains it, so groups on walls are unsettled.
In `verify-175-next` every two-part drag onto a wall ended on top of it, at a distance from the wall that changed with the part chosen as mouse part, while Rook rests the group against the face.
Group Y avoidance lifts instead of simulating a physical drop.
The Dragger creates no surface welds when a part comes to rest, so
`DraggerService.JointsEnabled` has nothing to switch.
`DraggerService` is not part of a Rook place unless the place has one, and
its Studio-only properties stay restricted.
Mouse, touch, VR and gamepad input are not distinguished: callers pass rays.
