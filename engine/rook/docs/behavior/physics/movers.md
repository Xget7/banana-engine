# Movers

Checked against Studio 0.742 on 2026-10-12.

Instances that push an assembly with forces each 240 Hz step
(`rook_physics::joints::movers`). The legacy BodyMovers (BodyForce,
BodyThrust, BodyVelocity, BodyAngularVelocity, BodyPosition, BodyGyro,
RocketPropulsion) act on the assembly of the part they're parented to;
VectorForce, Torque and SpringConstraint act through attachments.

Observed in Studio unless marked otherwise:

- A mover acts on its part's whole assembly, with the assembly's mass,
  at the center of mass (no torque) unless it has a point of its own.
  Several movers add up. Anchored assemblies don't move.
- Limits (MaxForce, MaxTorque) clamp each world axis separately.
- BodyVelocity and BodyAngularVelocity reach their target within one
  frame whatever their P: they're velocity constraints whose only limit
  is MaxForce or MaxTorque, a true force and torque. BodyVelocity holds
  against gravity on the axes it may push along.
- BodyPosition and BodyGyro are spring-dampers whose response doesn't
  depend on mass or inertia (`movers::damping` for how D scales).
  BodyGyro's gains act at a quarter strength, on the sine of the angle,
  and its MaxTorque limits angular *acceleration*: a cube 2 or 4 studs
  wide speeds up by the same 1 rad/s² per unit of MaxTorque.
- RocketPropulsion, once fired, flies straight at its target at
  MaxSpeed, holding against gravity, with at most MaxThrust (ThrustP
  made no difference). It turns like a BodyGyro (TurnP, TurnD,
  MaxTorque) toward a direction between the target's (CartoonFactor 1)
  and its thrust's (0). Within TargetRadius it fires ReachedTarget and
  holds still until Abort.
- An assembly a mover only holds in place (a BodyGyro or BodyPosition
  at its target, a zero BodyVelocity, a force friction balances) falls
  asleep like any resting one, hinged vehicles included. Changing the
  mover wakes it. A mover asking for motion keeps it awake: BodyVelocity
  at 0.03 studs/s and BodyAngularVelocity at 0.05 rad/s did, at 0.01
  neither did (Approximation: any nonzero target keeps it awake).

## AlignPosition, AlignOrientation and LinearVelocity

Not measured.
What follows is Roblox's documentation (the class references and the constraint guides, read on 2026-12-13), and where that says nothing, Rook's reading of it, marked Approximation.
The session Rook measures Roblox through steps no physics, so none of it could be checked there.

All three act through `Attachment0`, on the assembly of its part.

AlignPosition, as documented:

- It moves `Attachment0` to `Attachment1`, or to `Position` when `Mode` is OneAttachment.
- The force is applied at `Attachment0`, so a pull off the center of mass turns the assembly too; with `ApplyAtCenterOfMass` it is applied at the center of mass.
- Only the first assembly is pushed, unless `ReactionForceEnabled`, which pushes the other one back as hard.
- With `RigidityEnabled` it closes as fast as the solver can, and `MaxForce`, `MaxVelocity` and `Responsiveness` are not used.
- Otherwise `MaxForce` and `MaxVelocity` are the most it may use, and `Responsiveness` sets how fast it closes.
  `ForceLimitMode` PerAxis limits each axis by `MaxAxesForce` instead, on the axes of `ForceRelativeTo` (World, Attachment0 or Attachment1).

AlignOrientation, as documented:

- It turns `Attachment0` as `Attachment1`, or as `CFrame` when `Mode` is OneAttachment, by a torque on the assembly.
- `AlignType` AllAxes matches all three axes.
  PrimaryAxisParallel and PrimaryAxisPerpendicular only keep the attachments' primary (X) axes parallel or at a right angle, and PrimaryAxisLookAt (OneAttachment only) points the primary axis at `LookAtPosition`; the turn about the primary axis is then left free.
- `ReactionTorqueEnabled`, `RigidityEnabled`, `MaxTorque`, `MaxAngularVelocity` and `Responsiveness` are as AlignPosition's.

LinearVelocity, as documented:

- It holds a velocity: `VectorVelocity` on all three axes (`VelocityConstraintMode` Vector), `LineVelocity` along `LineDirection` (Line), or `PlaneVelocity` along `PrimaryTangentAxis` and `SecondaryTangentAxis` (Plane).
  The axes it doesn't hold are left to gravity and everything else.
- `RelativeTo` gives the axes those are read on: the world's, `Attachment0`'s or `Attachment1`'s.
- It uses at most `MaxForce`, or per axis `MaxAxesForce` (Vector) and `MaxPlanarAxesForce` (Plane) when `ForceLimitMode` is PerAxis, and any force when `ForceLimitsEnabled` is off.
- `ReactionForceEnabled` pushes `Attachment1`'s assembly back when the velocity is relative to it.

Approximation, Rook's reading where the documentation is silent:

- How `Responsiveness` closes the gap.
  Each step an aligner asks for the velocity `gap × R / (1 + R h)`, R being `Responsiveness` and h the step, no faster than `MaxVelocity`: the gap falls by 1/e every 1/R seconds, and no value of R overshoots.
  Its force is the one that gives that velocity within the step, gravity counted, up to `MaxForce`.
- A rigid aligner gives the whole velocity at once, as an impulse, and arrives in one step.
  Nothing in Rook moves faster than 400 studs a second or turns more than an eighth of a turn in a step (the physics library's limits), so a farther goal takes more steps, and the assembly stops dead on arriving.
- Relative to another assembly, an aligner follows that assembly's velocity as well as its place, so it doesn't trail behind a moving goal.
- Parallel means the same direction, not the opposite one.
- AlignOrientation's legacy `PrimaryAxisOnly` reads as PrimaryAxisParallel.
- LinearVelocity sets the velocity of the assembly's center of mass, not that of the attachment's point, and relative to `Attachment1` the velocity asked is on top of that assembly's own.
- An aligner farther than 0.01 studs or radians from its goal keeps its assembly awake, so one something blocks never sleeps; at its goal the assembly sleeps like any resting one.
  A LinearVelocity keeps its assembly awake with any nonzero target, like BodyVelocity.

Not simulated yet: UniversalConstraint, PlaneConstraint, RigidConstraint, LineForce, TorsionSpringConstraint and AnimationConstraint.
A model that has one loads, and the constraint does nothing.

## Last applied force (`GetLastForce`, `lastForce`)

Added 2026-12-19 from the local Creator Hub snapshot; not yet compared in
Studio.

- `BodyPosition:GetLastForce()` and its deprecated alias `lastForce()`
  return the force the mover applied on its last 240 Hz step, in world
  coordinates, after the per-axis `MaxForce` clamp.
  An anchored or
  inactive mover applies nothing and reads `(0, 0, 0)` (Inference for the
  inactive case).
  The value is computed by `rook_physics` each step and
  stored per mover instance (`Physics::mover_last_force`).
- `BodyVelocity:GetLastForce()` is documented by Creator Hub as not
  implemented and always returning the zero vector; `BodyVelocity:lastForce()`
  returns its last applied force after the `MaxForce` clamp (Inference:
  Creator Hub only says "the last force in the object", while the
  capitalized method is explicitly documented as always zero).
- Both methods take no arguments.
  Calling them on an instance that is not
  a `BodyPosition` or `BodyVelocity` raises the usual not-a-valid-member
  error.

Automated coverage: `rook-physics` tests
`movers::body_position_reports_its_last_applied_force` and
`movers::body_velocity_tracks_its_last_applied_force`, and `rook-lua`
tests `physics::movers` (including the `BodyVelocity:GetLastForce` zero
vector and the `BodyVelocity:lastForce` reader).
