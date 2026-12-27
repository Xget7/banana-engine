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
`rook-lua-space/src/api/methods/physics/sensors.rs`:

- Rook splits the surface of a block, wedge, corner wedge or 23-sided cylinder into triangles.
  A rectangle is cut from the second to the fourth corner of its face, and a cylinder cap is a fan from its center.
- Each triangle is pushed at its centroid by
  `-0.5 * density * area * length(u) * dot(u, n) * n`, where `n` is its outward normal, `u = v + ω × c`, and `c` runs from the shape's center of mass to the centroid.
- A triangle with more than 9.5% of the shape's surface is also cut into four at its edge midpoints, and its push is `F4 + (F4 - F1) / 3`.
  A triangle whose longest edge squared is at least 12 times its area is not cut.
  Both thresholds are fitted: captures put the area share between 8.7% and 10%, and only the 8 by 1 by 1 box bounds the sliver limit.
- A ball of radius `r` takes no triangles.
  With `v` and `ω` in its own axes, `s = length(v)`, `m = length(ω) * r` and `T = (1, -1, 0)`, its force is
  `-2.06054 * density * r^2 * (s + 0.8058 m) * v + 0.0017577 * density * r^3 * (m + 0.607 s) * T * ω`,
  and its torque is `-0.007944 * density * r^4 * (m + 1.129 s) * ω + 0.001067 * density * r^3 * (s + 0.8058 m) * T * v`.
  Balls of 1 to 16 studs follow the same powers of `r`.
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

Automated coverage: `rook-physics` unit tests in `fluid.rs` (captured spin and motion rows, refinement, density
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
pose origin plus `(F × T) * |T|² / |F × T|²` when force and torque are large enough to define
an offset.
At near-zero torque the offset is ill-conditioned and Rook
returns the origin.
Studio returned offsets of thousands of studs for pure spin, which are quotients of residual forces near 1e-6.

The triangle rule above was fitted on 2026-12-24 to `studio-queue/sensors-fluid` `evaluate_shapes`, `fluid-matrix`, `fluid-holdout` and `uncaptured-meshes-collections-fluid` `fluid_spin`.
It matches the block, wedge and corner wedge rows to their printed digits.
These still differ:

- A cylinder that moves and spins at once: Studio's force along the axis is up to 45% larger.
- A ball moving along X or Y, or spinning about the axis it moves along, reports a large pressure center from a residual torque across its force.
- Studio's automatic outputs read zero before the part's first physics step and after a same-frame velocity write (`studio-queue/sensors-fluid` `sense_moving`), and Rook computes them at once.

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
Studio prints the zero that formula leaves with its sign (`-0` in that probe), but `0` for the X of `SecondaryAxis` set to (1, 2, 3) with the default primary, where Rook prints `-0` (`sweep-08`).
