# Character controllers

Added 2026-12-22 from the Creator Hub class references and release notes 571, 598, 653, 691, 714 and 725.
The controller and sensor rules marked with a `studio-queue` set were compared in Studio on 2026-12-22, and the rest has not been.
Each inferred point names the queued probe that asks it, in the harness under `out/relay-coverage/studio-queue-2/constraint-motion`.
The code is `rook_physics::manager`, and `rook_physics::sensing` holds the rays it shares with the Humanoid.

## ControllerManager

As documented:

- The manager drives `RootPart` with `ActiveController`, one controller at a time.
- `ActiveController` stays set when the controller cannot run, and is tried again every frame.
  Nil stops the manager.
- Scripts cannot write `Active`.
- A GroundController needs a floor from `GroundSensor`, and a ClimbController needs a surface from `ClimbSensor`.
- The target velocity is `MovingDirection` times `BaseMoveSpeed` times the controller's `MoveSpeedFactor`.
- `FacingDirection` and `UpDirection` become unit vectors when set.
  A zero, NaN or infinite `UpDirection` is ignored.

Measured in Studio (`controller_sensing`, `studio-queue-6/controllers`, `controller_active`):

- A manager writes `Active` on its `ActiveController` alone, so the controller it switched away from stays `true`.
- A nil `ActiveController` makes the controller the manager last ran `false`.
- A GroundController of a manager with no `GroundSensor` feels the floor itself, holds `GroundOffset` over it and walks (`controller_sensorless`).
  Without a floor it is not `Active` and the root falls free.

Inference:

- Without a `GroundSensor` it looks `GroundOffset` plus 1 stud down.
- `MovingDirection` keeps the length a script gives it, and a length over 1 moves no faster than 1 (`controller_sensing`).
- A zero `FacingDirection` stays zero and asks for no turn (`controller_sensing`, `controller_air_swim`).
- The manager, the controller and the root must be in Workspace, and the root's assembly must not be anchored (`controller_sensing`).
- The `ActiveController` need not be a child of the manager (`controller_sensing`).
- Two managers on one assembly do not add up: the one made first drives.
- The controller acts on the whole assembly of the root, at its centre of mass.

## GroundController

As documented:

- Under `GroundOffset` a force raises the root, and over it nothing does.
- `AccelerationTime` and `DecelerationTime` are the seconds from rest to full speed and back, for moving and not for turning.
- `Friction` and `FrictionWeight` mix with the floor's own as two parts' do, and limit the push along the floor.
- `BalanceMaxTorque` and `BalanceSpeed` limit how it stands up, and `BalanceRigidityEnabled` ignores both.
- It turns whatever the friction (release note 571) and does not slide after landing on a slope (release note 653).

Inference (`controller_ground`):

- `GroundOffset` is measured from the root's lower face, as `HipHeight` is, along `UpDirection`.
- A root under 99% of the offset moves up at 10 studs a second to it, with no speed of its own, whatever its mass, `GroundOffset`, `BaseMoveSpeed` and `MoveSpeedFactor` (`physics-movers`, `physics-rise`).
- From there up to the offset it is held where it is, and above the offset gravity alone acts on it.
  A root rising faster than 10 studs a second is left free (Approximation).
- A falling root stops at the first step at or under the offset.
  Studio steps the controller less often than Rook and catches a fast fall up to 0.1 studs lower (Approximation).
  Measured in Studio 2026-12 (`physics-rise`): a root let go 0.005 above its offset rests 0.0016 above it, one let go 0.02 above rests 0.0005 under it, and Rook rests at 0.0027 and 0.0091 under.
  Studio's two rests are whole steps of 1/240 s of fall that add the speed before moving; Rapier's substeps fall less, and no one stop height gives both.
- An `AccelerationTime` or `DecelerationTime` of 0 is limited by friction alone.
- Friction limits the push along the floor to the mixed friction squared times the force that holds the root up (measured at 0.1, 0.3, 0.5, 1 and 2, `physics-movers`).
- The floor takes the opposite force at the point the sensor hit. It wakes a sleeping floor only when it would accelerate it by 0.25 studs/s² or more ([sleeping](sleeping.md)): a floating floor of 5000 mass under a root of 4 falls 0.16 studs/s² and stops after half a second (`controller_ground`).
- Speed is relative to the floor, so a moving or conveyor floor carries the root.
- Turning has no torque limit, because the class has no property for one.
- Standing up closes 24.4 of the remaining angle a second, up to `BalanceSpeed`, and `BalanceMaxTorque` limits how fast it starts and stops, so a weak one swings past upright (`physics-movers`).
- Turning, and balance in the air, close 85 of the remaining angle a second, up to their speed limits.

## AirController

As documented:

- `MoveMaxForce` limits the push, `TurnMaxTorque` the turn, and `BalanceMaxTorque` and `BalanceSpeed` the balance.
- `MaintainLinearMomentum` and `MaintainAngularMomentum` keep the speed and the spin when no direction is given, and without them the controller brakes.

Inference (`controller_air_swim`):

- It pushes only across `UpDirection`, so gravity acts as on any part.
- A root faster than its target is slowed to it.
- No `FacingDirection` is what gives no turn, so a manager with one always steers.

## SwimController

As documented:

- It moves and turns the root in every direction.
- `PitchMaxTorque`, `PitchSpeedFactor`, `RollMaxTorque` and `RollSpeedFactor` limit the turns about the root's own X and Z axes.

Inference (`controller_air_swim`):

- It holds the root against gravity whether or not there is water.

Measured in Studio (`controller_air_swim`, `controllers`, `studio-queue-5/motion`):

- It reaches the target velocity at once.
- It turns the root's up vector toward `FacingDirection`, so a level `FacingDirection` lays the root down.
- It pitches and rolls at the same time, each at its own speed, and levels the roll as it goes.

## ClimbController

As documented:

- It does nothing without a sensor that finds a surface.
- `MoveMaxForce` limits the force that moves and holds the root.

Inference (`controller_climb`):

- It moves along the surface, holds the root against gravity, keeps its distance and does not pull it closer.
- It turns the root to face against the sensed normal, within `BalanceSpeed` and `BalanceMaxTorque`.

Measured in Studio (`studio-queue-5/motion`):

- It moves along the horizontal part of `MovingDirection`, at the speed of the whole vector.

## ControllerPartSensor

As documented:

- Floor looks down world Y, and Ladder looks along the parent's front.
- A ladder is looked for from `LadderSearchOffset` under the part's centre to `LadderSearchHeight` above that point.
  Neither goes below 0.
- `OnRead` works the outputs out when a script reads one, and `Manual` leaves them as they are.
- `Sense` works them out at once.
- `OnSensorOutputChanged` fires when an output changes, by the sensor or by a script.
- `SensedMaterial` is the floor's material, terrain included (release note 714).
- An output a script writes reads back as written until the next frame (measured for `SensedPart` written nil, set `physics` `controller_sensing`).

Measured in Studio (`floor_sensor_profile`, `floor_sensor_shape`):

- `Floor` casts a shallow pyramid down, which turns with the part.
- Its point is at the bottom of the part's box scaled by 0.95, and its rim is that box's footprint 0.2 studs higher.
- Its edges and corners are rounded by about 0.01 studs inside the point's depth, so on a sloped floor the hit lies that far times the floor normal's horizontal part to the side (Fitted).
- One more rim corner lies ahead on the look axis, 1.5 times as far out as the front edge.
- `HitFrame` is where the pyramid touches and `HitNormal` is the normal of that contact.

Rook uses the contact rule inferred from `floor-sensor-edge` and `floor-sensor-edge103` (BE-608).

- For a box floor, sweep the six corners of the pyramid's core, leaving a gap of 0.01 studs for the rounding.
  Use the [shape cast](queries.md#where-a-shape-cast-reports-its-contact-2026-12-22) corner pairs to find the point on the floor and the last closing direction for the normal.
  A box thinner than 0.05 studs presents a 0.05 stud face to the sensor.
- When the floor's edge lies flat against a side of the pyramid, either end can pair with the lower corner.
  The first support direction and the order of the edges of the nearest triangle decide which end.
  Keep the sign of a zero component when selecting a corner of the floor.
  For three retained differences `a`, `b` and `c` in insertion order, project the origin onto the plane through `b` with normal `(a - b) × (b - c)`.
  Reversing an edge can change a zero's sign and mirror the point even on a long floor.
  Use the triangle's signed areas for the weights to avoid cancellation when the edge is long and the triangle narrow.
  Subtract the rounding radius along the current direction before projecting the remaining gap.
  Close it to within four single-precision epsilons in studs.
- Studio changed the end it takes between builds 7511598 and 7511605, on 52 of 124 short edges and 74 of 160 long edges of `floor-sensor-edge`.
  Rook follows 7511605 and matches every row of both sets to the three decimal places the scripts report.
  Normals near the corner of a thin box remain approximate.
  In 140 further casts onto a 0.05 stud square where the magnitudes of the two horizontal offsets differed by at most 1/1024 stud, 123 normals differed at six decimal places.
  The largest absolute error in a component was 0.018041.
- Where a floor as steep as a side of the pyramid lies flat on it, Studio reports a point up to the whole side away, and Rook does not reproduce which (Approximation).

Inference (`controller_sensing`, `controller_climb`):

- `SearchDistance` starts at the part's front face for a ladder and at its lower face for `ClassicFloor`.
- `ClassicFloor` casts the five rays a Humanoid does, a ladder looks for a truss or parts with gaps, and neither feels a part with `CanCollide` off.
- `ClassicLadder` answers as `Ladder` does.
- `HitFrame` is the hit point without a rotation.
- With nothing sensed the part is nil, the material Air and `HitFrame` the origin.
- With a `Manual` sensor the manager stands on or climbs the `SensedPart`, `HitFrame` and `HitNormal` that were set.

Measured in Studio (`controller_sensing`, `controller_climb`):

- A floor sensor feels a part that a NoCollisionConstraint keeps its own part from touching.
- A ladder's `HitNormal` is the horizontal back direction of the sensor's part, whatever face it hit.
- `HitNormal` keeps its last value when nothing is sensed.
- The sensor a manager is using is brought up to date every frame, and fires `OnSensorOutputChanged`.

## A Humanoid on the same root

As documented, `Humanoid.EvaluateStateMachine` off means no forces, no sensing and no state changes of its own.
A script can still change its state, and the state events fire.

Inference (`controller_sensing`):

- While a manager has an `ActiveController` it can use, the Humanoid on that assembly acts as if `EvaluateStateMachine` were off, even when the controller is not `Active`.
  Only one of the two ever drives the root.
- With `ActiveController` nil, the Humanoid drives as usual.
- `EvaluateStateMachine` off also reads `FloorMaterial` as Air and does not lock the root upright.

## Who simulates

The side that simulates the root's assembly runs the controller: the server, or the client that owns it.
Every side works `Active` out from the same sensing.
A controller keeps nothing between steps, so a change of owner needs no hand-over of its own.
A moving assembly given to a client steps back once on the server by the network delay, with a LinearVelocity as with a controller.

Automated coverage: `rook-engine` tests `scripting::controllers`.
