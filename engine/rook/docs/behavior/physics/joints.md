# Joints

Checked against Studio 0.746 on 2026-11-06.

## When joints take effect

`conformance/cases/physics/joint_snap.luau`; `rook_physics::sync::settle`.

A joint moves nothing when it's made or changed.
What moves a part is a look
at it:

- Reading the `CFrame`, `Position`, `Orientation` or `Rotation` of a part that
  isn't its assembly's root brings that one part to where the root holds it.
  Reading the root changes nothing.
  An Attachment's `WorldCFrame` and
  `WorldPosition`, and a model's pivot and bounding box, read their parts.
- A spatial query (`Raycast`, `GetPartBoundsInBox`) or the next step brings
  every part.
- Other reads (`AssemblyMass`, `AssemblyRootPart`, `GetConnectedParts`,
  `IsGrounded`) move nothing. `AssemblyCenterOfMass` reports where the parts
  belong without moving them: 997.5 for parts stored at 1000 and belonging at
  995 and 1000.

So what a script does before that still counts.
With a weld between two
unanchored parts, anchoring Part0 straight after it makes Part1 move, unless
Part0 has already been read.

- *Which side moves.*
  The root stays and the rest of the assembly comes to it
  ([the root part](#the-root-part)).
- *Which joints.*
  Weld, Snap, Glue, ManualWeld, Motor and Motor6D.
  Rotate,
  RotateV, RotateP and WeldConstraint leave their parts where they are.
- *What counts as a change.* `Part0`, `Part1`, `Enabled`, `C0` and `C1`, the
  joint or a part entering Workspace, and `Anchored`.
  Two anchored parts don't
  move, until one is let go.
  A joint outside Workspace or disabled does
  nothing, and one destroyed before the read never did. `Transform` waits for
  the step.

## Touches when an assembly changes

Measured in Studio 0.751 on 2026-12-29 with a box on an anchored part and a box inside a part without collision.

- When a weld joins a part to an assembly or a welded part leaves it, each touch of the assembly fires `TouchEnded` and then `Touched` again.
- It is the same when the part is welded to the anchored side of the touch.
- A new size or density, or a part added without a weld, fires nothing.

## The root part

Measured in Studio 0.747 on 2026-11-12 with welded pairs of loose parts;
`rook_physics::assembly::root_of`.

An anchored part is the root.
Otherwise a non-Massless part wins, then the
higher `RootPriority`, then the larger, and of equal parts the one made
last: parenting order doesn't count, and a clone counts as made when it
was cloned (measured in Studio 0.749 on 2026-12-02).
A part that joins an anchored assembly reads velocity 0 at once and falls from rest when freed (measured, set `joint-rejoin`, probe `rejoin`).
Rook zeroes it at the next physics step, so a script that reads it before then sees the old velocity.

Loose parts welded to several anchored parts join one of them: the higher
`RootPriority`, then the larger by the same rule, then the one joined by
the joint made last, whatever order the joints were parented in.
`Massless` makes no difference there (measured in Studio 0.749 on
2026-12-02).

- *Larger* means the larger biggest face (the product of the two longest
  sides), not the volume: 1 × 1 × 6 beats a 2-stud cube, 1 × 1 × 3 doesn't,
  and 2 × 2 × 1 ties 2 × 2 × 0.5.
- A part named `HumanoidRootPart` counts ten times its face, one named
  `Torso` five times; other body part names (`UpperTorso`, `LowerTorso`,
  `Head`, `Right Arm`) and `Handle` count once.
  So a 2 × 2 × 1 root part
  keeps a 6.2-stud cube welded to it and loses to a 6.4-stud one, and a
  character holding a Tool stays the root unless the Handle's biggest face
  is over 40 square studs; then equipping it moves the character to the
  Handle, in Studio too.

## Surface joints (`MakeJoints`)

Observed in Studio 0.741, where `MakeJoints` still works;
`rook_physics::joints::surfaces`.

- Two faces join when they face each other within 0.01 studs (gap or overlap) and they overlap with some area (touching along an edge isn't enough).
- A Weld or Snap also needs their edges to line up (within about half a degree).
- A Hinge or Motor surface needs no lined up edges: blocks and cylinders turned 0, 0.4, 1, 25, 45 and 90 degrees about the face normal all join, whichever part is turned (measured 2026-12-23, `studio-queue-21/mixed`, probe `hinge_turned_faces`).
- A SteppingMotor surface is taken to do as Hinge and Motor do (Inference, not measured).
- A Hinge, Motor or SteppingMotor surface on either face makes a Rotate,
  RotateV or RotateP; the calling part's wins.
  Otherwise Weld on either
  side makes a Weld, then Glue a Glue, then Studs, Inlet or Universal on
  both sides a Snap, except Studs to Studs and Inlet to Inlet.
- The joint is named after its class, parented to Part0 and framed at
  Part0's face center with Z along the face's outward normal.
  Part0 is
  the part whose rotating surface decided the type, otherwise the
  calling part.
  Parts already joined aren't joined again.
- Only parts in Workspace join; they may join parts anywhere in it.
- A wedge's slope is a face; its box's top and front aren't.
  A wedge
  calling MakeJoints joins what's on its slope only through its own
  Weld surfaces, TopSurface before FrontSurface, framed at that box
  face.
  A part calling it on a slope sees the wedge's FrontSurface
  there.
  Rotating surfaces on either side of a slope join nothing.
- When both parts of a pair call (a model's MakeJoints), the earlier
  tries first and the later tries again if that made no joint, so a
  slope joins if either side would (Part0 is then the later caller).

`BreakJoints` removes a WeldConstraint.
In Studio 0.751 the first such call of a fresh Play session leaves the weld parented and disabled instead, and `MakeJoints` enables it again, so `GetJoints` counts it (measured 2026-12-25 in two sessions, one calling at once and one after 8 seconds).
Rook removes it on every call.
The 2 joints of `behavior-physics` `BasePart.MakeJoints` are two such welds, not surface joints.

Places saved before `Workspace.ExplicitAutoJoints` existed have their
parts joined this way when they load.
Parts a script parents into
Workspace or moves onto a weld surface later aren't joined (measured in
Studio 0.749 on 2026-12-02, with a place saving it off).

Every other part is treated as its box (a wedge's side triangles as
rectangles).
Balls, cylinders and corner wedges are boxes too: in
Studio a ball's Hinge makes a Rotate and its Studs a Snap, and a
cylinder's caps and curved side join, all framed at the box face.

## Outsider joints (`JoinToOutsiders`, `UnjoinFromOutsiders`)

Added 2026-12-18 from the Creator Hub's Workspace and
`Enum.JointCreationMode` pages; not yet compared in Studio.

`Workspace:JoinToOutsiders(objects, jointType)` runs the same face and
surface rules as `MakeJoints`, but only joins selected Workspace parts to
touching parts outside the selection (never two selected parts together).
`UnjoinFromOutsiders` breaks active joints between selected and
unselected parts and keeps joints whose two parts are both selected.
`JointCreationMode.None` creates nothing.
See
[workspace-status.md](workspace-status.md).

## PrismaticConstraint and CylindricalConstraint

Not measured.
What follows is Roblox's documentation (the class references and the constraint guides, read on 2026-12-13), and where that says nothing, Rook's reading of it, marked Approximation.

As documented:

- A PrismaticConstraint lets its attachments slide along `Attachment0`'s X axis and nothing else: no turn, no move across it.
- A CylindricalConstraint slides the same way and also turns about one axis.
  That axis is `Attachment0`'s X turned `InclinationAngle` degrees in its XY plane: 0 is the sliding axis itself, 90 the axis across it, the way a wheel hangs from a suspension.
- `CurrentPosition` is `Attachment1`'s offset along `Attachment0`'s X axis, and with `LimitsEnabled` it stays between `LowerLimit` and `UpperLimit`.
- `ActuatorType` Motor slides at `Velocity` studs a second with at most `MotorMaxForce`; Servo goes to `TargetPosition` at `Speed` with at most `ServoMaxForce`.
- A CylindricalConstraint's turn has the same three: `AngularLimitsEnabled` with `LowerAngle` and `UpperAngle`, and `AngularActuatorType` with `AngularVelocity` and `MotorMaxTorque`, or `TargetAngle`, `AngularSpeed` and `ServoMaxTorque`.
  `CurrentAngle` is in degrees.

Approximation, Rook's reading where the documentation is silent:

- `Attachment1`'s X axis lies along the rotation axis, so with an inclination the second attachment is turned by it relative to the first.
- `InclinationAngle` is taken to the nearest quarter turn (0, 90, 180, -90): one joint frees only axes of its own frame.
  A wheel given a few degrees of camber by its inclination turns upright.
- Motors and servos are as HingeConstraint's: a motor is at its velocity within a step or two unless its force is too small, and a servo slows over its last stretch.
- Acceleration, responsiveness and restitution are as under [limits, motors and winches](#limits-motors-and-winches).

## Rigid, plane, universal and no-collision constraints

Added 2026-12-22 from the Creator Hub class references; not compared in Studio.

As documented:

- A RigidConstraint keeps its two Attachments or Bones in the same place and turned the same way.
  Rook makes its parts one assembly, like a WeldConstraint's.
- A PlaneConstraint keeps `Attachment1` on the plane through `Attachment0` across its X axis, free to slide on it and to turn.
- A UniversalConstraint keeps its attachments together and their secondary axes at a right angle, so both parts turn as one about the shaft.
  With `LimitsEnabled` the two primary axes stay within `MaxAngle` of each other.
- A NoCollisionConstraint lets `Part0` and `Part1` pass through each other, and nothing else.
- The two parts a HingeConstraint, a BallSocketConstraint or a NoCollisionConstraint connects do not collide with each other, and `BasePart:CanCollideWith` answers false for them (release note 392).
- A Humanoid does not stand on or climb a part that a NoCollisionConstraint pairs with it (release note 403).
- Bones may hold a RigidConstraint, and their `Transform` moves the part they hold (the constraint guide and the Bone class).

Inference, since the documentation is silent:

- A bone holds a RigidConstraint at its `CFrame` times its `Transform`, read again each time `Transform` changes (`rigid`).
- A constraint on any part of a character counts for what the character feels (`no_collision`).
- Two parts stop colliding only while the constraint is enabled and in the world (`no_collision`).
- Parts under a NoCollisionConstraint still fire `Touched`.
- A UniversalConstraint made with parallel secondary axes snaps them to a right angle.
  The queued probe `ball_universal` will show what Studio does.

Rook takes a Bone for a RigidConstraint only.
The constraint guide allows Bones on every mechanical constraint, and the others here still need an Attachment.

The queued probes `plane`, `rigid`, `no_collision` and `ball_universal` ask these.

Measured in Studio 2026-12 (set `physics-movers`, `plane_pair`): two 2-stud cubes held by a PlaneConstraint, created anchored 1 stud into each other along its axis and then both freed, end 1.32 studs apart along the axis, 1.93 up and 1.40 across, and stay there.
Rook parts such a pair within the plane, 1.95 up and 0 across, and leaves it at rest; before, the two flew apart at 12 studs a second each.
Set `planepair103` (Studio 0.751.0.7511605) separates the constraint from the contact.
Without collision, pairs sliding, spinning, held on a tilted plane or joined off their centers move as in Rook once Studio's head start is taken out, free axes, mass share and lever arms included.
The difference is only in how two colliding cubes overlapping along the locked axis push out of each other: Studio turns them and leaves in a different direction for each small change of the start (0.2 up gives 0.34 across, 0.2 across gives 1.8 up), the same in both sessions, while Rook leaves straight along the offset.
With one cube left anchored Studio moves the other off the plane (1.76 studs from 1.0, 0.40 from 0.4 with 2.84 up), by no rule these rows show, and Rook leaves it where it was placed.

## Limits, motors and winches

Added 2026-12-22 from the Creator Hub class references; not compared in Studio.
`rook_physics::joints::constraints` turns every class into the same few pieces, and `rook_physics::joints::power` runs their limits and motors.

As documented:

- `Restitution` runs from 0 to 1 and gives back that share of the speed at a limit, for hinges, sliders, ball sockets, universal joints, torsion springs and ropes.
- `MotorMaxAcceleration` and `MotorMaxAngularAcceleration` are the most speed a motor gains in a second.
- `LinearResponsiveness`, `AngularResponsiveness` and `WinchResponsiveness` set how sharply a servo or winch reaches its target.
- A rope with `WinchEnabled` reels to `WinchTarget` at `WinchSpeed` with at most `WinchForce`.
- A rope with `WinchEnabled` has no hard length limit: it pulls a load past `Length` back with at most `WinchForce`, at up to `WinchSpeed` (measured, `studio-queue-6/constraints`, `winch_force`).
- A rod keeps `Length` both ways.
  With `LimitsEnabled`, `LimitAngle0` and `LimitAngle1` hold the rod within a cone about each attachment's X axis.
- A BallSocketConstraint with `LimitsEnabled` tilts at most `UpperAngle`, and with `TwistLimitsEnabled` twists between `TwistLowerAngle` and `TwistUpperAngle`.
- A SpringConstraint with `LimitsEnabled` stays between `MinLength` and `MaxLength`, without bouncing.

Inference, each to be measured by the queued probe named (harness `out/relay-coverage/studio-queue-2/constraint-motion`):

- A servo slows over its last stretch at 20 times the error a second at responsiveness 45, and in proportion at others (`hinge`, `sliders`, `rope_rod`).
- Only an arrival faster than 1 stud or radian a second bounces, so a part comes to rest on its limit (`hinge`, `sliders`, `rope_rod`).
- A motor acceleration high enough to reach twice the speed, or 1000, in one 240 Hz step counts as unlimited.
  The hinge's default of 500000 does (`hinge`, `sliders`).
- A winch only pulls, reels nothing without a positive speed, and holds nothing without a positive force (`rope_rod`).
- Measured in Studio (`physics-movers`): each step of 1/240 s a winch moves `Length` by `(R/480)² / (1 + R/240)` of the way left to `WinchTarget`, `R` being `WinchResponsiveness`, and by no more than `WinchSpeed` allows.
  `WinchForce` and a slack rope change nothing, and with a force of 0 the rope holds nothing.
  Studio under adaptive stepping takes fewer of these steps for some assemblies, which Rook does not copy.
- `LimitAngle1` is measured from `Attachment1`'s X axis to the direction back to `Attachment0`.
  `rope_rod` measures it.
- Measured in Studio 2026-12 (set `physics-movers`, `rod_limit`): a rod that hangs exactly opposite a limit's X axis, with nothing pushing it, is left where it is.
  Rook turned the load to -160 degrees before.
- Twist limits need `LimitsEnabled` as well (`ball_universal` sets both).
- A hinge servo takes the shortest way to its target, through half a turn when that is nearer, unless limits are on (`hinge`).
  A target of 270 therefore settles at -90.
- `MaxFrictionTorque` holds a ball socket against at most that torque about each axis of the joint (`ball_friction`).
  Where a load comes to rest under it also depends on the speed its [pivot](#speed-lost-on-a-pivot) loses.
- A part hinged between others (a steering knuckle) turns with at least half the inertia of the second heaviest of them (Approximation: with less, the solver can't pass a servo's torque through a 1-stud knuckle to a 4-stud wheel).
  Its mass stays its own.
- A joint is as stiff as a contact at 250 radians a second, which leaves a hinged part 0.05 studs inside an anchored one, as Studio 0.742 recorded.

Measured 2026-12 (`physics`, `ball_universal`): a BallSocketConstraint with `MaxFrictionTorque` 1e6 holds a bar pushed by its own weight where it was in Studio, and in Rook the bar turns 20 degrees in 4 seconds.
A motor 10,000 times stiffer creeps as fast, so the creep is what Rapier's solver leaves behind, and it stays open.

### Speed lost on a pivot

Measured in Studio 0.751 on 2026-12-29 (`parity/BE-631`, set `socket-wait103` and probes `be631-long` and `be631-grid`); `rook_physics::joints::pivots`.

A part that swings on a BallSocketConstraint, a HingeConstraint, a RodConstraint or a taut RopeConstraint loses speed in Studio without any friction.
Studio moves an assembly in one straight line for a whole step of its own length, 1/60 s for most, and then turns its velocity back onto the joint.
Each step of length `H` so takes `(ω H)² / 2` of the velocity around the pivot, and none of the spin about the part's own center.
A model with only that rule and no fitted number gives the turning points of a 1-stud cube 1 stud from its pivot, in degrees:

| | 1st | 2nd | 3rd | 4th |
|---|---|---|---|---|
| Studio | 161.7 | 28.6 | 144.5 | 40.4 |
| Model at 60 Hz | 161.8 | 28.4 | 144.8 | 40.1 |
| Rook | 161.4 | 28.9 | 144.6 | 40.6 |
| Rook without the rule | 178.1 | 3.7 | 174.6 | 7.1 |

- `parity/BE-631/be631-swing` compares 40 turning and resting angles, rounded to 2 degrees, and 3 of them fall on the other side of the rounding, by less than 1 degree.
- With friction of 0.3, 0.5, 0.6 and 0.7 of the load's torque the cube rests at 87.8, 105.3, 93.2 and 79.8 degrees, and in Rook at 88.2, 104.8, 92.7 and 79.6.
- Two loose parts hinged together lose speed by the same rule: sent apart at 10 rad/s they turn at 3.44, 2.75 and 2.24 after 0.25, 1 and 2 s, and in Rook at 3.43, 2.77 and 2.23.
- Rook steps at 240 Hz in 4 substeps, so before each step it adds the torque `(H/2) (ω × r) × F` that the longer step amounts to, with `r` from the center of mass to the pivot and `F` the pivot's force that turns the parts.
  It leaves out turns under 0.3 rad/s, which lose less than 0.1% a second.
  It finds `F` over all the pivots that share a body, and takes from `H` the loss of its own substeps.
- `H` follows the [speed against size](timestepping.md#observed) of the assembly, and is 1/240 s under `Fixed` stepping, where no swing was measured.
- A part held far from its center by something anchored steps more often from rest, whatever its speed or density.
  With `r` the distance from the pivot to the center of mass and `k²` the smallest inertia across that arm divided by the mass, Studio steps it at 120 Hz when `(k² + r²)² / k²` reaches 50, and at 240 Hz when it reaches 100.
  That form is a fit: it gives the bucket of cubes of 0.5, 1, 2 and 4 studs and of a 4 × 1 × 1 bar held along and across, each measured in arms 0.05 to 0.25 studs apart.
- Between two free parts of equal density, no arm up to 2.4 studs raised it.
  With a free part 143 times denser at the pivot, a 1-stud cube reached 120 Hz between 1.7 and 1.8 studs and 240 Hz between 2.0 and 2.1, where an anchored one needs 1.65 and 2.0.
  Rook raises it only for anchored parts.
- A part on a RodConstraint or a taut RopeConstraint loses speed by the same rule along the line that holds it, and its arm does not raise its steps.
  From a horizontal start 3 studs out it turns at 165.7, 23.4 and 150.3 degrees in Studio, and in Rook at 165.5, 23.6 and 150.1.
  From 8 studs it first turns at 174.2 in Studio and at 172.1 in Rook, because Studio changes [its steps](timestepping.md#observed) later than Rook when a part speeds up and slows down.

### Friction at a hinge

A hinge supports a bending moment about the two axes perpendicular to its pin.
The magnitude of that moment sets the torque the hinge can resist about the pin.
From rest it holds up to 3 percent of the bending moment.
While turning it opposes the relative spin with 2 percent, in addition to each part's ordinary angular damping.
This applies to both `Rotate` and `HingeConstraint`, even in the air.

Measured in Studio 0.751 with a horizontal pin and a cylinder of radius 2 starting at 40 rad/s (BE-611, `be611-axleload`).
Moving the pivot along the axle changes the bending moment by the wheel's weight times the offset.

| Pivot offset in studs | Studio spin after about 1 s in rad/s | Rook spin after 1 s in rad/s |
|---|---|---|
| 0 | 38.008 | 38.000 |
| 0.5 | 37.055 | 37.044 |
| 1 | 36.102 | 36.088 |
| 2 | 34.197 | 34.174 |

Lifting the wheel by its weight or turning the pin vertical leaves 38.008 at every measured offset.
The load is the length of the vector sum (`be611-axletorque`).
An applied torque that cancels gravity's moment also cancels the extra drag.
Bending torques of 0.6 and 0.8 about perpendicular axes give the same drag as 1 about either axis.
With an offset of 0.5, a drive torque of 0.015 times the weight holds the wheel still, and 0.016 starts it and gives 0.58 rad/s after a second (`be611-axlehold`).

Rook takes the reaction torque about the joint anchor from the constraint impulses on each solver pass.
The brake is separate from the motor, so a free hinge can hold a load and a driven one still has its own torque limit.

### Motored wheels

Measured in Studio 0.751 (set `car-speeds`): a car on four 3-stud cylinder wheels, `HingeConstraint` motors at w rad/s, 8 copies each.

| w | Studio depth | Studio speed | Rook depth | Rook speed |
|---|---|---|---|---|
| 2 | 0.050 | 2.95 | 0.050 | 2.95 |
| 5 | 0.050 | 7.38 | 0.050 | 7.37 |
| 10 | 0.050 | 14.75 | 0.050 | 14.73 |
| 15 | 0.044 | 22.17 | 0.051 | 22.09 |
| 20 | 0.026 | 29.75 | 0.051 | 29.43 |

Up to w = 10 a motored wheel rests 0.05 deep and rolls at its radius less half that.
Rook does the same for a cylinder that a motored `HingeConstraint` turns about its axis, against anchored parts; a parked wheel is as before.
Above w = 10 Studio's depth shrinks, and Rook does not follow it.

A wheel that slips sinks less.
In Studio 0.751 a motored 4-stud wheel held at one speed (sets `be611-sink`, `be611-roll` and `be611-fine`) settles at 0.055 - 0.00267 times its slip in studs a second, whichever way it slips: 0.048 at 2.5, 0.035 at 7.5, 0.015 at 15.
Above about 20 it hops between 0.03 deep and 0.02 clear of the floor.
A wheel that spins in one place stays at 0.005, and one that rolls without slipping sinks slowly, about 0.011 studs a second.
Rook follows the measured depths above 2 studs/s.
At lower travel speeds Rook lets the contact deepen at the same 0.011 studs/s as a rolling wheel until it has sunk 0.017 studs.
In `be611-launch`, with just one side turning at 1.875 rad/s, the powered wheels were about 0.002 studs deep after 0.27 s and 0.004 to 0.008 after 1 s.
In the other session the car settled at a lean of 0.0024 radians, a difference of 0.017 studs across the 7 studs between the wheels.
Rook uses this difference as an approximate upper bound on the depth during launch.
It can overestimate how far a single spinning wheel sinks.
Giving the wheels the full depth immediately let the car accelerate too early.
This approximates the difference in support between a spinning wheel and a stationary one during launch.
A motored wheel that its motor holds still slides near the surface, like one that slips.

## Mass of an animated assembly

An assembly weighs as if every joint were at rest: with each `Transform` at identity and each motor angle at 0.
An arm that a Motor6D or an AnimationConstraint swings 3 studs aside leaves `AssemblyCenterOfMass` where it was, and a column that would tip under that arm stays up.
A new `C0` or `C1` moves the center, and so does a new density, still at rest.
Measured in Studio 0.751 with and without a Humanoid (set `com102`), and on a player's R15 character while it sits (set `sitcom102`).
The inertia follows the same pose (Inference).

### Skid steering and driven wheels that disagree

The car in `vehicle-turn103` and `vehicle-friction103` has a 4 by 1 by 14 body and four 4-stud wheels.
The table gives averages starting after 4 seconds, with speed in studs/s and yaw in rad/s.
The Studio column uses the first recording in Studio 0.751.
Locked and freewheeling cars lose speed at the same rate in a sideways slide.
Their stopping distance also depends on the [length of each step](friction.md#reading-the-vehicle-sets).

| Motor speed left, right | Studio speed, yaw | Rook speed, yaw |
|---|---|---|
| 7.5, -7.5 | 0.00, 1.11 | 0.30, 1.09 |
| 1.875, 0 | 0.15, 0.02 | 0.19, 0.02 |
| 3.75, 0 | 1.94, 0.21 | 1.85, 0.20 |
| 7.5, 0 | 4.34, 0.44 | 4.73, 0.46 |
| 15, 0 | 12.33, 1.13 | 10.54, 1.07 |
| 7.5, 3.75 | 7.58, 0.03 | 7.45, 0.00 |
| 7.5, 5.625 | 11.24, 0.02 | 11.14, 0.00 |
| 15, 7.5 | 20.56, 0.55 | 22.24, 0.56 |

The motor speeds are in rad/s on wheels of radius 2.
For 15 and 7.5 the second Studio run reached 21.92 studs/s and 0.588 rad/s.
The low speed case with only one side powered depends on the load at launch.
Rook can still creep faster as the car changes heading.
Friction decides these, point by point: see [friction](friction.md).
A car with one driven side breaks away from rest because its sliding wheels hold nothing sideways, and the wheels that hold still cannot balance the turn alone.
Its slipping wheels then sink further than the ones that drag, so the car leans a few hundredths of a stud and each wheel stands on one edge.
Studio's cars vary between sessions: with 7.5, 0 from rest one reached 3.6 studs/s in 4 s and another 4.2, and with 7.5, 3.75 one settled at 7.6 and another at 9.4 (set `be611-free`).
When both sides drive forward, the car keeps the slower side's speed if it is long enough for the width of its wheels, and breaks away to the faster side's if it is not.
Measured in Studio 0.751 on 2026-12-29 with 7.5, 3.75 and wheel centers 7 studs apart, by the distance from the middle of the car to an axle:

| Wheel width | Breaks away at | Keeps the slower speed at |
|---|---|---|
| 0.2 | 6 | 8 |
| 1 | 5 | 6 |
| 2 | 3 | 4 |
| Ball of 4 studs | 10 | 12 |

Those limits are the ones of a car whose faster wheels stand on their outer edge and whose slower ones stand on their inner edge (Inference): the faster side then carries less weight and pushes less, and the slower side holds more.
A narrow wheel and a ball have no edge to move to.
All four wheels sink to the depth of the one that slips most, 0.034 with 7.5, 3.75 and 0.014 with 11.25, 3.75, and the car's lean stays under 0.0001 radians.
A car whose sides turn against each other keeps each wheel's own depth too, and spins where it stands.
A car whose front wheels steer does neither: each of its wheels keeps its own depth.
Studio turns such a car at 21 to 23.6 studs/s and 0.49 to 0.64 rad/s, to both sides alike (Studio 0.751, probe `be611-steered`), and Rook at 23.2 to 23.4 and 0.49 to 0.51.
Sharing the depth between its rear wheels held it at 25.2 studs/s to one side and 21.2 to the other.
Rook approximates the transfer of load across each axle by changing the contact depth.
It shares the largest slip on an unsteered car whose wheels drive the same way, including when starting from rest.
When the wheels are driven at different speeds it adds the distance each turning wheel slips relative to the wheel with least slip in one 60 Hz frame, up to 0.0225 studs.
This can lean the car up to 0.003 radians, more than in Studio.
When the largest slip leaves no depth, at about 19 studs/s, the extra depth ends.

Driving one axle against a locked axle gives a different motion.
In `be611-launch`, with both front wheels at 7.5 rad/s, Studio moved forward at 1.41, 1.09 and 1.76 studs/s after 4, 5 and 6 seconds.
At those instants it also slid sideways at -1.97, 2.13 and -1.22 studs/s and turned at 0.32, -0.35 and 0.23 rad/s.
Its lean changed sign with the turn.
The low average yaw in `vehicle-friction103` includes large turns in both directions.
Studio averaged 2.09 studs/s at 0.074 rad/s, and Rook 1.92 studs/s at 0.002 rad/s.

Rook approximates this rocking when the turning wheels have nearly the same rim speed, within 0.3 studs/s.
It limits the extra depth to 0.03 studs and subtracts 1.25 times its running mean with a time constant of half a second.
This lets the load move back across the car.
Without recovery, the same car settled into one turn at about 0.31 rad/s, to the left or right depending on its starting position.
The depth limit, time constant and amount of recovery are estimates.
The timing and size of each swing still vary.

Wheel speed matters even when the slip alone would keep the car level.
In `b611-pace` a car with the two sides at 11.25 and 3.75 rad/s holds the slower speed, while 13 and 7.5 break away.
The latter has less difference in speed between the tires.
Rook lets the wheels find their own depths above a rim speed of 25 studs/s, between the two fastest rim speeds of 22.5 and 26.
This approximates the loss of shared support as the wheels start to hop.
It also lets a car with the sides at 15 and 3.75 rad/s break away with 10 studs from the middle to an axle.

The constants were fitted on that one car, so two cars of other sizes were measured afterwards in both engines (Studio 0.751.0.7511605, probe `be611-held`).
The small one has a 5 by 1 by 9 body on wheels 3 studs across, and the big one a 6 by 2 by 16 body on wheels 5 studs across.
The driven values are rim speeds in studs/s, and the rest is the speed of the seat in studs/s.

| Driven | Small, Studio | Small, Rook | Big, Studio | Big, Rook |
|---|---|---|---|---|
| sides 4, 0 | 1.57 | 1.52 | 1.36 | 1.29 |
| sides 16, 0 | 6.29 | 6.47 | 5.63 | 5.66 |
| sides 16, 8 | 11.17 | 11.01 | 10.65 | 10.01 |
| sides 30, 15 | 20.47 | 22.23 | 20.35 | 21.86 |
| axles 14, 0 | 2.07 and 2.22 | 3.20 | 2.72 and 2.24 | 2.66 |
| axles 20, 10 | 11.86 and 12.25 | 12.86 | 10.08 and 11.38 | 12.10 |

The approximation loses motion when a whole axle spins fast against a locked one.
At 15 rad/s the two Studio sessions gave 1.49 and 4.75 studs/s with opposite yaw, and Rook gave 0.37.
In `be611-launch` the spinning axle kept moving sideways even when the rim speed reached 30 studs/s.
At that speed Rook has already stopped transferring load between the wheels.
At the other end, with one axle at 1.875 rad/s, Rook crept at 0.24 studs/s and both Studio cars at 0.07.

Small changes in the turning radius also change whether the car crosses a distance threshold.
At 7.5 and 0 in `vehicle-turn103`, Studio's radius was 9.6 studs, so the car stayed within 20 studs of the start.
Rook's radius was 10.2 and all four cars crossed 20 studs.
Turning the sides against each other also leaves about 0.3 studs/s of drift in Rook.

The seat's own rule is in [seats](../characters/seats.md).

### A part moved off its joint

Measured in Studio 0.751 on 2026-12-29 (`parity/BE-607`, sets `b607-snap`, `b607-snap2` and `b607-snap3`); `rook_physics::joints::snapping`.

When a script moves a part away from the joint that holds it, or moves the anchored part it hangs from, Studio closes the gap by moving the parts.
Their speeds stay as they were.

- A 2-stud cube hung 4 studs under a ball socket and moved 1 stud aside ends 0.541 aside, 0.037 up and turned 7.78 degrees.
  Hung 1 stud under it ends 0.069 aside, and 8 studs under it 0.824.
- Each part gives way by its mass to the power -0.3, as when two parts overlap, and turns as if its inertia were 20 times larger.
  Fitted: 27 cases of one joint end within 0.055 studs and 0.9 degrees, and 24 of them within 0.003 studs.
- A hinge, a slider and a plane constraint follow the same rule on the axes they lock, so a hinge or a slider comes back exactly.
- What hangs on the part moves too: a 6 by 1 by 8 body moved 2 studs away from its four hinged wheels ends 0.639 studs from where it started, and so do the wheels (0.69 in Rook).
- An anchored part moved 0.2 studs a frame takes a hinged or sliding part 0.2 studs with it in the same frame.
- Studio closes at most 0.375 studs, or 3 degrees, in each step of 1/240 s, so 4 studs take 4 frames.
  Rook closes the gap in one step, and what is left of the difference in the first frames is that (Approximation).
- In Studio the part the script moved starts a step before the loose parts tied to it, so it ends up to 0.06 studs nearer to the joint than in Rook (Inference).
- The angle a UniversalConstraint holds, a limit and a constraint whose Attachment a script moves are left to the solver (not measured).

## Constraint outputs

Added 2026-12-22 from the Creator Hub class references; not compared in Studio.
`rook_physics::joints::readings` writes them after each frame, in the server's world and in an owner's alike.

- `CurrentDistance` of ropes and rods and `CurrentLength` of springs are the distance between the attachments.
  Once an end is destroyed the reading is 0 (measured for a RopeConstraint whose load fell past `FallenPartsDestroyHeight`, set `physics` `rope_rod`; rods and springs by Inference).
- `CurrentAngle` of a TorsionSpringConstraint is the angle in degrees between the two secondary axes, disabled or not (`springs`).
- `WorldRotationAxis` of a CylindricalConstraint is `Attachment0`'s X axis turned by the exact `InclinationAngle`, in world space, though the joint itself turns about the nearest quarter turn (Inference; `sliders`).
- `Active` is true while the constraint is enabled and it and both of its parts are in Workspace.
  A constraint that acts through one attachment needs only that one (Inference).
- A disabled constraint keeps its last readings (Inference).
- `WeldConstraint.Active` is worked out when it is read: true while the constraint holds its parts together.
  It fires no Changed signal.
- Measured in Studio (`rigid`): of two WeldConstraints between the same parts only the newer reads true, and a RigidConstraint between two anchored parts reads false.
  A WeldConstraint between two anchored parts reads false too (measured, set `joints102`).

Automated coverage: `rook-physics` tests `holding`, `limits`, `readings` and `places`.
`places` runs one scene of each kind as a server, as a client that owns the part and through a change of owner.

## JointsService join after move

On 2026-12-20, two Studio 0.751.0.7511598 Play captures on each side
showed no weld after repeated creation calls on the test pair.
The
`joints_after_move` fixture is in the harness under
`out/relay-coverage/world-batches/physics-play`.
Rook previously created
a weld.
Ordinary scripts now validate arguments and leave joints unchanged.

The following editor behavior uses Rook's command bar and compiled-code
contexts as approximations.
Studio Edit and plugin behavior remain unverified.

Creator Hub documents `JointsService:SetJoinAfterMoveTarget(joinTarget)`,
`SetJoinAfterMoveInstance(joinInstance)`, `ShowPermissibleJoints()`,
`CreateJoinAfterMoveJoints()` and `ClearJoinAfterMoveJoints()`.
Rook keeps
the assigned references per DataModel (forgetting them when destroyed):

- The two setters accept any Instance or explicit nil, store it when it
  is live, and clear the stored permissible preview when reassigned.
  A
  missing argument raises `Argument 1 missing or nil` and a non-Instance
  `Unable to cast value to Object`.
- `ShowPermissibleJoints()` computes the touching Workspace BasePart pairs
  between the target's parts and the instance's parts whose surfaces make
  a joint by the same rules as `MakeJoints`, skipping pairs already joined
  by a joint.
  Rook renders no editor overlay for the preview; the stored
  pair list is what `CreateJoinAfterMoveJoints()` consumes.
  Pairs never
  include parts outside Workspace or inside a WorldModel.
- `CreateJoinAfterMoveJoints()` removes joints it created on an earlier
  call, then creates a joint for each still-touching permissible pair.
  It
  is idempotent in result: calling it again leaves one joint per pair with
  no duplicates.
  Without a prior `ShowPermissibleJoints()` it computes the
  pairs from the current references first.
- `ClearJoinAfterMoveJoints()` destroys the joints created by
  `CreateJoinAfterMoveJoints()` and clears the preview list.
  Calling it
  again is safe.
  Joints that existed before these calls are not touched.

Automated coverage: `rook-lua` tests `physics::joints_service`, including
Workspace-only filtering, WorldModel isolation, invalid arguments and a
denied receiver.

## Motor6D derived names

Measured against Studio 0.751.0.7511598 Edit on 2026-12-20; the detached capture is in harness `out/relay-coverage/cycle17` and `cycle18`.

Creator Hub documents `Motor6D.ChildName` and `Motor6D.ParentName` as derived strings: ChildName reads `Part1.Name`, ParentName reads `Part0.Name`, each is empty when its part is not set, and assigning either has no effect.
Studio 0.751 Edit contradicts that scriptability: for a game script both reads and writes fail as invalid members (`ChildName is not a valid member of Motor6D "Motor6D"`), `GetPropertyChangedSignal` errors for both, and `Part0`/`Part1` changes expose no value either.
The pinned 0.744 reflection database marks both NotScriptable and ReadOnly, and Rook keeps them hidden to game scripts rather than overriding that table.
A child named `ChildName` or `ParentName` resolves through normal child lookup when no scriptable property claims the name; destroying the child returns reads to the error.
Other denied Motor6D properties such as `EnableSkinning` remain denied, `Name` and its changed signal are unaffected, and `InvalidNameControl` stays an invalid member.

Automated coverage: `rook-lua` test `physics::motor6d`.
Replay of the exact cycle 17 member probe and cycle 18 motor probe passes after the change; live Play, replication and non-Edit contexts are unmeasured.

## Angular error in joint chains

BE-577 applies to a dynamic link between attachment joints that each lock at least two angular axes.
Those two sets of locked directions share at least one direction.
Along a shared direction u, write a, b and c for the inverse inertias of the two ends and the middle link in order, each given by uᵀI⁻¹u.
A fixed end contributes zero.
For two independent angular constraints on three bodies, the impulse matrix has diagonal entries a+b and b+c and off-diagonal entries −b.
Eliminating one velocity at a time leaves a fraction ρ = b² / ((a+b)(b+c)) of the previous error per Gauss-Seidel sweep.

Rook estimates the slowest pair using the middle link's largest principal inverse inertia and each neighbor's smallest.
It takes the two largest shares b/(b+a) and b/(b+c).
The requested sweep count is the smallest n ≥ 1 for which ρⁿ ≤ 0.1, capped at eight including the default pass.
Rapier applies the largest request in the connected component.
Links needing extra passes use a 5000 Hz critically damped joint response, chosen experimentally.
An isolated joint keeps its previous response.
This estimate ignores the coupling of translation and rotation, softness, contact friction and longer loops.
The cap limits cost and can leave more than 10 percent residual.

In a Rook WASM control, a fixed support held a 1.2 stud cube on a vertical hinge.
The cube held a 2 stud cube of density 0.7 on a horizontal motorized hinge.
With gravity disabled and transverse torque 12500, varying only the middle density from 0.7 to 44.8 in seven doublings gave peak tilt below 0.03 degrees in one second.
BE-576 measured a different mechanism in Studio 0.751.0.7511605.
With a hinged cylindrical joint under throttle, peak front tilt was 4.28 to 5.06 degrees in Studio and 4.06 to 4.36 in the patched Rook build.
The turning paths still differed.
