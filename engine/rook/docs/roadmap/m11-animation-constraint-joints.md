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

Steps 1 to 5 are done; 6 and 7 are not.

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

## Measured answers

Studio 0.751.0.7511598 Play, harness set `animation-joints` (probes `animation_constraint_joint` and `animation_constraint_animated` with `IsKinematic` false, `kinematic` and `rig_joints` with it true), two captures each.

A new `AnimationConstraint` reads `IsKinematic` false, `Enabled` true, `MaxForce` and `MaxTorque` 10000.
A spawned R15 rig's joints read `IsKinematic` true, `MaxForce` 0 and `MaxTorque` 3000.

With `IsKinematic` true:

| Question | Answer |
| --- | --- |
| Assembly | One: the same `AssemblyRootPart`, a summed mass, both parts in `GetConnectedParts(true)` and the constraint in `GetJoints()`. |
| Making the joint | The outer part moves at once. |
| Moving a part by script | A `CFrame` write on either part carries the other in the same statement. A `Position` write on the outer part of an anchored pair changed nothing. |
| A new attachment `CFrame` | Moves the outer part after the next step, not in the statement. |
| `Enabled` false, `IsKinematic` false | Two assemblies in the same statement; `Active` false. Setting it back joins them at once. |
| Attachments | On the same part, unparented or destroyed, they join nothing. `Part1` reads nil, `C1` keeps the attachment's `CFrame`, `Attachment1` still reads the destroyed one. |
| `Animator` | Drives `Transform` as on a `Motor6D`. |
| `ApplyJointVelocities` | Refuses it: `Value at index 1 was not a Motor6D.` |
| `IKControl` | Drives it as it drives a `Motor6D`. |
| `BreakJoints` | Removes it. |
| `Explosion` | With `DestroyJointRadiusPercent` 1 and a pressure above 0 it is removed, as `Motor6D`, `Weld` and `WeldConstraint` are; `RigidConstraint` and `BallSocketConstraint` stay. |

With either value:

| Question | Answer |
| --- | --- |
| Writing `C0`, `C1`, `Part0` or `Part1` | `Unable to assign property C0. Property is read only`, with the name written. |
| `Transform` | Reaches the part between `PreSimulation` and `PostSimulation`; `GetPropertyChangedSignal` does not fire. The server reads an idle animation on the root joint of a player's character. |

With `IsKinematic` false the parts stay two assemblies, the joint pulls them together over a few steps, a script move carries nothing, and a disabled or broken one lets the outer part fall.
Rook holds such a joint rigidly until step 7.

Rigs:

| Question | Answer |
| --- | --- |
| R15, spawned or generated | 15 `AnimationConstraint`, 14 `BallSocketConstraint`, 19 `NoCollisionConstraint`, and a `RigidConstraint` per worn accessory. |
| R6, generated | 6 `Motor6D` and no constraints. |
| `ReplaceBodyPartR15` | The new part has an `AnimationConstraint` and a `BallSocketConstraint`, and its neighbor a `NoCollisionConstraint`. |
| Death | The `AnimationConstraint`s are removed; ball sockets and no-collision constraints stay. |
| `StarterPlayer.AvatarJointUpgrade` | A script cannot read it: `lacking capability RobloxScript`. |

Unmeasured: which side owns a `Transform` a client writes, and whether a rig without `AvatarJointUpgrade` gets these joints.
