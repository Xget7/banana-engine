# Seats

Not yet checked against Studio: measured on Roblox's servers on 2026-12-13, through Open Cloud Luau execution in a place with R6 and R15 characters made by `Players:CreateHumanoidModelFromDescription`.
That session steps no physics and has no players, so what needs either (the touch that seats, the jump that leaves, who simulates the car) follows Roblox's documentation and is marked so.

How a `Seat` or a `VehicleSeat` holds a character: `rook_lua_characters`'s `methods::characters::seats`, the Seated state in `rook_physics` and the session host.

## The weld is the sitting

A seat holds a character by a `Weld` named `SeatWeld`, parented to the seat, with `Part0` the seat and `Part1` the character's root part.

- `Seat.Occupant`, `Humanoid.SeatPart` and `Humanoid.Sit` follow the weld, whoever made it: a weld a script makes by hand seats its Humanoid too.
- Both of the weld's frames are turned -90 degrees about X.
- For R6 the weld holds the seat's top 0.5 studs under the root part's bottom (root 2 high, whatever its `HipHeight`).
- For R15 the weld's `C1` height is the sum of the root's `RootRigAttachment` height, minus the `LowerTorso`'s, plus the `LowerTorso`'s `LeftHipRigAttachment` height, minus half the `LeftUpperLeg`'s depth, each only where its part and attachment exist (measured, `studio-queue-19/vehicles`).
  A real R15 character comes to 1.4864 studs below its root's center, the same at `HeightScale` 0.9, 1 and 1.05.
  The joint, the torso's own position, `HipHeight` and the root's size don't count.
  Inferred: the depth counts without a hip attachment on the leg, and a right leg that differs counts for nothing.
- Neither `Occupant` nor `SeatPart` replicates, so server and client each keep them from the welds they see.

## Sitting down

- `Seat:Sit(humanoid)` and `VehicleSeat:Sit(humanoid)` seat it at once.
  An occupied seat warns, and a Humanoid sitting elsewhere leaves that seat without being taken by this one.
- A client's `Sit` on a seat that client made does nothing, whether the seat is anchored, loose or inside the character (measured, `studio-queue-18/vehicles`).
- A client's `Sit` for its own character on a seat that came from the server changes nothing at once: the server makes the weld, and `Sit`, `Occupant`, `SeatPart` and `SeatWeld` follow when it replicates (measured, `studio-queue-19/player`).
- The character goes to the seat, and the joined assembly keeps the seat's place and motion, not the character's (measured in Studio with `Seat:Sit` on a loose seat).
- A character that touches an enabled, free seat is seated (creator-docs, Seat).
  The server makes the weld, also for an NPC that a player simulates (Studio 0.751, set `be633-walksit`).
  When a player simulates the character, the seat takes it only on its first touch: a part that begins to touch while another of its parts already does seats nobody.
  An NPC on a seat whose `PlatformStand` ends therefore stands up when a player simulates it and is seated again when the server does (Studio 0.751, set `be633-seattouch`).
- `Disabled = true` stops only seating by touch: an explicit `Sit` still seats the Humanoid, from the server or from a client for its own character.
  Inferred from library vehicles, which disable every seat and call `Sit` from a `ProximityPrompt` (Police Car `6418230807`), and not measured on its own.
- `Humanoid.Seated` fires with `true` and the seat, which the control scripts that drive a `VehicleSeat` count on.

## Getting up

- The Humanoid leaves the seat when it leaves the Seated state: a jump, `Sit` turned off, or death.
  A jump off a seat, by `Jump` or `ChangeState(Jumping)`, goes through `Jumping` and `Freefall` (measured, set `npcstate103`), while `Jump` from a sit with no seat goes straight to `Running`.
  Whoever simulates the Humanoid ends the sitting: a client destroys its copy of the weld and tells the server, as Roblox's client does.
- `Occupant` and `Sit` clear at once.
- A script that turned `Sit` off can seat the Humanoid on another seat at once, before it has left the first (measured in Studio 0.751 Play, probe `behavior-tools`).
- A seat refuses the Humanoid that left it for 3 seconds, per character and per seat (creator-docs, Seat).
  Another seat takes it at once, so a jump out of a car can land a character on the car's next seat.

## VehicleSeat controls

- The whole and the fractional controls follow each other: `Throttle = 1` reads `ThrottleFloat` 1, and `SteerFloat = 0.6` reads `Steer` 1, the nearest whole number.
- The driver's client sets `Throttle` and `Steer`, and Roblox replicates them to the server (creator-docs, VehicleSeat).
- They go back to 0 when the driver leaves (creator-docs, VehicleSeat).

## Driving hinges

Measured in Studio 2026-12-23 (`studio-queue-20/seatdrive`, probes `seat_drives_hinges` and `seat_drive_law`), on a four-wheeled car with cylinder wheels on flat ground:

- A `VehicleSeat` drives the `Rotate` joints that join its assembly to other parts, whether a Hinge surface made them or a script did.
  A `RotateV` (Motor surface) and a `HingeConstraint` are not driven.
- `AreHingesDetected` counts those joints, and reads 0 for an anchored seat.
- A seat destroyed below `FallenPartsDestroyHeight` reads 0 too (`studio-queue-21/seatopen`, the `real_air` car).
- No occupant is needed: a script's `ThrottleFloat` drives the car.
- The whole `Throttle` and `Steer` drive it: a `ThrottleFloat` of 0.5 drives as 1 does, one of 0.3 leaves the car still, and a `SteerFloat` of 0.3 drives straight (`studio-queue-21/seatopen`, probe `seat_drive_open`).
- Acceleration grows in proportion to `Torque`: about 5.1, 11, 22 and 46 studs/s² for 0.25, 0.5, 1 and 2, with 4 wheels of radius 2 under 68.8 units of mass.
- The car settles about 0.55 studs/s under `MaxSpeed` (9.44 for 10, 24.45 for 25, 49.46 for 50).
- After the throttle returns to 0 the wheels brake, and the speed falls by about 0.64 of itself a second.
- With `SteerFloat` 1 and `ThrottleFloat` 1 the wheels on the seat's left turn and those on its right stay still.
- Throttle 1 turns the wheels so that the car moves toward the seat's back.

The floor of `seat_drive_law` is inside each car's model, so its `air` cars are lifted with their floor and are on the ground.

The torque was then measured on cars held in the air at a set velocity, with wheels spinning at a set speed (Studio 0.751, sets `be611-law` and `be611-law2`, 2026-12-29):

- What limits the drive is the speed of the car, not of its wheels: `|velocity|` of the seat's assembly in any direction, so a fall or a slide counts too.
  The wheels of a car that slips or hangs in the air spin up to 240 rad/s.
- Each joint gets 1000 × `Torque`, whatever the size of its wheel.
- Without steer that torque falls to 0 over the last stud a second before `MaxSpeed` - 0.5: half of it at 7 for a `MaxSpeed` of 8, and a tenth at 7.4.
  From there to `MaxSpeed` the wheels roll free, and from `MaxSpeed` on the same torque holds them still.
- With steer the torque stays whole up to `MaxSpeed`, and how fast the car already turns sets its size: see [turning](#how-fast-a-steered-car-turns).

| `TurnSpeed` | Throttle | Steer | Left, right |
|---|---|---|---|
| above 0 | 1 | 1 | forward, held |
| above 0 | 1 | -1 | held, forward |
| above 0 | -1 | 1 | back, held |
| above 0 | -1 | -1 | held, back |
| above 0 | 0 | 1 | forward, back |
| above 0 | 0 | -1 | back, forward |
| 0 or less | 1 | any | forward, forward |
| 0 or less | -1 | -1 | back, back |
| 0 or less | -1 | 1 | back, forward |
| 0 or less | 0 | any | held, held |

- With no throttle and no steer the joints brake with 100 × `Torque` for each radian a second they turn, up to 1000 × `Torque`.
- A held wheel in the air shakes by what the torque turns it in 1/240 s, and one on the floor by what it turns it in 1/60 s: its spin changes sign every frame, 7.6 rad/s apart at `Torque` 8 and 10.6 with steer (sets `be611-drag` and `be611-shake`).
  A car sliding on such wheels is slowed as on locked ones until its speed is near that shake, and glides on from there: at 9.9 and 11.3 studs a second for those two, where Rook glides at 4.4 and 8.3.
  Rook keeps a held wheel's torque turned one way for the whole frame while the wheel touches something, except when [turning in place](#turning-in-place), and holds it still in the air.
  When steering under power below `MaxSpeed`, the brake can reverse a rolling wheel before the next frame.
  Rook approximates that reversal with a reverse target of 4.5 rad/s and a holding torque of 100 percent up to `Torque` 1 and 95 percent from 1.5, in a straight line between them.
  At `Torque` 1 the steered car stays under 0.5 studs/s in Studio and in Rook (Studio 0.751, set `physics-player`), and the line between 1 and 1.5 was not measured.
  These are estimates from the motion in `be611-launch` and `vehicle-turn103`.
  The individual wheel speeds still vary more in Studio as the wheels hop and make contact again.
- A joint turns about the seat's right axis, and one across that axis, as a steering column is, is left alone.
- A wheel within 0.1 studs of the seat's middle follows the throttle alone (Approximation, unmeasured).
- With the drive released in the air a wheel loses 5 percent of its spin each second and slows further from [friction at the hinge](../physics/joints.md#friction-at-a-hinge).
  For a uniform wheel hung from its inside face this extra deceleration is 0.02 times gravity times the width divided by the radius squared, about 0.98 rad/s² at width 1 and radius 2 (`be611-bearing`).

With `MaxSpeed` 8 in `vehicle-turn103`, holding throttle and steer gave these averages over four cars after 4 seconds.
The two Studio sessions disagree most at the lowest and highest torque.
For example the other run at 1.5 reached 4.13 studs/s, and the one at 8 turned at -0.04 rad/s.

| Torque | Studio speed in studs/s | Rook speed | Studio yaw in rad/s | Rook yaw |
|---|---|---|---|---|
| 1.5 | 3.68 | 4.04 | 0.00 | 0.00 |
| 2 | 7.54 | 7.63 | 0.38 | 0.38 |
| 3 | 7.72 | 7.77 | 0.30 | 0.31 |
| 8 | 8.23 | 8.07 | 0.35 | 0.16 |

### How fast a steered car turns

Measured in Studio 0.751 on 2026-12-29 on cars held in the air at a set velocity and turned at a set rate (set `BE-611/seatturn`).
The rate is the world Y part of the seat's `AssemblyAngularVelocity`: a roll, a pitch or a turn about a tilted car's own up axis counts only by that part.

- With steer the torque is √|2 - rate / `TurnSpeed`| times 1000 × `Torque`: √2 on a car that does not turn, and 1 at `TurnSpeed`.
  A `TurnSpeed` of 0 gives 1.
- From `TurnSpeed` on, the wheels stop steering and follow the rows of the table for 0 or less, with that same torque.
  With no throttle they are held.
- Both directions of the turn count alike, also a turn against the steer.
- Without steer the side that adds to the turn gets more torque: 5 times the rate in rad/s, up to as much again, whatever `TurnSpeed` is.
  It gets the same extra torque while the wheels are held above `MaxSpeed`.
  So a car that drives straight veers by itself once a wheel slips.

On the floor, from 2 s on, a default `VehicleSeat` with throttle and steer goes 22 to 27 studs/s at 0.8 to 1.4 rad/s in Studio.
In the samples at 2, 3, 4 and 5 seconds Rook gives 23 to 26 studs/s at 0.93 to 1.28 rad/s.
See [sliding across the wheels](../physics/friction.md#a-car-sliding-across-its-wheels) for how a turn recovers after losing traction.
With steer alone it turns in place at 0.9 to 1.2 rad/s in both.
With throttle alone Studio's car veers at 0.4 to 1.1 rad/s and Rook's at 0.3 (Approximation).

### Turning in place

With steer alone and positive `TurnSpeed`, a car alternates between driving the wheels in opposite directions and braking them as the yaw crosses `TurnSpeed`.
Keeping the same drive for a full frame lets the wheels spin up past the crossing or reverse together under the brake.
Rook checks the yaw and wheel spin of a pivoting car at each 1/240 s step for wheels in contact (Approximation).
The throttle and steer inputs still come from the frame.

In `be611-pivot` the default car turns with `Torque` 10, `MaxSpeed` 25 and `TurnSpeed` 1.
Over frames 61 to 300, Studio 0.751 averaged 5.8 to 6.0 rad/s of absolute wheel spin and 1.07 to 1.10 rad/s of yaw.
Rook averages 11.0 rad/s of absolute wheel spin and 0.99 rad/s of yaw.
Updating the drive within the frame cuts the root mean square horizontal speed from 1.07 to 0.21 studs/s, below the 0.45 to 0.75 in Studio.
The seat barely hops in Rook, with a root mean square vertical speed of 0.01 studs/s against about 1.4 in Studio.

## Who simulates the car

A mechanism has one network owner: the parts of every assembly joined to the seat's by constraints follow the seat's owner ([ownership](../physics/ownership.md)).
The driver's client simulates the whole car while its character sits in the driver's seat.

## Rook today

- `SeatPart` clears at once when the weld goes (Approximation: Roblox clears it at the Humanoid's next step).
- Rook's cylinders creep about 1 stud/s² on a flat floor where nothing brakes them, so a driven car starts up to 2 studs/s ahead of Studio's and a standing one rolls slowly (Approximation).
- A driver's client does not set the controls back to 0 each frame as Roblox's control scripts do, so a script's throttle keeps driving a seated car.
- The key bindings that set `Throttle` and `Steer` are Roblox's own control scripts; Rook has no speed HUD (`HeadsUpDisplay`).
- A rider's client runs its seated Humanoid even when another player or the server simulates the car (`SetNetworkOwner(nil)`), so a jump leaves any seat.
- An assembly holding a `VehicleSeat` with a live `Humanoid` occupant stays awake (creator-docs rule, see [sleeping](../physics/sleeping.md#rook-today)); Studio hasn't measured this in Rook.
