# Seats

Not yet checked against Studio: measured on Roblox's servers on 2026-12-13, through Open Cloud Luau execution in a place with R6 and R15 characters made by `Players:CreateHumanoidModelFromDescription`.
That session steps no physics and has no players, so what needs either (the touch that seats, the jump that leaves, who simulates the car) follows Roblox's documentation and is marked so.

How a `Seat` or a `VehicleSeat` holds a character: `rook_lua`'s `methods::characters::seats`, the Seated state in `rook_physics` and the session host.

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
  A disabled seat does nothing, an occupied one warns, and a Humanoid sitting elsewhere leaves that seat without being taken by this one.
- A client's `Sit` on a seat that client made does nothing, whether the seat is anchored, loose or inside the character (measured, `studio-queue-18/vehicles`).
- A client's `Sit` for its own character on a seat that came from the server changes nothing at once: the server makes the weld, and `Sit`, `Occupant`, `SeatPart` and `SeatWeld` follow when it replicates (measured, `studio-queue-19/player`).
- The character goes to the seat, and the joined assembly keeps the seat's place and motion, not the character's (measured in Studio with `Seat:Sit` on a loose seat).
- A character that touches an enabled, free seat is seated (creator-docs, Seat).
  The server makes the weld.
- `Humanoid.Seated` fires with `true` and the seat, which the control scripts that drive a `VehicleSeat` count on.

## Getting up

- The Humanoid leaves the seat when it leaves the Seated state: a jump, `Sit` turned off, or death.
  Whoever simulates the Humanoid ends the sitting: a client destroys its copy of the weld and tells the server, as Roblox's client does.
- `Occupant` and `Sit` clear at once.
- A seat refuses the Humanoid that left it for 3 seconds, per character and per seat (creator-docs, Seat).
  Another seat takes it at once, so a jump out of a car can land a character on the car's next seat.

## VehicleSeat controls

- The whole and the fractional controls follow each other: `Throttle = 1` reads `ThrottleFloat` 1, and `SteerFloat = 0.6` reads `Steer` 1, the nearest whole number.
- The driver's client sets `Throttle` and `Steer`, and Roblox replicates them to the server (creator-docs, VehicleSeat).
- They go back to 0 when the driver leaves (creator-docs, VehicleSeat).

## Who simulates the car

A mechanism has one network owner: the parts of every assembly joined to the seat's by constraints follow the seat's owner ([ownership](../physics/ownership.md)).
The driver's client simulates the whole car while its character sits in the driver's seat.

## Rook today

- `SeatPart` clears at once when the weld goes (Approximation: Roblox clears it at the Humanoid's next step).
- A `VehicleSeat` doesn't drive the hinges joined to it by itself (`MaxSpeed`, `Torque`, `TurnSpeed`): a car moves by its own scripts, as A-Chassis cars do.
- The key bindings that set `Throttle` and `Steer` are Roblox's own control scripts; Rook has no speed HUD (`HeadsUpDisplay`).
- A rider's client runs its seated Humanoid even when another player or the server simulates the car (`SetNetworkOwner(nil)`), so a jump leaves any seat.
- An assembly holding a `VehicleSeat` with a live `Humanoid` occupant stays awake (creator-docs rule, see [sleeping](../physics/sleeping.md#rook-today)); Studio hasn't measured this in Rook.
