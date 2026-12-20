# Workspace physics status and outsider joints

Not yet checked against Studio: written from the local Creator Hub
snapshot on 2026-12-18 (reflection 0.744.0.7441077); the automated Rook
tests run offline.

## Workspace status methods

- `GetNumAwakeParts(): int` returns the number of BaseParts under Workspace
  that are physically active.
  Rook counts the members of unanchored
  assemblies its own world simulates whose Rapier body is awake; anchored
  parts, sleeping assemblies, parts outside Workspace and parts in a
  WorldModel are not counted.
  Approximation: a server's remote-owned
  assemblies are excluded instead of reflecting the owner's simulation.
- `GetPhysicsThrottling(): int` returns a percentage from 0 to 100.
  Rook
  never drops or slows physics time, so it returns 0.
- `GetRealPhysicsFPS(): double` returns the rate physics frames are
  simulated at.
  Rook reports the average frame rate from the frame deltas
  passed to `Physics::step`, averaged over at least 0.25 seconds, and 60
  before the first window closes.
  Approximation: Rook steps bodies
  internally at 240 Hz, so this reports the frame rate rather than the
  internal fixed-step rate.

## Outsider joints

Creator Hub documents the Studio Move tool's pair of methods.
Rook
implements them through `rook_physics::joints::surfaces` and
`api/methods/physics/workspace.rs`:

- `JoinToOutsiders(objects, jointType)` joins each BasePart in `objects`
  (and descendants of non-part entries) to touching Workspace parts that
  are not in the selection, by the same surface rules as `MakeJoints`.
  Two selected parts are never joined to each other.
  Parts inside a
  WorldModel do not join or get joined by Workspace's call.
  Existing
  joints are not duplicated. `Enum.JointCreationMode.All` (0) and
  `Surface` (1) behave identically; `None` (2) creates nothing.
  The mode
  argument accepts an `Enum.JointCreationMode` item, its value or its
  name; other values raise `Unable to cast ... to JointCreationMode`.
- `UnjoinFromOutsiders(objects)` destroys active JointInstances and
  WeldConstraints attached to the selected parts whose other part is
  outside the selection.
  A joint whose two parts are both selected is
  kept.
  Joints outside Workspace are not active and are not changed.
- Invalid arguments raise the same errors as the other `Instances`
  parameters: a non-table is `invalid argument #1 to 'MethodName' (table
  expected, got ...)` and a table element that isn't an Instance is
  `Unable to cast value to Object`.
- The reflection snapshot keeps 30 Workspace properties unavailable to
  game scripts and `NextGenerationPhysicsSolver` unlisted; reading or
  writing each raises `<name> is not a valid member of Workspace
  "Workspace"`.
  Tests cover every listed name.

Not measured in Studio: awake-part counting of remote-owned or sleeping
assemblies, a throttled server, non-60 Hz frame rates, and
`JoinToOutsiders` with non-BasePart entries or a WorldModel in the
selection.
Those remain next comparison cases.
