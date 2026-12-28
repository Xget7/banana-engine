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
- RocketPropulsion, once fired, thrusts with at most MaxThrust on each world axis, whatever way its part faces and whatever its MaxTorque (Studio 0.751, set `sweep-rocket`).
  The thrust is the force that holds the weight plus as much as is left toward the target, the two together MaxThrust long; where that length can't be reached, all of it goes straight up.
  A target below a part too heavy to hover can leave the part of it left over pointing away from the target, so the rocket backs off while it falls.
  A drag of MaxThrust times (speed/MaxSpeed)² against the velocity comes off the thrust before each axis is clamped to MaxThrust, so the top speed is MaxSpeed times the square root of the share left toward the target: 20.7 of 30 studs/s for a 4 stud plastic cube with MaxThrust 10000.
  ThrustP and ThrustD made no difference.
  It turns toward a direction between the target's (CartoonFactor 1) and its thrust's (0): the angular acceleration is `TurnP` times the sine of the angle left, less `TurnD` times the angular velocity, at one sixteenth strength, times 0.8425, the same at any size, TurnP, TurnD and thrust tried (Studio 0.751, at 240 Hz and at 60 Hz).
  Rook applies the 0.8425 up to TurnP 12000 and TurnD 2000, the largest measured, and keeps its own turn outside them.
  In `rocket-rules` under Default, a 60 Hz step with this factor predicts each turn row from the one before within 0.015 rad/s and 0.07 degrees.
  `TurnD` counts as written, unlike a BodyGyro's `D`, and a `MaxTorque` of 4000 changed nothing (Studio 0.751).
  Within TargetRadius it fires ReachedTarget and holds still until Abort.
  Studio works the thrust and the turn out once in each step of the part's assembly, from the state at its start, adds them to the velocity and moves the part by the new velocity over the whole step.
  The step length is the assembly's [adaptive bucket](timestepping.md): 1/60, 1/120 or 1/240 s by its speed against its extent.
  Rook gives each rocket its own step from those thresholds (spin, contacts and acceleration don't move it), applies the thrust and turn of a 60 or 120 Hz step at once and holds the weight through it, while gravity and every other force still run at 240 Hz.
  The same thrust law predicts each `rocket-rules` speed from the one before within 0.001 studs/s once the step is known.
  With `PhysicsSteppingMethod` Fixed (sets `fixed-fix-rocket-trace`, `-turn`, `fixed-rocket-rules`), an offline model of these rules at 240 Hz, which moves parts by the end velocity as Rook does not, gives 1605 of 1810 Studio rows within 0.003 studs, 0.01 studs/s, 0.012 rad/s and 0.14 degrees, and 1701 within 0.01 studs and 0.02 rad/s.
  The three early steps of 240 Hz seen under Default are not there under Fixed.
  Where 1/120 s of thrust passes MaxSpeed, the thrust flips between full toward the target and full back, and the nose follows the middle of the two: a 1 stud part with the default MaxThrust flies level.
  This is a 120 Hz step overshooting: under Fixed the same part holds MaxSpeed without flipping.
  Rook works such a part's thrust out once in each 1/120 s step and turns it toward that step's thrust, so its nose stays near level as Studio's does (sets `joints-rocket-aim` and `aimtrace105`, nine rockets of three sizes and distances).
  Which of the two velocities a frame reads depends on the step the frame ends on, which differs between Studio sessions.
  Where one 1/240 s step already passes MaxSpeed, Studio's 1 stud part with MaxThrust 10000 stays 0.247 studs from its start.
  Approximation: there Rook holds the thrust for two steps of 1/240 s, after the first, so it gains little ground (`fix-rocket-trace`).
  Open: under Default the first frame after `Fire` covers up to three quarters of a frame more in Studio than the later ones, and the two sessions of `rocket-rules` differ by one frame there, so its rows stay different.
  Open: a 4 stud cube too heavy to hover pitches up and falls about a tenth of a second sooner in Studio.
- A BodyPosition fires ReachedTarget when its Parent comes within 0.1 studs of Position, and not again until Position changes (creator-docs, not measured).
  An anchored Parent never fires it, writing the same Position again doesn't rearm it, and a Parent already at its target counts as arriving on the next step (Inference).
- An assembly a mover only holds in place (a BodyGyro or BodyPosition
  at its target, a zero BodyVelocity, a force friction balances) falls
  asleep like any resting one, hinged vehicles included. Changing the
  mover wakes it. A mover asking for motion keeps it awake: BodyVelocity
  at 0.03 studs/s and BodyAngularVelocity at 0.05 rad/s did, at 0.01
  neither did (Approximation: any nonzero target keeps it awake).

## Impulses

- `ApplyImpulse`, `ApplyImpulseAtPosition` and `ApplyAngularImpulse` take world-space impulses in mass units times studs per second, angular ones times studs again.
  The velocity they give reads back after the next simulation step (observed in Studio 0.751).
- Two Play sessions on 2026-12-21 in Studio 0.751.0.7511598 agreed on
  server and client.
  After a linear impulse of eight times the original mass,
  resizing a 2 by 2 by 2 block to depth 2.5 gave speed 6.4.
  Changing plastic
  to metal instead gave 0.71.
  Moving it or changing CanCollide or Massless
  kept speed 8.
  Explicit velocity writes combined with pending impulses.
- Welding a unit cube three studs away kept the original root and gave
  speed 7.11 and spin 0.59.
  Welding a larger cube six studs away changed
  the root and gave zero.
  Anchoring also gave zero.
- Rook queues momentum on the root until the next simulation step and
  uses the updated mass and inertia.
  The point impulse lever arm is taken
  at call time.
  Changing that arm before the step remains unverified.
  Captures live under `out/relay-coverage/qual20-physics` in the harness.

Regressions: `rook-physics` tests `sweeps::an_impulse_outlasts_changes_made_before_the_next_step`, `sweeps::an_off_center_impulse_turns_a_welded_assembly` and `forces::impulses_reach_the_simulated_assembly`.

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
  `LineDirection`, `PrimaryTangentAxis` and `SecondaryTangentAxis` count only against the world.
  Relative to an attachment, a line is along the attachment's X axis and a plane along its X and Y axes, whatever those properties say (measured, `studio-queue-16/vehicles`, `plane_relative` and `line_relative`).
- It uses at most `MaxForce`, or per axis `MaxAxesForce` (Vector) and `MaxPlanarAxesForce` (Plane) when `ForceLimitMode` is PerAxis, and any force when `ForceLimitsEnabled` is off.
- `ReactionForceEnabled` pushes `Attachment1`'s assembly back when the velocity is relative to it.

Approximation, Rook's reading where the documentation is silent:

- How `Responsiveness` closes the gap.
  An aligner is a critically damped spring of rate half its `Responsiveness`, stepped exactly, and no faster than `MaxVelocity` (measured, `studio-queue-6/aligners`, `aligner_curve`, for both aligners with force and speed to spare).
  Its force is the one that gives that velocity within the step, gravity and the VectorForces on both parts counted, up to `MaxForce`.
  It asks for no more speed than that force can stop within the gap left, so a high `Responsiveness` with a weak force neither overshoots nor arrives after a low one.
  AlignOrientation does the same with `MaxTorque`.
- A rigid aligner gives the whole velocity at once, as an impulse, and arrives in one step.
  A rigid AlignPosition gives it through the center of mass, so the impulse itself never turns the assembly, and while the goal is farther than a step can cover its holding force goes through the center too.
  Once there, that force acts at the attachment, so an off-center part swings under gravity.
  A rigid aligner takes its assembly to no more than 400 studs a second, and nothing in Rook turns more than an eighth of a turn in a step (the physics library's limit), so a farther goal takes more steps, and the assembly stops dead on arriving.
  Studio does not do this to a goal 3,000 studs away (`studio-queue-23/speedcap`, probe `speed_past_400`, 60 frames): the part falls freely, drifts 0.0106 studs a frame toward the goal while its velocity reads 0, and turns 0.0022 rad/s faster each frame, the same for a light and a heavy part and within 0.0003 studs with the attachment 1 stud off center.
  Rook keeps its jump, as no rule for these numbers is known.
- Relative to another assembly, an aligner follows that assembly's velocity as well as its place, so it doesn't trail behind a moving goal.
- Parallel means the same direction, not the opposite one.
- AlignOrientation's legacy `PrimaryAxisOnly` reads as PrimaryAxisParallel, also with `AlignType` at `AllAxes`: the primary axis turns the shortest way and the roll stays (`align_orientation`).
  Under `AlignType` `Perpendicular` it reads as PrimaryAxisPerpendicular.
- LinearVelocity sets the velocity of the assembly's center of mass, not that of the attachment's point, and relative to `Attachment1` the velocity asked is on top of that assembly's own.
- An aligner farther than 0.01 studs or radians from its goal keeps its assembly awake, so one something blocks never sleeps; at its goal the assembly sleeps like any resting one.
  A LinearVelocity keeps its assembly awake with any nonzero target, like BodyVelocity.

Measured 2026-12 (`physics`, `aligner_curve`): 3000 studs from the origin an AlignPosition in Rook keeps 0.05 studs a second where Studio reads 0 after a second, and at the origin Rook reads 0.
32-bit positions there step by 0.00024 studs, about what such a speed moves in a substep.

Measured 2026-12 (`movers-first`): a part, mover or controller made after a frame has moved 3 substeps of 1/240 s more in Studio than the frames since account for.
Giving every new body those 3 substeps, with its gravity and forces, made 3 of 25 replayed sets differ in more rows (rods, a sliding load and parts resting on a floor), so it is not the rule for all bodies, and Rook does not do it.

## AngularVelocity, LineForce and TorsionSpringConstraint

Added 2026-12-22 from the Creator Hub class references; not compared in Studio.

As documented:

- AngularVelocity turns `Attachment0`'s assembly at `AngularVelocity`, read on the axes of `RelativeTo`, with at most `MaxTorque`.
  `ReactionTorqueEnabled` turns `Attachment1`'s assembly the other way.
- LineForce pushes `Attachment0` along the line to `Attachment1` with `Magnitude`.
  With `InverseSquareLaw` the force is `Magnitude` over the distance squared, up to `MaxForce`.
  `ApplyAtCenterOfMass` and `ReactionForceEnabled` are as AlignPosition's.
- TorsionSpringConstraint brings the secondary axes of its attachments into line and leaves the turn about them free.
  Its torque is `Stiffness` times the angle less `Damping` times the speed, at most `MaxTorque`, on both assemblies.
  With `LimitsEnabled` the axes stay within `MaxAngle`, bouncing by `Restitution`.

Inference:

- A positive `Magnitude` pulls toward `Attachment1`, a negative one pushes away.
- The angle in a torsion spring's torque is in radians.
- Relative to `Attachment1`, AngularVelocity's spin is on top of that assembly's own.
- A torsion spring's torque is taken at the end of the step, so no stiffness blows up.

The queued probes `angular_velocity`, `forces` and `springs` cover the pull and the spin.
The torsion rows of `springs` tilt the arm across the axis the spring leaves free, so they measure its torque.

A kinematic enabled AnimationConstraint holds its parts in one assembly, with `Attachment0.CFrame * Transform` on `Attachment1.CFrame`.

With `IsKinematic` false, its default, it is a drive between two assemblies (measured, sets `animation-joints`, `constraint-limp`, `limp-sweep` and `joint-soft`):

- The parts keep their own assemblies, `GetConnectedParts` returns each alone, and they collide with each other.
- Once a 1/60 s step, each axis of the relative velocity moves toward 45 times what is left to the target, by at most `MaxForce` over the mass for a linear axis and `MaxTorque` over the inertia for an angular one.
  Unhindered, three quarters of the error closes each 1/60 s.
  No speed limit was found up to 573 studs/s and 1000 rad/s.
- The limits hold per axis: a diagonal drive gets the whole limit on both axes.
  Which frame those axes belong to is not measured, and Rook takes the first attachment's.
- A part held by one sags under gravity and lets go when its limits cannot carry it.
- With both `MaxForce` and `MaxTorque` 0 it holds nothing, and it takes its parts back when one of them is set again.

Rook drives it with a motor on each axis in its 240 Hz steps, with the same closing rate and limits.
While a limit binds, Studio covers about twice as much as Rook in the first 1/60 s, because Studio integrates the drive in one step.

A kinematic one is a joint like a Motor6D (measured, set `animation-joints`): `GetJoints`, `Active`, `BreakJoints` and explosions see it, a part written by script carries the other, and `Part0`, `Part1`, `C0` and `C1` read from its attachments and refuse writes.
A soft one reads `Active` false from the write that makes it soft, joins it or enables it until the next physics step has built its joint (measured, set `animation-joints`).
A new attachment `CFrame` moves the parts at the next step.
Its `Transform` fires no change signal.
A `Transform` write reaches the part in the next physics step, between `PreSimulation` and `PostSimulation`, on a Motor6D too (measured, set `joint-gaps-timing`).
A `Position`, `Orientation` or `Rotation` write on the root of an assembly joined through attachments moves the whole assembly, and on a part those joints hold it does nothing; with a Motor6D, Weld or WeldConstraint the same write moves that part alone (measured, same set).

Automated coverage: `rook-physics` tests `powered`, `aligners`, `places` and `holding`, and `rook-lua` tests `animation_constraints`.

## Last applied force (`GetLastForce`, `lastForce`)

`BodyPosition` and `BodyVelocity` read `(0, 0, 0)` from both `GetLastForce()` and its deprecated alias `lastForce()`, whatever force the mover applies and once it has settled (Observed: Studio play sessions, server and client).
A `BodyPosition` holds gravity off on the axes it may push along, so a part rests on `Position` whatever its P and mass (Observed: Studio play sessions, P 100 to 10000).

Creator Hub documents this only for `BodyVelocity:GetLastForce()`, as not implemented.

Both methods take no arguments.
Calling them on an instance that is not a `BodyPosition` or `BodyVelocity` raises the usual not-a-valid-member error.

Automated coverage: `rook-lua` tests `physics::movers` and `rook-engine` test `physics::mover_force_readers_stay_zero_while_the_mover_pushes`.
