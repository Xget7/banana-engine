# Workspace physics status and outsider joints

Studio 0.751.0.7511598 measurements from 2026-12-20 are stored in the
harness under `out/relay-coverage/world-batches/physics-play`.
The native runner uses an isolated fixture without the full Glasswake map.

## Workspace status methods

- `GetNumAwakeParts(): int` returns the number of BaseParts under Workspace
  that are physically active.
  Rook counts the members of unanchored
  assemblies its own world simulates whose Rapier body is awake; anchored
  parts, sleeping assemblies, parts outside Workspace and parts in a
  WorldModel are not counted.
  An assembly another machine simulates counts only while an awake part
  this world simulates touches it: a client counts no replicated part that
  is apart from its own (Studio 0.751, set `physics-awake-replicated`).
  Approximations: a server's remote-owned assemblies don't reflect the
  owner's simulation, and touching isn't followed from one remote assembly
  to the next.
- `GetPhysicsThrottling(): int` returns a percentage from 0 to 100.
  Both server and client reported 100 twice in Studio.
  Rook models
  full-speed simulation as 100.
  It does not simulate throttling under load.
- `GetRealPhysicsFPS(): double` returns the rate physics frames are
  simulated at.
  Rook reports the average frame rate from the frame deltas
  passed to `Physics::step`, averaged over at least 0.25 seconds, and 60
  before the first window closes.
  Approximation: Rook steps bodies
  internally at 240 Hz, so this reports the frame rate rather than the
  internal fixed-step rate.

## Game time and falling parts

`DistributedGameTime` counts the seconds the game has run (creator-docs).
On the server each frame signals its change: `GetPropertyChangedSignal`, `Changed` and `game.ItemChanged` (Studio 0.751). On a client `ItemChanged` doesn't report it.
A written value reads back until the next frame, and the clock is left as it was (measured, `studio-queue-5/properties`, `distributed_time_write`).

`FallHeightEnabled` false keeps parts that fall below `FallenPartsDestroyHeight` (creator-docs).
`FallenPartsDestroyHeight` is limited to between -50,000 and 50,000 studs (creator-docs).
Creator-docs say scripts can read `FallenPartsDestroyHeight` but not set it, and the API dump puts writing either property behind `PluginOrOpenCloud`.
The refusal's text is Inference.

The queued fall height probe writes both properties from a game script and will record the refusal instead of the fall.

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
- On 2026-12-20, Studio 0.751.0.7511598 returned
  `Expected table argument, got nil` and `Expected table argument, got string`
  for explicit nil and string selections.
  Both methods now check the
  selection before modifying joints.
  A missing argument is a separate
  case.
  The paired captures are in the harness under
  `out/relay-coverage/world-batches/physics-play`, probe `workspace_join_outsiders`.
- The reflection snapshot keeps 30 Workspace properties unavailable to
  game scripts and `NextGenerationPhysicsSolver` unlisted; reading or
  writing each raises `<name> is not a valid member of Workspace
  "Workspace"`.
  Tests cover every listed name.

In one Studio play session (`world-batches/physics-play`, `workspace_metrics`, two runs) the client read 19 awake parts before the probe made any, and the server read 0.
Rook's client reads 16 in its own fixture and its server 0: Rook counts the 16 parts of its default character and anything welded to them.
Inferred: the other 3 are accessory handles on the captured player's avatar, which the capture doesn't list.

Not measured in Studio: awake-part counting of remote-owned or sleeping
assemblies, a throttled server, non-60 Hz frame rates, and
`JoinToOutsiders` with non-BasePart entries or a WorldModel in the
selection.
Those remain next comparison cases.
