# Drag detectors

Not yet checked against Studio.
Implemented from the Creator Hub snapshot
of 2026-12-18T21:25:37Z (`DragDetector` and the `DragDetectorDragStyle`,
`DragDetectorResponseStyle` and `DragDetectorPermissionPolicy` enums) and
verified by Rook tests only.

## Picking and events

- A left press over a world part finds an enabled `DragDetector` that is a
  direct child of the part or of its nearest `Model` ancestor.
  A press GUI
  takes does not start a drag.
  Picking uses the client's click ray, so
  invisible non-colliding ghost parts pass through as they do for
  `ClickDetector` clicks.
- `DragStart` receives the dragging `Player`, the world cursor `Ray`, the
  current `Camera` CFrame as `viewFrame`, a `hitFrame` at the hit point with
  the camera's rotation (Inference), the clicked `BasePart`, `nil` for the
  optional VR frame, and the keyboard mode-switch state. `DragContinue`
  receives the player, ray, view frame, `nil` VR frame and mode-switch
  state; `DragEnd` receives the player.
- With `RunLocally = false` (default), the client sends the press, moves and
  release to the server, which runs events, callbacks and motion and
  replicates the changed scene.
  With `RunLocally = true`, the client runs
  events, callbacks and motion on its own copies and nothing is sent to the
  server.
- Losing window focus, pressing Escape, releasing the left button and
  leaving the session end an active drag with `DragEnd` when the detector
  still exists.
  Disconnecting a gamepad does not cancel a mouse drag.
  Destroying the target or detector clears the drag without moving it
  further; a destroyed detector also restores any part it anchored.

## Reference frame, axes and limits

- `GetReferenceFrame()` returns a `ReferenceInstance` `Attachment`'s world
  CFrame, a `ReferenceInstance` `PVInstance`'s pivot, or the parent part or
  model's pivot, in that order.
  Missing or invalid references fall back to
  the parent pivot, and a detector without a part or model parent reads the
  identity CFrame.
- `DragFrame` is the target pivot relative to the reference frame.
  It starts
  at that relative pose and is updated before each `DragContinue`.
- `Axis` defaults to the world Y axis and `Orientation` to `(0, 0, 0)`;
  changing either updates the other. `SecondaryAxis` defaults to `(0, 0, 1)`
  and is the orientation's Z axis (Inference from the Attachment analogy).
  `WorldAxis` and `WorldSecondaryAxis` rotate those axes by the reference
  frame.
  The database leaves these computed properties at zero, so
  `rook-dom` overrides their defaults.
- `MinDragTranslation` and `MaxDragTranslation` clamp each dimension of
  `DragFrame.Position` when that dimension's maximum is greater than its
  minimum. `MinDragAngle` and `MaxDragAngle` clamp `RotateAxis` rotation the
  same way.

## Drag styles

- `TranslateLine` follows the detected axis through the grab point;
  `TranslatePlane` intersects the cursor ray with the plane perpendicular to
  the axis through the grab point; `TranslatePlaneOrLine` and
  `TranslateLineOrPlane` switch with the keyboard modifier
  (`KeyboardModeSwitchKeyCode`, default `LeftControl`);
  `TranslateViewPlane` uses the current camera look vector as the plane
  normal; `BestForDevice` uses `TranslatePlaneOrLine` for mouse input.
- `RotateAxis` turns the target around its pivot on the detected axis using
  the cursor angle in the perpendicular plane.
- `RotateTrackball` rotates the target from the cursor vector around the
  view-facing plane through its pivot.
  The radial pull and roll factors
  are not applied.
- `Scriptable` calls `SetDragStyleFunction`'s function with the world
  cursor `Ray`.
  A returned `CFrame` is the desired world pivot; `nil` leaves
  the target unmoved.
  Errors and wrong return types log an error and leave
  the target unmoved.
- `AddConstraintFunction` chains functions from the highest priority to the
  lowest; each receives and returns the proposed `DragFrame` relative to
  the reference frame.
  Disconnecting the returned connection removes it.
  Errors and non-CFrame returns log and keep the current proposal.

## Response and permission

- `Geometric` moves anchored targets exactly and anchors unanchored targets
  for the drag, restoring them on release. `Custom` updates `DragFrame`
  without moving the target. `Physical` treats anchored targets as
  `Geometric` and pushes unanchored assemblies toward the target with a
  per-frame spring impulse capped by `MaxForce`, `MaxTorque` and
  `Responsiveness`; `ApplyAtCenterOfMass` chooses between the center of mass
  and the grab point.
  The physical response is an approximation, not a
  Studio comparison.
- `PermissionPolicy` denies `Nobody`, allows `Everybody`, and for
  `Scriptable` calls `SetPermissionPolicyFunction`'s function with the
  player and clicked part.
  Only boolean `true` allows a drag; a missing
  function, error, `nil` or other return value denies it.
- `Enabled = false` denies new drags.
  Changing the detector to disabled or
  destroying it during a drag ends the drag.
- `RestartDrag()` recaptures the reference frame and current target pivot,
  resets `DragFrame`, and takes the style, axis and modifiers for later
  moves from the current properties.
  Calling it with no active drag does
  nothing.

## Code

`rook-lua-space/src/api/methods/world_drag.rs` holds callback registration,
reference resolution, motion, constraints, limits, responses and active
drags. `rook-lua-space/src/calls/space.rs` wraps those operations for the
engine. `rook-engine/src/bridges/input/drag.rs` tracks the client's held
drag and queues server messages; `bridges/input/world.rs` picks the
detector; `events.rs` routes press, move, release, focus loss and Escape;
`session/host/{client,server}.rs` carry the messages.

## Limits

Mouse input only: touch, VR and gamepad cursor dragging are not implemented,
and the gamepad and VR modifier KeyCodes are not read.
Hit-frame orientation is Inference.
Constraint return values other than
CFrames and script errors are logged as Rook text.
`DragFrame` change signals dispatch after the `DragContinue` handler in the
same input call.
Trackball factors are ignored.
Physical response uses an approximate spring
and does not simulate Roblox's drag constraint forces exactly, and a
`RunLocally` physical drag on a client only moves what that client's physics
simulates.
No Studio comparison exists yet.
