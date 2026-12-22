# IKControl

Implemented 2026-12-20 from Creator Hub snapshot 2026-12-18T21:25:37Z.
The queries were compared with Studio 0.751.0.7511598 Play on a detached three-part arm with identity joint offsets and no Animator (harness `out/relay-coverage/world-batches/motion-play`, probe `ik_control_chain`).
The solver was not compared with Studio.

- The nodes of a chain are the joints between the parts of `ChainRoot` and `EndEffector`, from the root outwards (measured).
  The joints follow `Part0`/`Part1`, shortest path first.
- `IKControl:GetChainCount()` is the number of nodes minus one, so an arm of three parts joined by two Motor6Ds counts 1 (measured).
  It is 0 when either property is unset or when no joint path connects them.
- An endpoint is a BasePart itself, the parent part of an Attachment or Bone, or the `Part1` of a joint (measured for a joint as `EndEffector` and an Attachment as `ChainRoot`; Inference for a Bone).
  A `Model` or any other Instance with no part anchor leaves the chain invalid.
- Two endpoints on one part have no joint between them, so the endpoints are the nodes themselves (Inference).
- A node is placed by posing the joints from the root part, wherever the other parts are: `root.CFrame * C0`, then `Transform * C1:Inverse() * C0` for each further joint (measured with identity offsets; Inference for the pivot being `C0` rather than the frame of `Part1`).
- `IKControl:GetChainLength()` sums the distances between consecutive nodes, in studs.
  It is 0 for an invalid chain, and for joints with identity offsets however far apart the parts are (measured).
- `IKControl:GetNodeWorldCFrame(index)` returns the node's world CFrame, and `IKControl:GetNodeLocalCFrame(index)` returns the previous node's inverse times it.
  The local CFrame of node 1 is its world CFrame (measured).
  Both return the identity CFrame for an out-of-range index or an invalid chain.
- The chain is resolved when `ChainRoot` or `EndEffector` is set, and destroying an endpoint keeps the resolved chain (measured for `ChainRoot`).
- `IKControl:GetRawFinalTarget()` and `IKControl:GetSmoothedFinalTarget()` return what the last animation step aimed at, and the identity CFrame until an Animator has stepped the control (measured before any step; Inference after one).
- The raw target is the `Target`'s world CFrame with `Offset` and then `EndEffectorOffset` applied, blended from the end effector by `Weight` clamped to 0..1 (Inference).
  For `LookAt` it keeps the target position and turns to look at it from the end effector.
  Without a `Target` it is the identity CFrame.
- The smoothed target eases toward the raw one with a critically damped spring (position and rotation) at `omega = 2 / SmoothTime`, advanced by each animation step (Inference).
  The first step starts at the raw target and a zero `SmoothTime` returns the raw target.
  A disabled control keeps its last targets (Inference).
- `Solve` is RobloxScriptSecurity and stays denied to game scripts
  (`The current thread cannot call 'Solve' (lacking capability
  RobloxScript)`).
  The solver runs inside the engine's animation step.
- A non-numeric node index raises the standard argument errors
  (`Unable to cast Array to int`, `Argument 1 missing or nil`); a numeric string is accepted as a
  number, and a fractional index truncates.

## Solving

After an Animator poses its rig, each enabled IKControl parented to the
same Humanoid or AnimationController is solved, lowest `Priority` first so
a higher priority control wins.
Every control starts from the pose the animation gives in this step, or from the result of the controls solved before it, never from where the last step left the parts (Inference from Creator Hub, which defines `Weight` between the end effector and the target).
`Weight` blends the target from the EndEffector toward the Target: 0 keeps the animated pose and 1 reaches the target (documented).
It is not the same as `Enabled = false`: `Type`, `Pole` and `SmoothTime` can still change the pose at 0 (documented; see [Limits](#limits)).
A joint whose `Part0` is the outer part is solved too, as `ChainRoot` can be at either end.
A part held by an anchor or by no joint keeps its own CFrame.
The target is
`Target.CFrame * Offset * EndEffectorOffset`.

- Only a chain of exactly two joints between the anchors is solved (three
  parts, such as an arm's Elbow and Wrist), and both joints must be
  Motor6Ds.
  Longer chains and other joint kinds keep their animated pose.
- The joint pivots come from `Part0.CFrame * C0`, and the end point is the
  EndEffector node (a part's CFrame or an Attachment's world CFrame).
  The
  two bone lengths are the pivot-to-pivot and pivot-to-end distances.
- The solve is analytic and bounded: both lengths are kept, and the
  distance to the target is clamped between `|l1 - l2|` and `l1 + l2`, so
  an unreachable target extends the chain fully toward it instead of
  stretching or flipping.
- `Pole` picks the bend plane when it has a position off the chain axis;
  without one the chain keeps its current bend plane.
- `Position` moves the end point to the target. `Transform` also aligns the
  EndEffector's rotation. `Rotation` turns the EndEffector in place.
  `LookAt` moves the chain and points the EndEffector at the target.
- Zero-length bones, coincident pivots, or a non-finite target produce no
  write, so the pose stays as animated.
  When a control is disabled or its
  target becomes invalid, the joints it solved return to their previous
  pose on the next step.

## Tests

`crates/rook-lua/src/tests/characters/ik_control.rs` builds a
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
The
unit tests in `api/methods/characters/ik.rs` check the two-bone math:
lengths kept, reachable, unreachable and inner-circle targets, degenerate
geometry, the pole choosing the bend side, and the rotation easing from the
old rotation to the new one.

## Limits

- `SmoothTime` smooths the query results, but the solver uses the raw final
  target.
  So a control at `Weight` 0 does not smooth the animated pose, as Creator Hub says it can.
- At `Weight` 0 a `LookAt` control still blends from the animated turn and a `Pole` still bends the chain; how Studio weighs either is not captured.
- Orientation is aligned on the EndEffector part.
  With an Attachment
  EndEffector the attachment offset rotates with the part, so the point
  reaches the target but its orientation is approximate.
- Without a pole, a straight chain has no preferred bend direction, so an
  arbitrary perpendicular is chosen.
  Studio's arm and leg bend preference is
  not reproduced.
- No AnimationConstraint or Bone chains are solved, and only two joints are.
- The offset order, `LookAt` orientation and the smoothing curve are Inference
  from the Creator Hub page.
  A Studio probe on a rig with an Animator and non-identity `C0` and `C1`,
  reading nodes and targets after several frames, would settle them.
  The Animation sandbox capability is not
  separately enforced.
