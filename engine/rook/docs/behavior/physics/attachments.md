# Attachments, constraints and sensors

Attachment axes and constraint debug methods were checked against Studio 0.751.0.7511598 on 2026-12-20.
The other sections come from the local Creator Hub snapshot on 2026-12-19,
and the automated Rook tests run offline.

## Attachment axes

Creator Hub documents `Attachment.Axis` and `SecondaryAxis` as the unit X
and Y directions of the attachment's `CFrame`, and the deprecated methods
`GetAxis`, `SetAxis`, `GetSecondaryAxis` and `SetSecondaryAxis` as
accessors for those properties.
Rook keeps the axes in the attachment's
`CFrame` rotation columns, so `Position`, `Orientation` and the world views
follow every write.

- `SetAxis(axis)` normalizes the new X direction and projects the existing
  Y direction onto the plane perpendicular to it.
  When the new X is parallel to the old Y, the old Z is kept and Y becomes
  `Z × X`, so the frame stays right-handed.
  Studio measured `Axis = +Y` giving `SecondaryAxis = -X`, and the same for
  `WorldAxis` on an unrotated part; a `(3, 4, 5)` axis matched the projection
  exactly.
  Components compare equal when they differ only in the sign of zero.
- `SetSecondaryAxis(axis)` keeps X and projects the given direction onto
  the perpendicular plane. `WorldAxis` and `WorldSecondaryAxis` convert the
  written world direction through the parent part's rotation before the
  same projection.
- A zero, NaN or infinite direction is ignored; this edge case is
  Inference, not measured in Studio.
  Wrong argument types raise the usual
  `Unable to cast <kind> to Vector3` error and
  a missing argument raises `Argument 1 missing or nil`.
- `Attachment:GetConstraints()` returns every Constraint whose
  `Attachment0` or `Attachment1` is the attachment, sorted by instance id
  and deduplicated.
  The returned array is a snapshot; later attachment
  changes don't alter it.
  Constraints outside Workspace still count.

Automated coverage: `rook-lua` test `physics::attachments`.

## Constraint debug forces

Creator Hub documents `Constraint:GetDebugAppliedForce(bodyId)` and
`GetDebugAppliedTorque(bodyId)` as deprecated methods with no further
description, both returning a Vector3.

On 2026-12-20, Studio 0.751.0.7511598 ran two Play sessions in
Glasswake-API.
A server Script and a client LocalScript each tested
both methods on 18 unparented constraint classes.
Each call with body
ID 0 raised `Querying applied forces is not currently supported.`
A nil ID raised `Argument 1 missing or nil`.
The string `x` raised
`Unable to cast string to int`.
A separate attached hinge probe covered
both body IDs, invalid indices, fractional arguments and destruction.

The Lua binding validates the ID before returning the unsupported error.
The physics solver still computes forces and torques internally.
Returning
those vectors to scripts previously made an unsupported query look successful.
The harness keeps paired traces in `out/relay-coverage/world-batches` under
`constraint-family` and `physics-play`.
Other classes, numeric strings,
non-finite values and actively loaded joints remain unverified.

Automated coverage: `rook-physics` test
`constraints::debug_applied_force_and_torque_follow_the_supporting_impulses`
and `rook-lua` test `physics::constraints`.

## FluidForceSensor outputs and SensorBase:Sense

On 2026-12-20, Studio 0.751.0.7511598 ran the fluid sensor probes in
Glasswake-API.
The default configuration kept the automatic outputs
at zero while explicit evaluations returned nonzero drag.

Creator Hub documents `FluidForceSensor.Force`, `Torque` and
`CenterOfPressure` as its fluid-force outputs,
`SensorBase.UpdateType` as `OnRead` (0, default) or `Manual` (1), the
deprecated `SensorBase:Sense(): ()` as recomputing outputs immediately,
and `SensorBase.OnSensorOutputChanged` as firing with no arguments when
an output changes.
Rook implements the aerodynamic approximation in
`rook-physics::fluid` and the script behavior in
`rook-lua/src/api/methods/physics/sensors.rs`:

- Rook approximates each parent by its oriented Size box.
  For relative
  velocity in local coordinates `v`, the force along axis `i` is
  `-density * length(v) * v[i] * area[i]`, where area is the product
  of the two perpendicular dimensions.
  Rook rotates that vector back
  to world space.
  This relationship is inferred from translation probes.
- With spin, Rook samples each face on a 3 by 3 grid.
  It adds the change
  in normal pressure due to rotation, subtracting the translation-only
  term at each sample.
  The rotational coefficient of 1.2 remains an
  approximation.
  Pure spin and combined motion still need comparison
  against additional geometries.
  The solver does not integrate these
  sensor estimates into part motion.
- Studio reported `Workspace.AirDensity` of 0.0012 and zero global wind
  in the test world.
  Rook reads the property including its reflection
  default.
  Density decays to 5% at 100,000 studs and stays fixed below
  zero.
  Nonzero wind has only offline coverage here.
- Automatic readings require a BasePart parent with EnableFluidForces
  and an Experimental or Enabled Workspace.FluidForces mode.
  Enabled
  readings use current pose and velocity, an approximation of frame timing.
- With `UpdateType` `OnRead`, reading Force, Torque or CenterOfPressure
  recomputes all three outputs and fires `OnSensorOutputChanged` once if
  any changed.
  With `Manual`, reads return the stored values and
  `Sense()` recomputes immediately and fires the event on change.
  `OnSensorOutputChanged` fires for Rook's own output changes, not for
  script writes.
- The pinned 0.744 reflection database marks the three outputs ReadOnly,
  and Rook keeps that access: a script reads them, and a write raises
  `Unable to assign property <name>. Property is read only`.
  Creator Hub
  documents them ReadWrite.
  The pinned API data is authoritative until a
  Studio recording proves otherwise (see [keeping up with
  Roblox](../../../CONTRIBUTING.md#keeping-up-with-roblox)), and no such
  recording exists.
  Rook's sensor code updates the outputs internally
  without journaling, so automatic and `Sense()` values still land.
  A
  Studio permission check remains open.
- `Sense()` on a ControllerPartSensor is in [character controllers](character-controllers.md#controllerpartsensor).
- Calling `Sense()` on an instance that isn't a SensorBase raises the usual not-a-valid
  member error.

Automated coverage: `rook-physics` unit tests in `fluid.rs` (density
altitude decay, windward drag scaling, rotation and wind direction) and
`rook-lua` test `physics::sensors` (defaults, OnRead, Manual reads,
denied output writes, Sense, output event count, denied receiver).

## FluidForceSensor:EvaluateAsync

Two server and client Play runs per fixture tested four box sizes
in `fluid-matrix` and a separate 3 by 5 by 7 box at (20, -5, 30) in
`fluid-holdout`.
Raw captures are under the harness directory
`out/relay-coverage/world-batches`.
The latter includes a 45-degree yaw,
diagonal motion and a stationary control.
Air density and wind settings
were unchanged.

Explicit evaluation bypasses the automatic output gates.
The force,
torque and center of pressure are world-space vectors.
Rook uses the
pose origin plus `F × T / |F|²` when force is large enough to define
an offset.
At near-zero force the offset is ill-conditioned and Rook
returns the origin.
Studio returned a large offset for the pure-spin
case.
The model leaves 9 rows of `fluid-matrix`
`drag`, 5 of `fluid-holdout` `drag` and 1 of `fluid_sensor` different.
Some differ only by 0.0001 to 0.0003.
Offline analysis of those rows (harness
`out/relay-coverage/world-batches/fluid-triangle-analysis`) found that
twelve triangles, each pushed at its centroid by
`-0.5 * density * area * length(u) * dot(u, n) * n` with
`u = v + ω × c`, explain every cube row, and that
`(F × T) * |T|² / |F × T|²` fits the captured pressure centers when the
part also moves.
No triangle layout tried explains the 6 by 2 by 2 and 2 by 4 by 3 boxes, so
Rook's model was not changed.
The pure-spin center stays unresolved: the captured offset is a quotient of
residual forces near 1e-6.
An orphan returned three zero vectors.
The native call remains
synchronous despite the yielding declaration.

Automated coverage: `rook-lua` test `physics::sensors::fluid_force_sensor_evaluate_async`
(types, opposing drag, speed-squared ratio 4, spin torque, altitude 5%,
repeat stability, orphan zero, argument errors).

## 2026-12-19 Sensor output cache invalidation (BE-507)

Does a Manual read disable later automatic updates?
The [SensorBase.UpdateType declaration](https://create.roblox.com/docs/reference/engine/classes/SensorBase#UpdateType) distinguishes explicit sensing from reading an output.
In the native Lua test `manual_read_does_not_disable_later_on_read`, a Manual sensor sampled X velocity.
The part then moved along Y.
Before the fix, switching to OnRead still returned X drag because the Manual read had registered a direct property lookup for the class.
All three FluidForceSensor outputs now check the current mode on every read.
Manual reads preserve the sample and OnRead recomputes it.
This test checks the direction of drag in Banana.
A Studio capture and a numerical comparison of the force remain open.

When a script writes `AlignOrientation.PrimaryAxis` onto the line of `SecondaryAxis`, the secondary axis that replaces it is `(old PrimaryAxis × old SecondaryAxis) × new PrimaryAxis` (measured, `studio-queue-5/properties`, `align_secondary_axis`).
