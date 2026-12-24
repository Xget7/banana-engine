# AnimationConstraint joints

Design for joining character rigs with AnimationConstraints, for BE-107 and BE-194.
Rook holds an enabled AnimationConstraint rigidly unless it has no strength at all ([movers](../behavior/physics/movers.md)); the aliases, the animator, the rig builders and the soft joint are not started.

## What is known

Measured in Studio 0.751.0.7511598 Play (harness `out/relay-coverage/world-batches/motion-play`, probe `humanoid_rig_build`):

- `Humanoid:BuildRigFromAttachments` makes an `AnimationConstraint` for each pair of parts, under the outer part, with the joint's name (`Waist`, `Neck`).
- Its `Part0` and `Part1` read the two parts, and `C0` and `C1` read the positions of the two attachments.
- Building again adds no second joint.

A Studio player rig held 15 AnimationConstraints ([spawning](../behavior/characters/spawning.md)).

Documented on Creator Hub (snapshot 2026-12-18T21:25:37Z, `AnimationConstraint.md`):

- It is a Constraint between `Attachment0` and `Attachment1`.
  `Part0`, `Part1`, `C0` and `C1` are read-only aliases of the attachments' parents and CFrames.
- With `IsKinematic` true (documented as the default; Studio 0.751.0.7511598 reads false on a new one), the parts follow `Transform` exactly and take no part in the simulation, as with a Motor6D.
- With `IsKinematic` false, forces and torques up to `MaxForce` and `MaxTorque` pull the parts, shaped by the strength and damping properties.
- `Transform` applies in a batch after `PreSimulation`.
- `IsA("Motor6D")` is false.

In Rook an AnimationConstraint reads `Part0` and `Part1` as nil, `C0` and `C1` as identity and `IsKinematic` as false.

## Why it is not a contained change

Rook finds a part's joints by the instances whose `Part0` or `Part1` point at it.
An AnimationConstraint points at attachments, so an edge starts two steps away and changes when an attachment is moved, reparented or destroyed.
Assemblies, moving a part with its joints, body sync, network ownership, replication and explosions all read the first kind of edge.
Switching the rig builder before all of them agree would make rigs fall apart.

## Design

1. `rook_physics::joints::endpoints` becomes the one place that says which parts a joint holds.
   It answers from `Part0` and `Part1` for a JointInstance and from the attachments' parents for an AnimationConstraint.
   `part_joints` also looks through a part's attachments.
2. `JointKind::Animation` is rigid while `Enabled` and `IsKinematic` are true.
   Its offset is `Attachment0.CFrame * Transform * Attachment1.CFrame:Inverse()`, read through `held_frame` so a NaN never reaches a part.
3. Writing an attachment's `CFrame` or `Parent`, or the constraint's `Attachment0`, `Attachment1`, `Enabled`, `IsKinematic` or `Transform`, marks the assembly as a `C0` write does today.
4. The four alias properties read from the attachments, and writing them fails with Studio's error.
5. The code that asks for a `Motor6D` asks for a joint that can be animated instead: the animator and its writes of `Transform`, `ApplyJointVelocities`, IK, rig descriptions, joint refitting and worn accessories.
6. The rig builders make AnimationConstraints last, behind the behavior of `StarterPlayer.AvatarJointUpgrade`.
7. `IsKinematic` false is a second change: a six axis motor in the solver with the documented limits, which ragdolls need.

Files: `rook-physics` `joints.rs`, `assembly/bodies.rs`, `sync.rs`, `sync/props.rs` and `explosion.rs`; `rook-engine` `rigs.rs`; `rook-lua` `animation.rs`, `animation/animator.rs`, `animation/velocities.rs`, `api/properties.rs`, `api/methods/animation/animator.rs` and, under `api/methods/characters`, `rig_descriptions.rs`, `ik.rs`, `wearing.rs`, `body.rs`, `rigs.rs` and `appearance.rs`.

Tests: rig build, animation, velocities, IK, ragdoll and replication, each on a rig with the new joint and on one with Motor6Ds.

## Open questions

The harness probes in `out/relay-coverage/uncaptured-20261222-cross-area` ask those marked with a probe name; no Studio session has run them.

| Question | Probe |
| --- | --- |
| Do the two parts share an `AssemblyRootPart`, a mass and `GetConnectedParts`? | `animation_constraint_joint` |
| Does making the joint move a part, which part, and in which frame? | `animation_constraint_joint` |
| Does moving one part by script carry the other? | `animation_constraint_joint` |
| Does an attachment's new `CFrame` move the part? | `animation_constraint_joint` |
| What do `Enabled` false, `IsKinematic` false and a destroyed attachment do? | `animation_constraint_joint` |
| What error does writing `C0`, `C1`, `Part0` and `Part1` give? | `animation_constraint_joint` |
| When does a `Transform` write reach the part, and does `GetPropertyChangedSignal` fire? | `animation_constraint_joint` |
| Do the animator, `ApplyJointVelocities` and IKControl drive it? | `animation_constraint_animated` |
| What else does a spawned rig hold (BallSocketConstraints, RigidConstraints), and does it depend on `AvatarJointUpgrade`? | None |
| What does `ReplaceBodyPartR15` make? | None |
| Which side owns and replicates `Transform`? | None |
| What stays joined on death and in an explosion? | None |
