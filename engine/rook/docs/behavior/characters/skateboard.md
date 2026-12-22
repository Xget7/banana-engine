# Skateboard platform

Implemented 2026-12-19 from Creator Hub snapshot
2026-12-18T21:25:37Z.
Compared with Studio 0.751.0.7511598 Play: an anchored platform in harness `out/relay-coverage/world-batches/motion-play`, probe `skateboard_impulse`, and free ones in `out/relay-coverage/studio-queue/avatar-audio`, probe `skateboard_free`.
The class is
deprecated in Creator Hub; Rook inherits `Part` and keeps its other
registered members (`Controller`, `ControllingHumanoid`, `Steer`,
`StickyWheels`, `Throttle` and the Equipped/MoveStateChanged/Unequipped
signals; `MoveState` is unavailable in the 0.744 reflection database).

- `SkateboardPlatform:ApplySpecificImpulse(impulseWorld)` changes neither `Velocity` nor `AssemblyLinearVelocity` when it is called; the platform moves with the next physics steps (measured, for one or two calls, heavy, turned, moving and welded platforms).
  Rook adds the vector to the assembly's linear velocity at the next step, not scaled by mass (Inference: Creator Hub says it adds to `Velocity`; the harness probe `out/relay-coverage/studio-queue-5/avatar`, `skateboard_later`, asks the amount).
- An anchored platform, one welded to an anchored part and one outside the world keep their velocity (measured).
- It works from server and client scripts (Security None, Capabilities
  Basic).
  A client's write stays on that client; a server's change
  replicates to every client.
- A missing or non-`Vector3` argument raises the standard argument error.
  A vector with a NaN or infinite number in it changes nothing (measured for NaN right after the call; Inference for the later steps).
- Riding, equipping, controls and animations are not implemented; this
  method does not fire Equipped, Unequipped or MoveStateChanged.
