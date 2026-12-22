# Skateboard platform

Implemented 2026-12-19 from Creator Hub snapshot
2026-12-18T21:25:37Z.
An anchored platform was compared with Studio 0.751.0.7511598 Play
(harness `out/relay-coverage/world-batches/motion-play`, probe
`skateboard_impulse`); an unanchored one was not.
The class is
deprecated in Creator Hub; Rook inherits `Part` and keeps its other
registered members (`Controller`, `ControllingHumanoid`, `Steer`,
`StickyWheels`, `Throttle` and the Equipped/MoveStateChanged/Unequipped
signals; `MoveState` is unavailable in the 0.744 reflection database).

- `SkateboardPlatform:ApplySpecificImpulse(impulseWorld)` adds the
  vector to the platform's deprecated `BasePart.Velocity`.
  Rook reads
  that as the assembly's velocity at the platform (linear plus angular
  around the assembly's center of mass) and writes it through the same
  assembly-wide `AssemblyLinearVelocity` setter as `BasePart.Velocity`,
  so welded parts share the result.
  It is a direct velocity addition,
  not mass scaled like `BasePart:ApplyImpulse` (Inference from the
  documented sentence and observed Velocity setter).
- An anchored platform keeps its velocity: the call returns without
  changing it (measured on the server and the client).
  A probe that calls it on an unanchored platform would settle the added
  amount.
- It works from server and client scripts (Security None, Capabilities
  Basic).
  A client's write stays on that client; a server's change
  replicates to every client.
- A missing or non-`Vector3` argument raises the standard argument
  error without changing velocity.
  A non-finite result writes zero, as
  the Velocity setter does (Inference for this method).
- Riding, equipping, controls and animations are not implemented; this
  method does not fire Equipped, Unequipped or MoveStateChanged.
