# IKControl

Implemented 2026-12-20 from Creator Hub snapshot 2026-12-18T21:25:37Z; not
compared in Studio (untested).
The queries report the rig as it stands, and
the animation step solves enabled two-joint chains, writing their Motor6D
`Transform`s.

- `IKControl:GetChainCount()` is the number of links between `ChainRoot`
  and `EndEffector`.
  The chain follows the joints (`Part0`/`Part1`) that
  connect the parts of the rig, shortest path first, so an arm of three
  parts joined by two Motor6Ds counts 2.
  It is 0 when either property is
  unset or destroyed, or when no joint path connects them.
- An endpoint is the node itself when it is a BasePart.
  An Attachment or
  Bone anchors at its parent part, and a joint anchors at its `Part1`
  (Inference: the joint moves its `Part1`).
  A `Model` or any other
  Instance with no part anchor leaves the chain invalid.
- `IKControl:GetChainLength()` sums the world-space distances between
  consecutive nodes, in studs.
  It is 0 for an invalid chain.
- Nodes run from `ChainRoot` at index 1 to `EndEffector` at
  `GetChainCount() + 1`.
  A BasePart node is its `CFrame`, an Attachment or
  Bone is its world CFrame through its parent part, and a joint is
  `Part1.CFrame * C1`.
- `IKControl:GetNodeWorldCFrame(index)` returns that world CFrame, and
  `IKControl:GetNodeLocalCFrame(index)` returns the parent node's inverse
  times it; index 1 has no parent node, so it is the identity CFrame.
  Both return the identity CFrame for an out-of-range index or an
  invalid chain, as documented.
- `IKControl:GetRawFinalTarget()` is the `Target`'s world CFrame with
  `Offset` and then `EndEffectorOffset` applied, blended from the
  end effector by `Weight` clamped to 0..1.
  For `LookAt` it keeps the
  target position and turns to look at it from the end effector.
  Without
  a `Target` it is the identity CFrame.
- `IKControl:GetSmoothedFinalTarget()` eases that target with a
  critically damped spring (position and rotation) at
  `omega = 2 / SmoothTime`, sampled at `time()`: the first query starts at
  the raw target, a zero `SmoothTime` returns the raw target, and queries
  at the same time return the same value.
  The smoothing state is kept per
  IKControl in the Lua state and dropped when the control is destroyed.
- `Solve` is RobloxScriptSecurity and stays denied to game scripts
  (`The current thread cannot call 'Solve' (lacking capability
  RobloxScript)`).
  The solver runs inside the engine's animation step.
- A non-numeric node index raises the standard argument errors
  (`invalid argument #1 to 'GetNodeWorldCFrame' (number expected, got
  table)`, `Argument 1 missing or nil`); a numeric string is accepted as a
  number, and a fractional index truncates.

## Solving

After an Animator poses its rig, each enabled IKControl parented to the
same Humanoid or AnimationController is solved, lowest `Priority` first so
a higher priority control wins. `Weight` blends the target from the
EndEffector toward the Target (0 keeps the current pose; it is not the
same as `Enabled = false`, as documented).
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
world and local frames, out-of-range indices, a joint and an Attachment as
endpoints, an unconnected chain, a destroyed root, the target with offsets
and weights, `LookAt`, and smoothing at fixed frames.
It also runs the
solver on a consistent rig and checks that a reachable target is reached,
that an unreachable target stops at full reach, that disabled and zero
weight keep the pose, and that a zero-length bone writes nothing.
The
unit tests in `api/methods/characters/ik.rs` check the two-bone math:
lengths kept, reachable, unreachable and inner-circle targets, degenerate
geometry, and the pole choosing the bend side.

## Limits

- `SmoothTime` smooths the query results, but the solver uses the raw final
  target; the spring state lives in the Lua state, which the animation step
  does not have.
- Orientation is aligned on the EndEffector part.
  With an Attachment
  EndEffector the attachment offset rotates with the part, so the point
  reaches the target but its orientation is approximate.
- Without a pole, a straight chain has no preferred bend direction, so an
  arbitrary perpendicular is chosen.
  Studio's arm and leg bend preference is
  not reproduced.
- No AnimationConstraint or Bone chains are solved, and only two joints are.
- The exact Studio behavior for offset order, `LookAt` orientation, joint
  endpoint anchor and the smoothing curve is Inference from the Creator Hub
  page; no Studio fixture was run.
  The Animation sandbox capability is not
  separately enforced.
