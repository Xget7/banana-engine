# Attachments, constraints and sensors

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19; the automated Rook tests run offline.

## Attachment axes

Creator Hub documents `Attachment.Axis` and `SecondaryAxis` as the unit X
and Y directions of the attachment's `CFrame`, and the deprecated methods
`GetAxis`, `SetAxis`, `GetSecondaryAxis` and `SetSecondaryAxis` as
accessors for those properties.
Rook keeps the axes in the attachment's
`CFrame` rotation columns, so `Position`, `Orientation` and the world views
follow every write.

- `SetAxis(axis)` normalizes the new X direction and projects the existing
  Y direction onto the plane perpendicular to it; when the new X is
  parallel to the old Y, an orthogonal direction is chosen so the frame
  stays right-handed.
- `SetSecondaryAxis(axis)` keeps X and projects the given direction onto
  the perpendicular plane. `WorldAxis` and `WorldSecondaryAxis` convert the
  written world direction through the parent part's rotation before the
  same projection.
- A zero, NaN or infinite direction is ignored; this edge case is
  Inference, not measured in Studio.
  Wrong argument types raise the usual
  `invalid argument #1 to 'SetAxis' (Vector3 expected, got ...)` error and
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

Rook maps `bodyId` 0 to the body holding `Attachment0`'s part and 1 to
`Attachment1`'s part (Inference: Roblox doesn't document the index).
After a simulated step it returns the impulse joint's linear impulse
transformed to world axes and divided by the 240 Hz substep duration,
and its torque as the angular row impulse plus the lever arm of that
force about the body's center of mass.
Thus a 2 × 2 × 2 plastic cube
(mass 5.6) hanging from an anchored hinge reports about 1098.7 units
upward on the free side and the opposite force on the anchor side; a
bar held by two ball sockets reports equal and opposite torques at its
ends.
Other body ids, unparented or disabled constraints, bodies without
a simulated joint, and mover constraints report the zero vector.
Motor and limit impulses aren't included yet.
A missing `bodyId` raises
`Argument 1 missing or nil` and a non-numeric one raises
`Unable to cast <type> to int64`.

Automated coverage: `rook-physics` test
`constraints::debug_applied_force_and_torque_follow_the_supporting_impulses`
and `rook-lua` test `physics::constraints`.

## FluidForceSensor outputs and SensorBase:Sense

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19; automated tests run offline.

Creator Hub documents `FluidForceSensor.Force`, `Torque` and
`CenterOfPressure` as its fluid-force outputs,
`SensorBase.UpdateType` as `OnRead` (0, default) or `Manual` (1), the
deprecated `SensorBase:Sense(): ()` as recomputing outputs immediately,
and `SensorBase.OnSensorOutputChanged` as firing with no arguments when
an output changes.
Rook implements the aerodynamic approximation in
`rook-physics::fluid` and the script behavior in
`rook-lua/src/api/methods/physics/sensors.rs`:

- The parent BasePart is approximated by its `Size` box.
  Each of the six
  faces is sampled on a 3 × 3 grid, and each sample moving into the air
  gets flat-plate normal pressure `0.5 * rho * Cd * A * (v_rel · n)^2`
  opposing its normal relative motion, where `v_rel` includes
  `Workspace.GlobalWind`, the linear velocity and `angularVelocity × r`.
  Tangential drag, wake effects, turbulence, non-box shapes and
  Roblox's unpublished beta coefficients are not modelled
  (`Cd = 1.2` is an Approximation).
- Air density defaults to sea level 0.00129 RMU/stud³, reads
  `Workspace.AirDensity` when set, decays to 5% at 100,000 studs above
  zero and is fixed below zero.
  Assessment uses the pose's Y coordinate.
- Automatic sensor outputs read the parent part's `CFrame`,
  `AssemblyLinearVelocity` and `AssemblyAngularVelocity`; a sensor with
  no BasePart parent reports zero.
  Rook doesn't gate the sensor on
  `Workspace.FluidForces` or `BasePart.EnableFluidForces` because its
  physics step doesn't integrate aerodynamic forces (Approximation).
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
- `Sense()` on a non-FluidForceSensor SensorBase does nothing; calling it
  on an instance that isn't a SensorBase raises the usual not-a-valid
  member error.

Automated coverage: `rook-physics` unit tests in `fluid.rs` (density
altitude decay, windward drag scaling, rotation and wind direction) and
`rook-lua` test `physics::sensors` (defaults, OnRead, Manual reads,
denied output writes, Sense, output event count, denied receiver).

## FluidForceSensor:EvaluateAsync

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19; automated tests run offline.

`FluidForceSensor:EvaluateAsync(linearVelocity, angularVelocity, cframe)`
returns three Vector3 values (Force, Torque, CenterOfPressure) computed
for the sensor's parent BasePart at the supplied world pose and
velocities using the same `rook-physics::fluid` model as the automatic
outputs (box faces sampled 3 × 3 with flat-plate normal pressure, wind
from `Workspace.GlobalWind`, altitude-dependent air density, and center
of pressure as `F × T / |F|²`).
Rook evaluates it synchronously and
immediately; the Creator Hub lists it as yielding, and no frame delay is
modelled.
A sensor with no BasePart parent returns three zero vectors
(Inference).
Missing or wrongly typed arguments raise the usual
`Argument N missing or nil` or `invalid argument #N to 'EvaluateAsync'
(Vector3/CFrame expected, got ...)` errors.
It does not modify the
sensor's stored output properties.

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
