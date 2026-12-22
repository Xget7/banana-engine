# Character controllers

Added 2026-12-22 from the Creator Hub class references and release notes 571, 598, 653, 691, 714 and 725.
Nothing here has been compared in Studio.
Each inferred point names the queued probe that asks it, in the harness under `out/relay-coverage/studio-queue-2/constraint-motion`.
The code is `rook_physics::manager`, and `rook_physics::sensing` holds the rays it shares with the Humanoid.

## ControllerManager

As documented:

- The manager drives `RootPart` with `ActiveController`, one controller at a time.
- `ActiveController` stays set when the controller cannot run, and is tried again every frame.
  Nil stops the manager.
- `Active` is true only for the controller that is driving, and scripts cannot write it.
- A GroundController needs a floor from `GroundSensor`, and a ClimbController needs a surface from `ClimbSensor`.
- The target velocity is `MovingDirection` times `BaseMoveSpeed` times the controller's `MoveSpeedFactor`.
- `FacingDirection` and `UpDirection` become unit vectors when set.
  A zero, NaN or infinite `UpDirection` is ignored.

Inference:

- `MovingDirection` keeps the length a script gives it, and a length over 1 moves no faster than 1 (`controller_sensing`).
- A zero `FacingDirection` stays zero and asks for no turn (`controller_sensing`, `controller_air_swim`).
- The manager, the controller and the root must be in Workspace, the controller must be a child of the manager, and the root's assembly must not be anchored (`controller_sensing`).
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
- The lift is a spring of 2890 and a damper of 119 per unit of mass, the Humanoid's legs.
  It never rises faster than gravity can stop at the offset.
- An `AccelerationTime` or `DecelerationTime` of 0 is limited by friction alone.
- Friction limits the push along the floor to the mixed friction times the force that holds the root up.
- The floor takes the opposite force at the point the sensor hit.
- Speed is relative to the floor, so a moving or conveyor floor carries the root.
- Turning has no torque limit, because the class has no property for one.
- Standing up and turning close 85 of the remaining angle a second, up to their speed limits.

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
- It speeds up by at most 143 studs a second each second, the Humanoid's swimming.
- The turn about the root's Y axis runs at `BaseTurnSpeed` without a torque limit.

## ClimbController

As documented:

- It does nothing without a sensor that finds a surface.
- `MoveMaxForce` limits the force that moves and holds the root.

Inference (`controller_climb`):

- It moves along the surface, holds the root against gravity, keeps its distance and does not pull it closer.
- It turns the root to look at the surface, within `BalanceSpeed` and `BalanceMaxTorque`.

## ControllerPartSensor

As documented:

- Floor looks down world Y, and Ladder looks along the parent's front.
- A ladder is looked for from `LadderSearchOffset` under the part's centre to `LadderSearchHeight` above that point.
  Neither goes below 0.
- `OnRead` works the outputs out when a script reads one, and `Manual` leaves them as they are.
- `Sense` works them out at once.
- `OnSensorOutputChanged` fires when an output changes, by the sensor or by a script.
- `SensedMaterial` is the floor's material, terrain included (release note 714).

Inference (`controller_sensing`, `controller_climb`):

- `SearchDistance` starts at the part's lower face for a floor and at its front face for a ladder.
- It feels what a Humanoid feels: five rays for a floor, a truss or parts with gaps for a ladder, nothing with `CanCollide` off and nothing under a NoCollisionConstraint.
- `ClassicFloor` and `ClassicLadder` answer as `Floor` and `Ladder` do.
- `HitFrame` is the hit point without a rotation.
- With nothing sensed the part is nil, the material Air, the normal straight up and `HitFrame` the origin.
- A manager senses for itself, so it neither writes the outputs nor fires `OnSensorOutputChanged`.
- With a `Manual` sensor the manager stands on or climbs the `SensedPart`, `HitFrame` and `HitNormal` that were set.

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
