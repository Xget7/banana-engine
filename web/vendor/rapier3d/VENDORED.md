# rapier3d 0.36.1, with local changes

This is the `rapier3d 0.36.1` package from crates.io (Apache-2.0, see `LICENSE-APACHE`; source at https://github.com/dimforge/rapier), with the patches in this folder applied.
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

## Sleeping supports

`sleeping-support.patch` lets a physics hook decide whether an approaching body wakes a sleeping one.
Until it does, the sleeper holds the load like a fixed body and the two keep separate sleep timers.
The pair still reports contact events and the solver checks it each step.
When the support wakes, Rapier joins the islands without reporting a second contact start.
The default hook wakes on contact as before.

`load-on-sleeper.patch` goes on after the others and keeps such a contact as soft as one between two moving bodies.
With the sleeper fixed, the effective mass of the contact is that of the load alone, which made a load of 100 times the support's mass sink 0.001 studs for the 0.056 of Studio.
The softness and the creep of the contact sink are now multiplied by the sum of both masses over the support's.

The measurements and the rule are in `engine/rook/docs/behavior/physics/sleeping.md`.
The regression is `a_resting_support_wakes_on_impact_or_when_its_floor_leaves` in `engine/rook/crates/rook-physics/src/tests/contacts.rs`.

## Motors after locks

A joint solved its motor rows as a group of their own, ahead of its locked rows.
On a body held away from its center of mass the two undid each other, and each pass removed only `I / (I + m r²)` of the error: a friction torque of 1e6 let a load three studs out fall in four seconds.
The motor rows now join the locked rows' group, behind them, so the locked directions are projected out of each motor row.
A limited row records the reaction it carries through the locks, which `ImpulseJoint::impulses` then includes.
Only impulse joints are changed: multibody joints build their rows elsewhere, and coupled axes were not reproduced.

`a_joint_holds_a_load_out_on_its_arm_up_to_its_torque_limit` in `engine/rook/crates/rook-physics/src/tests/limits.rs` fails on the registry source and passes here.

## Contact sink

A soft contact scales its impulse by `cfm_factor` in every substep, so at rest it gives way at `cfm_coeff * impulse / effective mass` and sinks until its bias makes up for that.
The effective mass is that of the lighter body and the impulse carries the whole load, so a light body sank in proportion to the load over its own mass: 0.139 studs under 100 times it, at 60 Hz.

`IntegrationParameters::contact_sink` and `static_contact_sink` set how contacts between moving bodies and with fixed ones give way instead.
Both are `None` by default, which solves every contact as before.
Down to `depth` nothing pushes the bodies apart, and they sink at `creep` times the acceleration their contact holds back.
Past `depth` the contact is the spring of its softness again, with `share` of its compliance.
A physics hook turns the free depth off for one manifold with `sinks`.

`contact_strike` bounds what a struck contact gives back, for `FrictionModel::Coulomb`.
A point still closing faster than `speed` after a substep is struck, and takes into the next substep the impulse it already carried plus what stops `gain` more of its speed.
One past `depth` that was not closing at `speed` when the step began is wedged, not struck, and carries its whole impulse.

A point stays plainly soft where a body of the contact has an active impulse joint and where its bias is at `max_corrective_velocity`, which keeps impulses finite where none satisfies the contact.
Multibody contacts and the `block-solver` feature ignore both.

`a_light_cube_holds_a_heavy_one_as_firmly_as_in_studio` in `engine/rook/crates/rook-physics/src/tests/contacts.rs` fails without them and passes with them.

## Small motion

`small-motion.patch` goes on last.
A creeping contact moves its body 1e-5 studs in a step, which adding to a 32-bit position rounds away above about 100 studs.
With a contact sink set, `RigidBody` keeps what each substep's addition lost and adds it to the next one.

## Friction at each point

`FrictionModel::Coulomb` limited the friction of a contact point to a circle, along axes that ignore the slip.
Studio limits a resting point along each world axis by itself, and once a point slides its friction acts only against the slip.
Each point now takes its axes from its own slip at the start of the step: above 0.75 studs a second the first axis follows the slip and the second carries nothing, and below it both are limited separately.
Contacts of multibodies follow the same rule.
`FrictionModel::Simplified` is unchanged, and Rook selects `Coulomb`.

`a_part_spinning_as_it_slides_is_slowed_at_each_contact` and `a_car_driven_on_one_side_breaks_away_and_circles` in `engine/rook/crates/rook-physics/src/tests/powered.rs` fail on the registry source and pass here.

## Rolling contact in the Coulomb solver

Apply `rolling-radius.patch` after `friction-at-each-point.patch` and the contact sink changes.
A contact hook can set `SolverContact::rolling_radius` in 3D.
A positive value gives the first body's radius, a negative value the second body's radius, and zero keeps the ordinary point contact.
This uses the spare scalar in the SIMD contact.

The solver computes contact velocity, torque and effective mass at the rim as usual.
When building the anchors that track separation between substeps, it moves the rolling anchor toward the axle by that radius along the inward normal.
Rebasing the distance after this move preserves the initial separation.
A turn about the axle can then transfer friction without opening a gap underneath the wheel.
Rook solves friction in the unbiased pass, where the tangent constraints use velocity alone.

The measurements are in [friction](../../../engine/rook/docs/behavior/physics/friction.md#a-car-sliding-across-its-wheels).
The regression is `a_steered_car_recovers_from_a_sideways_slide` in `engine/rook/crates/rook-physics/src/tests/vehicles.rs`.

## Bearing friction

Apply `bearing-friction.patch` after the joint motor changes.
A revolute impulse joint may supply moving and resting coefficients in `GenericJoint::bearing_friction`.
The default is zero for both.
A joint that opts in uses a scalar row along the pin, after the locks, motor and limits.
For each reaction row, subtract the torque of the linear impulse about the center of mass to recover the couple at the anchor.
The magnitude of the sum perpendicular to the pin gives the load, even when the lock rows have been orthogonalized.
The row can stop the spin within the resting limit and otherwise opposes it at the moving limit.
Rook's measurements and coefficients are in [joints](../../../engine/rook/docs/behavior/physics/joints.md#friction-at-a-hinge).

## Checking it

```sh
cargo test --manifest-path web/vendor/rapier3d/Cargo.toml
```

## Moving to a newer Rapier

Copy the new package from the cargo registry over this folder without its `.cargo-ok`, apply each patch in this folder with `patch -p1`, and run the tests.
`VENDORED.md`, `LICENSE-APACHE` and the patches are the only files here that the package does not hold.
Drop this folder and the two `[patch.crates-io]` lines once a Rapier release carries all the changes.
