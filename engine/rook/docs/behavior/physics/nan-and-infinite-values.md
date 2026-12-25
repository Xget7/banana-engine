# NaN and infinite values

Checked against Studio 0.744 on 2026-11-05, in a Baseplate playtest
(server), by script.

Scripts write NaN and infinity into parts more than you'd think: a
script dividing by a zero distance, say. Roblox never
lets either reach a part.

- **CFrame.** A CFrame with a NaN or infinite number anywhere in it,
  position or rotation, is written as the identity rotation at
  (0, -1,000,000, 0), and reads back so at once. The same for
  `Position` and `Orientation` writes. That is below any
  `FallenPartsDestroyHeight` (-500 by default), so a loose part goes on
  its next step; an anchored one stays down there. Huge finite numbers
  (1e30) are kept. Rook: `CFrame::written`, applied where parts' CFrames
  are written (`rook_physics::assembly::move_parts`, and Lua's
  `Position`, `Orientation` and `Rotation`).
- **Size.** A Size with a NaN or infinite number in it is ignored; the
  part keeps its size. A negative axis reads back 0.001 (not yet Rook's).
- **Velocity.** `AssemblyLinearVelocity`, `AssemblyAngularVelocity`,
  `Velocity` and `RotVelocity` with a NaN or infinite number in them are
  ignored from Lua; the part keeps its velocity (measured 0.751 for
  `AssemblyLinearVelocity` on a falling part, set `infinite-forces`).
- **Forces and impulses** (measured 0.751, set `infinite-forces`). A
  `VectorForce.Force` with a NaN or infinite number reads back as
  written, and the part it pushes is removed from the world.
  `ApplyImpulse` and `ApplyAngularImpulse` with one are ignored.
  `ApplyImpulseAtPosition` with a good impulse at a bad position removes
  the part. An anchored part's `AssemblyMass` is infinite, so a force
  built from it removes the part once it is unanchored; while anchored the
  part stays.
- **Movers** (measured 0.751, set `infinite-movers`). A NaN or infinite
  `Torque.Torque`, `LinearVelocity.VectorVelocity`,
  `AngularVelocity.AngularVelocity`, one-attachment
  `AlignPosition.Position` or `AlignOrientation.CFrame` reads back as
  written and removes the part. Rook removes any
  assembly whose motion turns NaN or infinite
  (`rook_physics::Physics::write_back`).
- A half turn of `Orientation` yaw or roll that comes from a zero matrix element
  reads 180, never -180 (measured 0.751 with `Orientation` set to `1e12, 0, 0`,
  set `physics`).
- `Orientation` and `Rotation` read no negative zeros: a new part's are
  `0, 0, 0`, though `CFrame.new():ToOrientation()` returns `-0` for X.

A joint's `C0` and `C1` keep a NaN rotation that cannot be cleaned (measured; [pivots](../pivots.md)).
The part such a joint places reads NaN in all twelve numbers of its CFrame, while the part it hangs from stays where it is (measured for `Weld` and `Motor6D` with a flat or a zero rotation in `C0`, harness `out/relay-coverage/uncaptured-20261222-engine-rows`, probe `nan_joint_parts`).
When no part of the assembly is anchored the placed part becomes the root and keeps its place, and the other one reads NaN (measured).
Rook takes a NaN or infinite joint position as zero, and a `Transform` rotation that is NaN as unturned (Inference; the harness probe `out/relay-coverage/studio-queue-5/avatar`, `non_finite_joints`, asks both).
Animation, IK and the character fitting take a NaN joint rotation as unturned (Inference: `rook_physics::joints::held_frame`).

Physics also leaves out any part whose box has a NaN or infinite number
in it, whatever wrote it (a file, or a body thrown far enough), so one
can't stop the world: `rook_physics::shape::size_box` returns `None` for
it. A place's server crashed on one before.
