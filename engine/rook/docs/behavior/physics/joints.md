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

## The root part

Measured in Studio 0.747 on 2026-11-12 with welded pairs of loose parts;
`rook_physics::assembly::root_of`.

An anchored part is the root.
Otherwise a non-Massless part wins, then the
higher `RootPriority`, then the larger, and of equal parts the one made
last: parenting order doesn't count, and a clone counts as made when it
was cloned (measured in Studio 0.749 on 2026-12-02).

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

- Two faces join when they face each other within 0.01 studs (gap or
  overlap), their edges line up (within about half a degree) and they
  overlap with some area (touching along an edge isn't enough).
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
- `MotorMaxAcceleration`, `MotorMaxAngularAcceleration`, `LinearResponsiveness`, `AngularResponsiveness`, `Restitution` and `AngularRestitution` are not read.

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
