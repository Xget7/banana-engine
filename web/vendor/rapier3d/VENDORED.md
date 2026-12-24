# rapier3d 0.36.1, with two changes

This is the `rapier3d 0.36.1` package from crates.io (Apache-2.0, see `LICENSE-APACHE`; source at https://github.com/dimforge/rapier), with the changes in `pose-on-parent.patch` and `motors-after-locks.patch` applied.
`web/host/Cargo.toml` and `engine/rook/Cargo.toml` put it in place of the registry crate.

## Poses on the parent

`Collider::set_position_wrt_parent`, `set_translation_wrt_parent` and `set_rotation_wrt_parent` flagged the collider with `ColliderChanges::PARENT`, the flag for a collider given another parent.
The broad phase answers that flag by taking the collider's leaf out of its tree and inserting it again, and then refits the whole tree.
An animated character re-poses every limb collider on its body at every step, so a place with 135,000 colliders paid for a whole-tree refit eight times per game step.

The setters now flag `ColliderChanges::PARENT_POSE`.
The collider's position, its parent's mass properties and the narrow phase are updated as before; the broad phase moves the leaf the way it moves any moved collider's.
Nothing a pair filter reads changes with a pose, which is what the removal was for.

`a_pose_on_the_parent_keeps_the_leaf` in `src/geometry/broad_phase_bvh/mod.rs` fails on the registry source and passes here.

The patch also ends `Cargo.toml` with an empty `[workspace]` table.
It compiles nothing differently: it keeps this folder out of the repository's root workspace, so the tests below run from here.

## Motors after locks

A joint solved its motor rows as a group of their own, ahead of its locked rows.
On a body held away from its center of mass the two undid each other, and each pass removed only `I / (I + m r²)` of the error: a friction torque of 1e6 let a load three studs out fall in four seconds.
The motor rows now join the locked rows' group, behind them, so the locked directions are projected out of each motor row.
A limited row records the reaction it carries through the locks, which `ImpulseJoint::impulses` then includes.
Only impulse joints are changed: multibody joints build their rows elsewhere, and coupled axes were not reproduced.

`a_joint_holds_a_load_out_on_its_arm_up_to_its_torque_limit` in `engine/rook/crates/rook-physics/src/tests/limits.rs` fails on the registry source and passes here.

## Checking it

```sh
cargo test --manifest-path web/vendor/rapier3d/Cargo.toml
```

## Moving to a newer Rapier

Copy the new package from the cargo registry over this folder without its `.cargo-ok`, apply both patches with `patch -p1`, and run the tests.
`VENDORED.md`, `LICENSE-APACHE` and the two patches are the only files here that the package does not hold.
Drop this folder and the two `[patch.crates-io]` lines once a Rapier release carries both changes.
