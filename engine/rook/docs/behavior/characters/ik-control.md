# IKControl

Implemented 2026-12-20 from Creator Hub snapshot 2026-12-18T21:25:37Z.
The queries were compared with Studio 0.751.0.7511598 Play on a detached three-part arm with identity joint offsets and no Animator (harness `out/relay-coverage/world-batches/motion-play`, probe `ik_control_chain`).
The solver was compared on an animated four-part arm (harness `out/relay-coverage/studio-queue/avatar-audio`, probes `ik_solve` and `ik_smoothing`).

- The nodes of a chain are the joint that holds the `ChainRoot` part, when it has one, and the joints between the parts of `ChainRoot` and `EndEffector`, from the root outwards (measured).
  An upper arm hung from an anchored root by a shoulder gives shoulder, elbow and wrist: `GetChainCount` 2.
  The joints follow `Part0`/`Part1`, shortest path first.
  Between two parts that an `AnimationConstraint` and a `BallSocketConstraint` both join, the chain takes the `AnimationConstraint`: the arm of an upgraded R15 counts 2 and its hand reaches the target (Studio 0.751.0.7511605, set `ik-upgraded`).
  A `NoCollisionConstraint` is no link (Inference).
- `IKControl:GetChainCount()` is the number of nodes minus one, so an arm of three parts joined by two Motor6Ds counts 1 (measured).
  It is 0 when either property is unset or when no joint path connects them.
- An endpoint is a BasePart itself, the parent part of an Attachment or Bone, or the `Part1` of a joint (measured for a joint as `EndEffector` and an Attachment as `ChainRoot`; Inference for a Bone).
  A `Model` or any other Instance with no part anchor leaves the chain invalid.
- Two endpoints on one part have no joint between them, so the endpoints are the nodes themselves (Inference).
- A node is placed by posing the joints from the root part, wherever the other parts are: the first part's `CFrame * C0`, then `Transform * C1:Inverse() * C0` for each further joint (measured).
- `IKControl:GetChainLength()` sums the distances between consecutive nodes, in studs.
  It is 0 for an invalid chain, and for joints with identity offsets however far apart the parts are (measured).
- `IKControl:GetNodeWorldCFrame(index)` returns the node's world CFrame, and `IKControl:GetNodeLocalCFrame(index)` returns it in the previous node's frame, turned by that joint's `Transform` (measured on a bent arm).
  The local CFrame of node 1 is its world CFrame (measured).
  Both return the identity CFrame for an out-of-range index or an invalid chain.
- The chain is resolved when `ChainRoot` or `EndEffector` is set, and destroying an endpoint keeps the resolved chain (measured for `ChainRoot`).
- `IKControl:GetRawFinalTarget()` and `IKControl:GetSmoothedFinalTarget()` return what the last animation step aimed at, and the identity CFrame until an Animator has stepped the control (measured).
  An Animator steps the controls beside it even when it never loaded a track (measured); Rook asks for it to be under a WorldRoot (Inference).
- The raw target is where the chain's last joint has to be, not the end effector: `Target.CFrame * Offset * EndEffectorOffset:Inverse()`, carried from the end effector to the frame of the last joint on its part, and blended from where that frame is by `Weight` clamped to 0..1 (measured).
  `Position` keeps the end effector's animated rotation, and `Rotation` keeps the end effector's place and takes only the target's rotation (measured).
  `LookAt` gives the target's own position with the animated rotation (measured).
  Without a `Target` it is the identity CFrame (Inference).
- A disabled control gives the animated frame of the last joint, as `Weight` 0 does (measured).
- With a `SmoothTime` above 0 the smoothed target is the end effector's goal, not the last joint's, so it settles on the `Target` while the raw one stays an offset away; with 0 both are the raw target (measured).
  It eases with a critically damped spring (position and rotation) at `omega = 2 / SmoothTime`, advanced by each animation step (Inference; the progress after half and all of `SmoothTime` is within the measured bounds).
  The first step starts at the goal (Inference).
- `Solve` is RobloxScriptSecurity and stays denied to game scripts
  (`The current thread cannot call 'Solve' (lacking capability
  RobloxScript)`).
  The solver runs inside the engine's animation step.
- A non-numeric node index raises the standard argument errors
  (`Unable to cast Array to int`, `Argument 1 missing or nil`); a numeric string is accepted as a
  number, and a fractional index truncates.

## Solving

After an Animator poses its rig, each enabled IKControl anywhere under the
rig's Model, not only under the Humanoid or AnimationController, is solved,
lowest `Priority` first so a higher priority control wins.
The frame solves them after `PreSimulation`, so a control works over a `Transform` written there (measured, set `ik-weight`, probe `ik_written`).
Every control starts from the pose the animation gives in this step, or from the result of the controls solved before it (measured for one control over a resting track).
With nothing playing a joint starts from its last `Transform`, so the control goes on from its own last result; with a track playing, a joint it does not pose starts from identity (measured).
What a script wrote on a joint does not all survive a solve: a `Position` control gives the last joint the animated rotation, identity with no track, and a chain of two joints or more gives every joint but the first the animated translation (measured with Motor6Ds, set `ik-weight`, probe `ik_written`).
`Weight` blends the target from the EndEffector toward the Target: 0 keeps the animated pose and 1 reaches the target (documented).
It is not the same as `Enabled = false`: `Type`, `Pole` and `SmoothTime` can still change the pose at 0 (documented; see [Limits](#limits)).
A joint whose `Part0` is the outer part is solved too, as `ChainRoot` can be at either end.
A part held by an anchor or by no joint keeps its own CFrame.

- A chain of three joints is solved as two bones, from the first joint to the second and from there to the last, and the last joint is the point that reaches the raw target (measured).
  A chain of two joints turns its one bone toward it (Inference).
- A chain of one joint, `GetChainCount` 0, gives that joint the whole target pose, translation included: `Position` moves the end effector onto the target, `Transform` also turns it, and `Rotation` turns it about where it is (measured with a Motor6D, set `joint-gaps-ik`).
- A solve turns a joint about the point its `Transform` translation puts it, and the root joint keeps that translation (measured, set `ik-weight`, probe `ik_written`).
- Each step, `Weight` takes the end effector that share of the way from where it is to where it is wanted, position in a straight line, so it arrives over several steps (measured, set `ik-weight`).
  Far from the world origin Studio leaves a joint where it is when the step is smaller than about 0.00001 of the coordinate, 0.3 studs at x = 30000, so a low weight stops short there; near the origin it arrives (measured, set `ik-weight3`). Rook has no such step.
  All joints must be Motor6Ds or AnimationConstraints; longer chains and other joint kinds keep their animated pose.
- The solve is analytic and bounded: both lengths are kept, and the
  distance to the target is clamped between `|l1 - l2|` and `l1 + l2`, so
  an unreachable target extends the chain fully toward it instead of
  stretching or flipping.
- `Pole` picks the bend plane when it has a position off the chain axis;
  without one the chain keeps its current bend plane.
- `Position` leaves the last joint as animated, so the end effector turns with the bone before it (measured).
  `Transform` also turns it to the target's rotation, and `Rotation` does the same with the end effector held where it is, bending the other joints when the end effector sits past the last joint (measured, sets `ik_solve` and `ik-weight`).
- `LookAt` turns every joint of the chain toward the target, root first: joint `i` of `n` takes `i/n` of what is left to turn, and a `LookAt` chain may be longer than three joints.
  A second pass over the joints runs when more than about 0.1 degree is left.
  Both probes' 156 rows fit this within 0.001 degree (measured 2026-12-23, `studio-queue-21/mixed`, probe `ik_look_at_angles`, and `studio-queue-7/avatar`, probe `ik_look_at_share`); the 0.1 is Fitted.
- `LookAt` is solved in world coordinates.
  Far from the origin its single-precision rounding follows Studio's: at 800 studs the `ik_look_at_share` angles agree within 0.0002 degree (replayed 2026-12-24).
  `ik_look_at` positions, up to 151 studs out, agree within 0.02 stud (replayed 2026-12-24).
- A target dead behind the end effector is turned to about the end effector's up axis (measured, `ik_look_at`).
- With a `Weight` under 1 the joints aim at a point turned that fraction of the way from where the animated end effector faces to the target, at the target's distance.
  A chain whose root and end are one part turns the joint holding that part, with a `GetChainCount` of 0 (measured, `studio-queue-5/avatar`, `ik_look_at`).
- Zero-length bones, coincident pivots, or a non-finite target produce no
  write, so the pose stays as animated.
- A control that lets go writes nothing: after `Weight` 0, `Enabled = false`, a cleared `Target` or `EndEffector`, being destroyed or leaving the rig, the joints keep the last `Transform` it gave them, unless a playing track takes them back (Studio 0.751, set `joints-ik`).
- A track with weight above 0 sets every Motor6D of the rig that it doesn't pose back to identity at each step, with or without an IKControl. A stopped track, or one at weight 0, leaves them alone (Studio 0.751, set `joints-ik`).

## Tests

`crates/rook-lua-characters/src/tests/characters/ik_control.rs` builds a
three-part arm with two Motor6Ds and checks the chain count, length, node
world and local frames with and without joint offsets, out-of-range indices,
a joint and an Attachment as endpoints, an unconnected chain, a destroyed
root, targets that stay identity until an Animator steps the control, the
target with offsets and weights, `LookAt`, and smoothing at fixed frames.
It also runs the
solver on a consistent rig and checks that a reachable target is reached,
that an unreachable target stops at full reach, that disabled and zero
weight keep the pose, that a joint frame with a NaN rotation counts as unturned, and that a zero-length bone writes nothing.
`crates/rook-engine/src/tests/characters/ik_control.rs` plays a clip under a control and checks that `Weight` blends from the animated pose in every step, that a control with no weight leaves the control below it alone, that a chain runs from hand to arm, and that a rig with no track rests when the control has no weight.
It also repeats the measured rows of `ik_solve` and `ik_smoothing`.
The
unit tests in `api/methods/characters/ik.rs` check the two-bone math:
lengths kept, reachable, unreachable and inner-circle targets, degenerate
geometry, the pole choosing the bend side, and the rotation easing from the
old rotation to the new one.

## Limits

- `SmoothTime` smooths the query results, but the solver uses the raw final
  target.
  So a control at `Weight` 0 does not smooth the animated pose, as Creator Hub says it can.
- How Studio weighs a `Pole` at `Weight` 0 is not captured.
- Without a pole, a straight chain has no preferred bend direction, so an
  arbitrary perpendicular is chosen.
  Studio's arm and leg bend preference is
  not reproduced.
- Motor6D and AnimationConstraint chains are solved; Bone chains are not, and apart from `LookAt` none of more than three joints.
- The smoothing curve is Inference from the Creator Hub page.
  The Animation sandbox capability is not
  separately enforced.

## A chain of three joints

With `Position` and a straight chain of bones 2, 2 and 1 long, Studio bends the first two joints as a two-bone chain of 2 and 3 and leaves the third straight; `Transform` puts the third joint at the target less the last bone turned by the target's rotation and bends the first two over 2 and 2 (measured, set `ik-bend`).
A straight chain whose target lies on its own line is not bent sideways: each step folds it along the line, one backward and one forward pass from the pose the joints hold, toward a wrist point the last segment's length back from the target along that segment's direction.
A segment whose ends land on each other leaves its joint's `Transform` translated by that segment, and a rest pose can alternate with a folded one from step to step (measured on straight `Position` chains along the line, Studio 0.751, probes `ik_sequence` of `verify-107-passes`, `verify-107-direction` and `verify-107-ordered`; pivots and tip match, rotations of a collapsed segment are not claimed).
Rook does this for a `Position` control of three joints with `Weight` 0 or 1, no `Pole`, no `EndEffectorOffset`, nothing from an earlier control, no animated position on the first joint and no animated turn on the last, and every pivot, the end effector and the target within 0.0001 studs of one line, both at rest and as the joints were last left, so a chain that is bent goes on being bent.
The fold lives in the joints, so it survives the control being disabled, unparented, or losing and getting back its `ChainRoot`, `EndEffector` or `Target` (measured, probe `fold` of `verify-107-lifecycle`).
The fold keeps the segment lengths the control had when it first folded: a `C0` or `C1` changed while it runs moves the pivots the next pass starts from, and the `Transform` positions then make up the difference, through further edits and through `Weight` 0, at which the joints are held as they are.
Disabling the control, or removing and giving back its `ChainRoot`, `EndEffector`, `Target` or `Parent`, takes the present lengths (measured, probes of `verify-107-length-guard` and `verify-107-length-live`).
The way the last segment points is the direction the pass measures its wrist point along.
While a track plays, each step starts again from the pose it gives, and a pose that keeps the chain straight, a middle joint turned half way round or slid along the line, is folded like the rest pose, with the lengths of the joints themselves (measured, probe `track` of `verify-107-local-track`); a pose that bends it is solved as other chains are.

### Open on straight chains

Joint twist limits on a straight chain are not measured.
No saved Studio case with an `IKControl` gives its chain a limit constraint or enables twist limits (56 distinct probe sources searched), so whether Studio clamps such a chain, folds past the limit or does something else is unknown.
Rook's solver reads no joint limits, so its fold is the same with or without them.

Dropped twist is a separate matter from limits.
Rook's fold writes each joint of the chain from no turn and no offset, then adds its half turns and slides, so a turn about the chain's line that a track gives the first or second joint is lost (read from the code, not run).
No saved Studio case poses such a turn, so whether Studio keeps it is not measured either.

### A bent chain

With `Position` and three joints, each step takes ten passes from the pose the joints hold, a backward and a forward pass over the first two segments toward the target less the third segment along its present direction.
A step under a track starts from the track's pose, and one after it from the step before.
With `Transform` the passes take the blended position less the third segment along the blended rotation, at any `Weight` above 0, and ten passes reproduce the joints where nine and eleven do not (measured, probe `ik_weight` of set `ik-weight`).
Ten passes reproduce Studio's pivots where nine and eleven do not (measured, probes `track` of `verify-107-local-track` and `oop` of `verify-107-oop`); this is a fit to those rows, not a known fact of Studio's solver.
Rook does this with `Transform` at a `Weight` above 0, or with `Position` at `Weight` 1, and with no `Pole`, `Offset` or `EndEffectorOffset`, no animated position, no animated turn on the last joint, and the end effector on the line of the second segment at rest for `Transform` and as posed for `Position`.
Other controls, and a chain lying on the line to its target, are solved exactly, as a two-bone chain.
With `Rotation`, at any `Weight`, a step takes one backward and one forward pass, started from where the joints hold the second and third pivots, translations included, over the segments' own lengths, and the second joint turns from its segment's own axis through the two directions (Studio 0.751.0.7511605: probe `rotation` of `verify-107-rotation`, and the `Rotation` rows of three joints of `ik_weight` and `ik_written`, within 0.15 degree offline).
Rook does this under the conditions of `Transform`; where the goal and both pivots lie on one line it solves exactly.
The second joint turns with the second segment through every direction the passes give it, backward and forward, so it can end twisted about its own segment (measured, probe `oop` of `verify-107-oop` and probe `hold` of `verify-107-hold`).
