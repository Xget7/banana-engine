# Sleeping and resting contact

Checked against Studio 0.745 on 2026-11-05.

When Roblox stops simulating an assembly that holds still, and how deep a
resting part sits in what holds it up. Rook sleeps assemblies as Roblox
does; rest depth doesn't match yet (see *Rook today* below).

Observed in Studio (server, network owner nil, frictionless 2-stud blocks
on an anchored floor) unless marked otherwise:

- **Linear**: a block sliding at 0.32 studs/s or less stops dead about
  0.51 s after it was set moving: it moved 0.513 × its speed and then read
  zero `AssemblyLinearVelocity`. At 0.34 studs/s or more it slid on at
  full speed for 8 s. So an assembly sleeps once it has stayed under
  about 0.33 studs/s for half a second, and sleeping zeroes its velocity.
- **Acceleration**: with gravity off, a block drifting slowly and pushed
  by a VectorForce slept at 0.24 studs/s² or less and never at 0.25 or
  more (0.25 to 2.0 tried, for up to 6 s, though its speed stayed under
  0.33 for seconds as it slowed, stopped and came back). Free-floating
  blocks with no force slept at 0.20, 0.30 and 0.32 studs/s like sliding
  ones. A BodyPosition (P 10,000, D 1,250) pulling a 5.6-mass block up to
  its goal slept 2.6 s in, about a second after its speed fell under
  0.33, 0.0099 studs short of the goal.
- **When the half-second starts**: blocks set moving at 0.4 studs/s and
  slowed at 0.18 to 0.24 studs/s² all slept 0.53 s after they were set
  moving, already moving under 0.31 then, though they were still over
  0.33 for the first 0.1 to 0.4 s. Slowed at 0.05, 0.1 and 0.15 from 0.5,
  0.6 and 0.4 they slept 0.27, 0.16 and 0.13 s after falling under 0.33,
  at 0.31 to 0.32. So the speed the half-second is timed against isn't
  simply the current one; what Roblox times it against isn't pinned down.
- **Angular**: a block spinning about Y on the same floor slept at 0.2
  rad/s and not at 0.3 for a 2 × 2 × 2 block; at 0.08 and not 0.1 for an
  8 × 2 × 8 one. The bound shrinks as the block grows, so Roblox judges
  rotation by how fast the block's points move, not by the angular speed
  alone. The radius it uses isn't pinned down: half the widest side gives
  0.2 to 0.3 studs/s and 0.32 to 0.4, the half-diagonal 0.28 to 0.42 and
  0.45 to 0.57. Spinning blocks also slowed down on a frictionless floor
  (0.3 rad/s fell to 0.26 in 3 s).
- **Rest depth**: a block resting on the floor sits 0.0176 studs into it
  (2-stud cube) or 0.0189 (8 × 2 × 8), whatever its density (0.01 to 100).
  In a stack of five 2-stud cubes each block sat about 0.05 studs lower
  than the one below it would hold it ideally (the top contact 0.02).
  Measured again 2026-12-25 (`physics-settled`, probes `rest_height` and `rest_floor`), the depth isn't one number: it depends on how the part landed, and stays once it sleeps.
  Twelve boxes of 1, 2, 4 and 8 studs at densities 0.3, 0.7 and 5 all sat 0.018 deep; a 2-stud cube alone on a floor sat 0.005 (set on it), 0.004 (from 0.001), 0.008 (from 0.1, on floors 8 to 400 wide and 1 to 8 thick), 0.012 (from 0.5), 0.008 (from 2) and 0.004 (from 10).
  Cylinders lying on their sides sat 0.008, 0.003, 0.003 and 0.014 deep for diameters 1, 2, 4 and 8.

Documented by Roblox (creator-docs, `physics/sleep-system.md`, read 2026-12-13), not measured here:

- Sleep is per assembly.
  The thresholds are 0.33 studs/s linear and 0.42 studs/s rotational (at the bounding sphere), and 0.24 studs/s² of linear or rotational acceleration.
- An assembly that shares a constraint with an awake neighbor stays awake only while that neighbor moves faster than 0.48 studs/s, or turns faster than 0.59 studs/s at its bounding sphere.
  Below that it is checked for sleep on its own, so a mechanism at rest sleeps part by part.
- An assembly holding a `VehicleSeat` with a seated character stays awake.

## A new contact on a sleeping assembly

Measured in two server sessions of Studio 0.751 on 2026-12-29 (`be607-wake103` and `be607-long`).
The probes infer sleep from an unchanged pose and zero linear and angular velocity.

- A frictionless block pushed from the side stayed still through 1 stud/s and moved at 1.01 studs/s and above.
  Starting the pusher 0.08 studs away gave the same boundary.
- A block dropped from 0.003 studs left its support still, while one dropped from 0.005 woke it.
  A block set directly on top with a downward speed of 0.3 studs/s woke it too.
- A plank on two supports and a block overhanging a ledge stayed still under off-center loads of 1 and 10 times their mass.
  Both tipped under 100 times their mass, starting at frame 6 on the plank and frame 28 or 29 at the ledge.
- Removing, moving or unanchoring the floor woke the resting block in the first frame.
  Both blocks of a stack fell when its floor was removed or unanchored.
- In the long run a centered load of 100 times the lower block's mass left that block in place through frame 1200.
  In the frictionless test the same ratio woke the lower block in one of two runs.

Rook keeps the sleeper fixed for a slow contact and lets the moving body sleep independently.
For a landing it includes one 240 Hz step of gravity in the approach speed until the contact carries an impulse.
After a fall it starts a fresh velocity average on landing so the fall does not keep restarting the sleep timer.
To approximate tipping, Rook estimates how far the contact would turn into the support in one step under the load's weight.
It wakes the support if that displacement exceeds the 0.05 stud contact allowance.
This predicts which loads tip the supports but wakes them earlier than Studio.
On `physics-split2`, a new overlapping block moves out of a sleeping one without shifting the sleeper, including at mass ratios of 1 to 10 and 10 to 1.
On `be607-long`, the lower block holds its depth through frame 1200, but the upper block rests about 0.001 studs into it at both 10 and 100 times its mass.
Studio measured 0.024 to 0.032 at 10 times and 0.056 at 100 times.

## Rook today

Rapier puts a body to sleep when its farthest point moved less than twice
`normalized_linear_threshold × length_unit` per second for
`time_until_sleep` (Rapier 0.36's pose-drift rule, solver position
corrections included). Rook sets the threshold to half of 0.33 studs/s and
the time to 0.5 s on every body, so a block sleeps under the speed
Roblox's does, and judges spin by the body's bounding sphere, a little
more strictly than Studio. Rapier has no acceleration rule, so each step
Rook restarts the sleep timer of a body whose farthest point speeds up or
slows down by 0.25 studs/s² or more. Rook starts the half-second
once the body is under 0.33 studs/s, so a body slowing through that speed
can sleep up to about 0.3 s later than in Studio (see *When the
half-second starts*). The BodyPosition block above comes to rest at
1004.969 in Rook against Studio's 1004.990; whether sleep or the
BodyPosition's own pull makes the 0.02 isn't pinned down.

The acceleration is told over a tenth of a second, not over one step: each awake body keeps a running mean of its velocity, and its acceleration is how far its velocity has got from that mean (Approximation: what Roblox judges it over isn't pinned down).
A steady 0.25 studs/s² reads the same either way, so the Studio blocks above behave as before.
Over a single 240 Hz step, the little a solver leaves moving in a mechanism at rest reads as acceleration: the parts of a parked sprung, hinged car (255 parts in 9 assemblies) moved at about 0.003 studs/s and changed by up to 0.017 from one step to the next, up to 16 times the bound, and none of them ever slept.
A script that sets a body's velocity restarts its mean, so a block set sliding still stops 0.51 s later.

A spring wakes the body at its other end only when the body at this end moves faster than Roblox's neighbor thresholds (0.48 and 0.59 studs/s).
Before, any awake body on a spring kept the other awake, and the two never slept.

Rook keeps an assembly awake while it holds a `VehicleSeat` whose `Occupant`
is a live `Humanoid` (creator-docs rule above, not measured here): each sync
re-reads occupied `VehicleSeat`s and each 240 Hz step resets their body's
sleep timer.
An empty `VehicleSeat` and an occupied plain `Seat` sleep like
any resting assembly.
The physics test
`sleeping::a_seated_vehicle_seat_keeps_its_assembly_awake` covers the seated,
empty, plain-`Seat` and occupant-removed cases; script-level `Seat:Sit` and
occupant changes reach it through the DOM's `Occupant` property.

Rapier pushes resting contacts apart once they're deeper than
`normalized_allowed_linear_error × length_unit`. Rook leaves
`length_unit` at 1 (one stud read as one meter), so resting contacts are
pushed out past 0.005 studs, where Roblox's rest 0.0176 deep.

Rapier's own guidance is to set `length_unit` to the world's units per
meter. Roblox documents a stud as 0.28 m, and 1 / 0.28 = 3.57 gives
0.0179 studs of allowed depth (Roblox rests at 0.0176) and a sleep speed
of 0.36 studs/s (Roblox's is about 0.33, which Rook sets directly): the
scale Roblox's numbers point at. `length_unit` also scales Rapier's contact
recycling distance, and at 3.57 a resting train with free-turning wheels
slid off its rails on reused contacts; keeping that distance at today's
0.05 studs kept it on (Inference, from one place's train).
