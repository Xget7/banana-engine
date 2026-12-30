# Humanoid movement and states

Checked against Studio 0.745 on 2026-11-06, the legs and landing on
2026-11-12.

How a Humanoid stands, walks, jumps, climbs and swims, and its state
machine: `rook_physics::humanoid` (the controller) and `rook_lua_characters`'s
`characters::movement` (the Humanoid members, and what the controller's
reports change and fire).

Measured in a Baseplate playtest on the client, which simulates its
character ([ownership](../physics/ownership.md)), with the PlayerModule's controls
turned off and `Humanoid:Move` and `Jump` set from a render-step binding
after them (with the controls off, they still clear `MoveDirection` and
`Jump` every frame).
Positions and velocities were logged every
Heartbeat.
The playtest body (the signed-in user's avatar, not the
[default](rigs.md#r15)) has `HipHeight` 2.0075, `WalkSpeed` 16,
`JumpHeight` 7.2 with `UseJumpPower` off, `MaxSlopeAngle` 89, under
Workspace gravity 196.2.
R6 steps were measured on a body from
`Players:CreateHumanoidModelFromDescription`.

## Standing

- The root part floats: R15 stands with its center `HipHeight` plus half
  its height above the floor (3.0075), R6 with its legs' height, half its
  own and `HipHeight` (0): 3.
  Only the root, the torso parts and the head
  collide; legs and arms don't.
- Walking off a ledge, the floor held until the root part had left it.
- Steps up to the root part's bottom (2 studs, on R15 and R6 alike) are
  walked up while Running, rising over about 0.25 s as the root
  moves onto them; a 2.5-stud step stops the torso.
- Above standing height the legs don't hold the root up.
  Gravity takes
  it, and the legs pull it down at least as fast as 24 per second per
  stud above, up to 2.727 times standing height per second: with
  gravity off it comes down at a steady 8.20 for standing height 3.0075
  (HipHeight 2), 13.64 for 5 and 9.55 for 3.5 (a 3-stud root), and from
  0.4 above it reached only 7.8.
  With gravity, whichever is faster wins:
  off a step the first frame came down as fast at gravity 20 as at 100,
  and after that it gained gravity's pace, unbraked until it reached
  standing height.
- Landing dips the root about 0.0064 s times the landing speed below
  standing height (0.09 at 14 studs/s, 0.14 at 24, 0.38 at 53 from a
  jump, 0.69 at 108), and it comes back up without overshooting, what's
  left of the dip shrinking about 43% a frame.
- Freefall lands within 0.4 per stud of legs (HipHeight on R15), 0.13
  per stud of root height and 0.05 above standing height: 1.11 for the
  default R15 body (measured falling at 1 to 8 studs/s, HipHeight 0.5 to
  4, root heights 1.4 to 3).
  Faster falls landed a frame either side of
  that.
  Inference: R6's legs count as HipHeight (2 studs, so 1.11 too),
  and its root as the root.
- A root with no legs under it (HipHeight 0, no leg parts) has no spring
  or damping: it bounces off the floor by its elasticity, and counts as
  landed only on a frame's last step, so a fast impact can bounce without
  Landed (measured: falls of 4 and 15 studs landed twice; the 60-stud
  one still differs in Rook by one bounce).
- An R15 root with no legs that has once been beyond that reach is not
  supported again: dropped from 0.3 or 2 studs it has landed before the
  0.1 s runs out, and still goes to Freefall and stays there.
  In Freefall its FloorMaterial is Air.
  R6 lands as above.
- A floor that moves carries the character at once, whether it's a moving
  part or an anchored part with a velocity (a conveyor).

## Walking

- The velocity closes on `WalkSpeed` with 2% of the gap left after one
  60 Hz frame, starting and stopping alike, but changes by no more than 58.8
  studs per second squared for each unit of the assembly's mass (checked on
  Studio 0.751 on 2026-12-25: rigs of mass 2.8 to 25 on the server, with massless
  parts not counted, and a player character of mass 12).
- Up a 30° slope it walks at `WalkSpeed` along the surface: 13.9 across
  and 7.8 up, the root lagging about 0.3 below standing height.
- Past `MaxSlopeAngle` (40, against a 50° wedge) it can't climb: it
  slides back at g·sinθ·cosθ across the ground and tries again, still
  Running.
- `AutoRotate` turns the root toward the way it walks with an angular acceleration of `100 * (8 * angle - spin)`, where `angle` is what is left to turn in radians, so the angle left shrinks about 14% a frame, with no cap on the spin (measured, set `be623-slide`).
  It acts as a torque, so contacts and constraints work against it: a torque `τ` leaves a walking Humanoid `τ / 800I` off its heading for a yaw inertia `I`, and one that clips a wall's corner is turned flat to it and slides off (sets `be623-slide`, `be623-friction`).
  Walking into a wall 60° from head-on, with a combined friction of 1 or more, Studio's Humanoid lies flat and still slides along it at 5 to 8 studs a second, where Rook's stops short of flat and sticks (set `be623-slide`).
- A mover that can turn the root about the vertical wins over the Humanoid's turning, `AutoRotate` on or off (measured: `AlignOrientation` and `AngularVelocity` on a standing Humanoid's root at 1e4, 1e8 and infinite torque).
  `BodyAngularVelocity` wins standing and walking, `AlignOrientation` and `AngularVelocity` win while walking too, and `BodyGyro` turns a standing root to its target (measured).
  A walking Humanoid with a `BodyGyro` oscillates in Studio and differs between sessions, where Rook lets the `BodyGyro` win (Approximation).
- A standing Humanoid damps spin about the vertical at 100 a second, so a torque `τ` settles it at `τ / 100I` for a yaw inertia `I` (measured: `Torque` 25 to 2,000 and a root of density 0.7 and 5.6, `studio-queue-19/vehicles`).
- In the air the velocity turns toward the walk at a steady 143 studs/s²
  (2.38 a frame), not at the ground's rate.

## Jumping and falling

- A jump launches the root at √(2 · gravity · JumpHeight) (53.15), or at
  1.06 times `JumpPower` when `UseJumpPower` is on (peaks at 30, 50 and 80),
  and is ballistic after that; its
  first frame rose as if gravity were off for half of it on a client's own
  character: the apex was 7.52 above standing height.
  A Humanoid the server simulates is weightless for one 240 Hz step, not two:
  apex 7.307 at JumpHeight 7.2 (R15 at gravity 60 and JumpHeight 15 is 15.087).
  Studio sometimes rises one more 240 Hz step, the takeoff speed over 240
  studs, and Rook never does: at gravity 30 and `JumpPower` 40 to 59, R6 at
  43, 47 to 50, 52 and 59 and R15 at 43. It follows the launch speed, not the
  place, and no rule was found (measured 0.751.0.7511598, set
  `be029-jumpsweep`).
- `StateChanged`, `FreeFalling`, `Running` and `Jumping` reach server and
  client scripts after that frame's `Heartbeat` handlers, for a lifted
  root, a jump and a landing; `Touched` arrives before them, between
  `PreSimulation` and `PostSimulation`.
  Within a frame the order is `PreSimulation`, `task.wait`,
  `Heartbeat:Wait`, `Heartbeat` handlers, then these events, on server and
  client in both Studio sessions.
  A `Jump` or `ChangeState(Jumping)` made before the events enters Jumping
  in that same frame, after `Heartbeat`, with the root not yet moving.
  `GetState`, `FloorMaterial` and the `Jump` property read in a `Heartbeat`
  handler still give what they gave before the change.
  Every `ChangeState` and every `Jump`, `Sit`, `PlatformStand` or `Health = 0`
  write changes the state in that same frame.
  On a client the step runs after the render step, so a `Jump` written
  outside it is overwritten by the default controls' next render step and
  nothing happens; with the controls disabled or unbound it jumps.
  An anchored Humanoid's death is told before a `Heartbeat:Wait` of the next
  frame resumes.
  Leaving a seat by `Sit = false` empties it at once, so the Humanoid can
  sit again in the same moment.
  Events come as: `Running(0)` on leaving Running, the old state's
  `Jumping` or `FreeFalling` false, the new one's true, `Running` with its
  speed on entering it, then `StateChanged`.
- States: Running, then Jumping for one frame, Freefall, Landed for two
  frames when it's back within reach of the floor, then Running.
- Walking off a ledge it stays Running, with FloorMaterial Air, for 0.1 s,
  then goes to Freefall; the same 0.1 s at gravity 50, so it's time, not
  a fall distance. A `Jump` in that time still jumps, also after a script
  moved the root up (measured 2026-12-25, probe set `be036-grace`).
- A `Jump` written mid-air to a Humanoid the server simulates doesn't jump
  on landing (Studio 0.751.0.7511598, set `be026-water-transitions`, lane
  `dry air write`). Rook clears `Jump` as it lands; what Studio reads then,
  and a client's character, are unmeasured.
- Standing up from Seated, FloorMaterial is the floor's again by the time
  `StateChanged` tells of it (measured, set `fall/states`).
- FloorMaterial keeps the floor's material for the first frames of a jump, until the root is above standing height by 1.0 to 1.2 studs at HipHeight 1, 1.9 to 1.95 at 2 and 3.4 to 3.6 at 4 (Studio 0.751, two sessions of server rigs with no leg parts, 2026-12-27).
  It then reads Air until Landed, also coming down within that distance.
- A machine reads `FloorMaterial` of a character that another one simulates from the floor under its own copy, and fires its changed signal: the server of a player's character, a client of an NPC (measured, sets `floor102` and `npcfloor102`).
  It keeps the material while the character sits, and the server reads Air while it lies in FallingDown.
  The server reads the material for about 0.1 s more after a jump than Rook does.
- When a script takes the floor away after the step (unparents it, moves it, turns `CanCollide` off) or moves the root off it or onto another, FloorMaterial changes before the next `PreSimulation`, with the state still Running (measured, `be036-floor-phase-1226`, `be036-floor-controls-1226`, `be036-floor-signal-1226`).
  Writing the root's `CFrame` changes it inside the write, before the script's next line (measured, `be036-floor-signal-1226` and `fall/tie-probe`); the other edits change it later, and Rook does so at the end of the frame.
  One Heartbeat after a client character's `PivotTo`, Studio reads the new floor (set `be036-grace`, `grace_player`), and Rook reads it inside the call, as for the `CFrame` write; that Studio does so inside the call is Inference.
  Whether a `Position` write or a write to another part of the assembly does the same is unmeasured, and Rook waits for the end of the frame.
  A root in the air moved onto a floor, and a client's own character, are unmeasured.
- With Jumping disabled by `SetStateEnabled`, `Jump = true` does nothing to the player's own character and `Jump` goes back to false.
  What a server write does depends on who owns a standing Humanoid and what it is (measured 0.751.0.7511605, two sessions, probes `jump_owner` and `jump-reenable`, 2026-12-27):
  - An NPC rig the server owns by `SetNetworkOwner(nil)` stays Running and keeps `Jump` true, and jumps 1 Heartbeat after Jumping is enabled again.
  - A character the server owns by `SetNetworkOwner(nil)` stays Running, reads `Jump` false 30 Heartbeats later, and doesn't jump once Jumping is enabled again.
    Studio clears `Jump` at Heartbeat 2 or 3 and Rook on the next step.
  - An NPC rig a player owns, by `SetNetworkOwner` or automatically near that player: the server reads Freefall, with no Jumping state, and `Jump` false 3 to 4 Heartbeats after its write.
    Rook sends one with automatic ownership to Freefall at once.
- With Jumping enabled the server reads its own `Jump` write false after 1 Heartbeat on a rig it owns, and after 2 to 3 on a player's, set by `SetNetworkOwner` or automatically (probe `jump_owner`).
  Rook gives a rig standing by a player to that player ([ownership](../physics/ownership.md)).
  On a rig given to one by `SetNetworkOwner`, Rook's `Jump` stays true and no state changes.
- A rig with automatic ownership near a player, moved up 200 studs and written 5 Heartbeats later, reads Freefall and keeps `Jump` true, where one pinned to the server still reads Running and jumps (same probe).
  Rook jumps both.

## Climbing and swimming

- Rungs in front of a solid board climb as a ladder when their faces
  stand 0.30 studs or more in front of it, never at 0.28, and sometimes
  at 0.29 (2026-11-10; 0.3-stud rungs 1.44 apart, as in a large place's
  ladder).
  Climbing began 0.9 to 1.15 studs from the rungs with or
  without the board, so the board isn't simply out of reach.
  On the same
  ladder, rungs 0.2 studs tall always climbed; 0.1 and 0.05 caught for a
  moment and let go.
- Walking into a TrussPart climbs it: Climbing, at 0.7 × `WalkSpeed`
  (11.2), with the root's center held 1.5 studs from the face.
  With no
  input it holds still, still Climbing.
  A Humanoid that sets off within reach of a truss takes it 8 to 10 frames after `MoveTo` (measured, set `player-states` and a probe at walk speed 2).
  An idle Humanoid facing a truss takes it 2 to 3 frames after it is placed there, turned to it or given the truss (Studio 0.751, 2026-12-29, probes `npc118-b` and `npc118-e`, R15 NPCs and the player's character).
  It takes one up to 1.8 studs from its face, turned 30 degrees from it, but not at 2.2 studs, 60 degrees or facing away.
  At the top it goes to `Running` for a frame and then `Freefall` (measured, set `player-states`).
  Rook waits its usual 6 frames without a floor before that `Freefall`, so it stays `Running` when it lands sooner (Approximation).
- A 2-stud truss lying on the floor is climbed in hops (Observed
  2026-10-27): Climbing from 1.64 studs off its face until the root is
  4.7 up (0.15 s), Running forward at 16 while the legs pull it down, then
  Climbing again from 0.09 studs off the face, where it stays, and Running
  over the top.
  Climbing draws the root in to 1.5 studs but doesn't push
  it out.
- In terrain water it's Swimming: water and gravity move it up and down (see
  [swimming](#swimming)), a character floats with its root about half a stud
  under the surface, and it swims at about 11.8 (`WalkSpeed` 16).
  A jump at the
  surface goes Jumping, Freefall, and back to Swimming in the water.

## MoveTo and Move

- `MoveTo` walks to the point across the ground (its height doesn't
  matter), stops about 0.93 studs short and slides to 0.8, and fires
  `MoveToFinished(true)`.
  A `MoveTo` to a point under 1 stud away across the ground never sets off, whether made in `PreSimulation` or after `task.wait`: no `Running`, and `MoveToFinished(true)` (Studio 0.751, 2026-12-27, server rigs at 0.1, 0.4, 0.75 and 0.95 studs).
  Against a wall it fires `MoveToFinished(false)`
  8 s after the call. `WalkToPoint` keeps the point afterwards.
- A `Move` with a direction cancels a `MoveTo`. `MoveDirection` read 0
  throughout a `MoveTo` (with the PlayerModule's controls calling
  `Move(0)` every frame).

## State requests

- `ChangeState(Jumping)` jumps: Jumping, Freefall, Landed, Running.
- `PlatformStand` goes to PlatformStanding and back to Running; `Sit`
  goes to Seated, and a jump from it goes straight to Running with `Sit`
  false.
- Seated leaves the body to physics, with or without a seat, and senses
  nothing: `FloorMaterial` reads Air. `Sit = true` on the floor drops an
  R6 or R15 character from root height 3 to 1 in about 0.25 s, onto what
  collides (R6's Torso, R15's root); it doesn't walk to a `MoveTo` or turn
  to the camera.
  Left alone it stays up only because that box sits flat:
  leaned 20 degrees it rocks back, and from 40 to 100 degrees R6 ends on
  its side at 90, staying Seated.
  An R15 character that sits while it stands still stays level and stands up again, as its legs weigh where they rest and not where the animation holds them (measured, sets `sit102` and `sitcom102`).
  One that slides forward at 16 studs a second also stays level in Studio and tips over in Rook, whose solver turns the friction of the landing into spin (measured, set `sitwalk102`).
  Set 80 degrees in the air, R15 landed
  upside down and stayed there.
  Measured 2026-11-06.
- An unanchored 4 x 1 x 4 Seat tilted 20 degrees about X with an R6 or
  R15 sitter falls from y 12 at gravity, lands flat at y 0.5 within about
  0.8 s and stays Seated.
  About Z with R6 it tips over and rests on its
  edge at y 2.05, tilt 105.9; with R15 it lands flat.
  A default
  4 x 1.2 x 2 Seat tips over on landing, its sitter's weight off to one
  side.
  Jumping off one lying over goes to FallingDown
  (Seated, Running, FallingDown, as a body leaning past 45 degrees does);
  from the floor, the root rises to standing height in about 0.1 s.
- `ChangeState(FallingDown)` goes on to GettingUp after 3.0 s, and `Ragdoll` after one 60 Hz frame (set `fall/states`).
  An upright rig goes from GettingUp to Running after one frame (16 of 16 transitions).
  A fallen one takes 3 to 5 frames from lying on the back or side, 11 to 33 for R6 and R15 upside down, and longer for a rig with no legs.
  Gravity and contact with the ground move the body while it turns, and the legs lift it to standing height once it resumes Running (set `be624-right`).
  Rook resumes Running once a frame has passed and the body can stand without tipping back into FallingDown.
  `Physics` stays until another `ChangeState`.

## In Rook

- Each frame `rook_lua_characters` reads the properties of every Humanoid whose root
  this DataModel simulates (players' characters on their clients, the
  rest on the server; the root is `HumanoidRootPart`, or `Torso`) into a
  drive.
  Every 240 Hz step the controller sets the root body's velocity,
  then after the step feels the floor, a truss and water and moves
  through the states, so a walk takes the same path at any frame rate.
  Done once a frame instead, the steps of a slow frame steered by a floor
  up to a frame old: walking up 0.4-stud stairs, a 20 Hz client's path
  strayed up to 0.41 studs from a 60 Hz one's, so the legs bobbed more
  the slower the frames.
  Jump and Sit, read once a frame, are used up at
  the step that acts on them.
  Each driven Humanoid costs about a dozen
  ray casts a step while it walks, five while it stands.
- The floor is felt with rays down from the root part's bottom to the reach below standing height, and its height is the average of the hits.
  Three rays go down first, at the root's center and 0.4 of its depth behind and ahead of it.
  Only when all three miss, four more go down at 0.8 of the way to the root's corners.
  With any hit so far, two last rays at 0.8 of the depth behind and ahead join the average; alone they hold nothing.
  So a step beside the root lifts it only once it is under the center, and a step ahead lifts it in fifths.
  `FloorMaterial` is the first hit's, in the order center, behind, ahead, then the left corners and the right ones, front before back.
  Measured with Studio 0.751.0.7511605 on a client's R15 standing over edges, posts, gaps and ledges, also with the root 2 studs deep and 4 wide (sets `be402-stand`, `be402-rays-a` to `be402-rays-j` and `be402-step-edge`).
  Inference: the corners are left out when only the center misses, and a server's Humanoid and R6 feel the floor the same way.
- Below standing height the legs are an overdamped spring with no
  gravity (stiffness 2890, damping 119), fitted to the dips, the
  recovery and the 0.3 lag up a slope at once.
  Above it, each step the
  vertical speed over the floor takes whichever is faster of gravity's
  step and closing on the legs' pull at the ground's rate.
- Approximation: the floor is felt, and the legs act on it, up to a reach below standing height of 0.8 per stud of legs (standing height less half the root) plus 0.3.
  Two kinds of measurement stand behind that line: jumps, at HipHeight 1, 2 and 4 only (the FloorMaterial cutoffs above), and walking off drops, which also cover 1.5, 2.5 and 3 (sets `drop-boundary` and `drop-low`).
  Once a root has no floor within that reach, one counts again only within landing distance, as for Freefall below: until then it reads Air, the legs leave it to gravity, and it goes to Freefall after 0.1 s (Studio 0.751, two sessions, 2026-12-27: server rigs at HipHeight 1, 1.5, 2 and 4 walking off drops of 1 to 3 studs).
  The 0.1 s leaves out the step the floor is lost on, when the legs still carried the root, and Freefall lasts at least a frame before Landed.
  Walking off a drop 0.02 short of the line keeps the floor and one 0.02 past it reads Air (Studio 0.751, two sessions at Y 500 and two at Y 10, 2026-12-27: HipHeight 1, 1.5, 2, 2.5, 3 and 4).
  Unsettled: a drop of exactly that depth read Air at all six at Y 500, but at Y 10 HipHeight 1.5 and 2 kept the floor while the other four read Air.
  Two additional Studio sessions measured zero offset from nominal standing height before the edge at both elevations for HipHeight 1, 1.5, 2 and 4.
  Read at once after a `CFrame` write, the highest height that kept the floor and the lowest that read Air were both within 0.0002 studs of the reach at every one of Y 0, 10, 100, 500 and 1000 and the six HipHeights (set `fall/tie-probe`, two identical sessions).
  Rounding of the positions would explain which side each one falls on; that is an inference.
  Rook counts a floor at exactly the reach as in reach, so it keeps the floor in all of these.
  Jump reach is unmeasured at leg lengths other than 1, 2 and 4 studs, and walking drops at other than 1, 1.5, 2, 2.5, 3 and 4.
  A root with no legs keeps 2.5.
  With gravity off, Studio pulled down a root of the default body from 1.9 above standing height and not from 1.95 (HipHeight 1: 1.0 and not 1.2; HipHeight 4: 2.9 and not 3.8; a 3-stud root: 1.95 and not 2.05), and it went to Freefall after 0.1 s.
- While the controller holds a body upright it applies gravity itself and turns the body back toward upright with a torque of limited strength; FallingDown, Ragdoll, PlatformStanding, Seated, Physics and Dead leave the body to physics, so a vehicle pitches and falls with its driver.
  The angular acceleration it gives is 5540 times the sine of the lean, less 79 times the tilt rate, in radians and seconds (measured, set `be646-lean`: a root alone leans 13.415 degrees under a torque of 1500 about X and 8.338 about Z, and an R15 rig of 14.3 mass 0.719 about X).
  It scales with the body's moment of inertia about each axis, not with its mass alone.
  From a total mass of 32 the acceleration is 7000 times the sine of the lean (measured: root parts of four shapes keep 5540 up to 31.75 and take 7000 from 32, also with part of the mass in a welded block, and an R15 rig with a heavy root changes between 31.5 and 33.5).
  Rook takes 100 for the damping of these heavy bodies, in the same ratio, which is an inference.
  Difference: heavy limbs bring the change sooner in Studio, at a mass of 26.1 for an R15 rig of one density, and Rook keeps 32.
  A standing character therefore gives way to what pushes it: walking into a wall it leans back until its root part touches too (set `be646-head`).
  A landing on flat ground does not tip it (measured: up stays 1.00000).
  Rook meets the floor under a held character at one point, because solving the four corners of a flat root one after another turns it.
  A flat load also keeps one contact while neither body turns and the middle of the contact lies vertically in line with both centers of mass.
  A centered crate then stays level on a single root part and on an R15 rig, as it does in Studio (set `be646-crate`).
  A crate 0.3 studs off the middle of a single root keeps its separate contacts and leans about 4 degrees with the character.
  Difference: against a wall Studio's character rests 0.01 studs inside the face and leans 2.35 degrees, and Rook's rests on the face and leans 2.11.
  Difference: after a push is let go Rook swings back about one 60 Hz frame later than Studio (remaining lean .453, -.071, -.141 by frame against .248, -.058, -.042).
  In GettingUp the angular acceleration toward vertical is 2250 times the sine of the lean less 50 times the tilt rate.
  After four 240 Hz steps a body turning freely from its back still leans 71.9 degrees and turns at 27.1 radians a second (sets `be624-right` and `be624-air`).
  As it returns to Running the factors rise to 7000 and 100, slowing the swing back through vertical.
  Rook changes the angular velocity before solving contacts.
  It uses the stronger damping for the first 0.1 s of Running after GettingUp, an approximation.
  An inverted body over a floor gets the full turning acceleration in Rook, so it gets up sooner than one balanced on its head in Studio.
  Seated isn't stood
  up: it leans as its seat does (measured on 30 and 60 degrees).
- Approximation: the same Seat tilted about Z with R6 matches (y 2.06,
  tilt 105.9), but about X it tips over at y 2.03, tilt 113.2, where
  Studio lands flat.
  Mass and center of mass match Studio's; how much
  spin the edge's bounce gives differs.
- Lean past 45 degrees while Running falls down (measured: it rights itself
  from 45, falls from 46, about X or Z alike).
  In the air it rights itself
  from 60.
- Climbing draws the root in to 1.5 studs from the face and never
  pushes it out, so a low truss is climbed in hops as in Studio.
- Climbing: rays ahead at most 0.2 studs apart from the feet to above
  the root, 2 studs long, find a TrussPart, or a ladder (parts hit with a gap
  between them).
  A gap is a ray that hits nothing or hits 0.29 studs or
  more behind the nearest hit, so rungs on a board climb.
  They go along the walk, or the way the root faces when it isn't walking.
  Approximation:
  Roblox's sensor isn't documented.
  Unmeasured: an idle Humanoid at a ladder of rungs (Rook climbs it as a truss).
- Swimming starts when the root's center is in a voxel of water (or a
  solid voxel's water), and ends when the point 1.2 studs below it is out
  (see [swimming](#swimming)).
- Approximations: Flying holds height and steers as in the air;
  RunningNoPhysics and StrafingNoPhysics act as Running.
  `ChangeState` to either of the two asks for `Running`, so a standing
  Humanoid fires nothing (measured on a server, sets `fall/collide`).
- Events: `StateChanged(old, new)`; `Jumping`, `FreeFalling`, `FallingDown`, `GettingUp`, `Ragdoll`, `PlatformStanding` and `Seated` fire true on entering their state and false on leaving it; `FreeFalling` also covers Landed, and fires false and then true on going from Freefall to Landed.
  Physics fires `Ragdoll` as Ragdoll does (measured 2026-12-25, probe set `be402-small`).
  `ChangeState()` with no argument raises nothing (set `sweep-03`).
  All of them fire ahead of `StateChanged`, after the `Running(0)` of leaving `Running` (measured, sets `fall/states` and `fall/order`); `Running`, `Climbing` and `Swimming` fire their speed on entering.
  `Running` fires again when the speed is more than 5% away from the last one it gave: from 0.9802, 1.0294 fires, and from 3.9933, 4.192 does not (measured, sets `rest105` and `rest105b`).
  A speed under 0.5 counts as rest and fires 0 once: a walk at 0.48 fires nothing and one at 0.5 fires (measured, same sets).
  Rook uses both rules for `Climbing` and `Swimming` too (Inference).
  A script that writes `AssemblyLinearVelocity` in `Heartbeat` makes `Running` fire in that same frame in Studio and after the next step in Rook.
  `StateEnabledChanged` fires when `SetStateEnabled` changes something.
  `FloorMaterial` follows the floor, and reads Air in GettingUp, FallingDown, Ragdoll, Physics, PlatformStanding, Seated, Swimming and Dead (measured, `fall/states`).
- A standing root rests exactly at standing height, also where the spring's last step would round to nothing in f32 (measured, set `be625-rest`).
  A floor exactly at the floor reach is not felt, and a drop equal to that reach, `0.8 * HipHeight + 0.3`, is decided by f32 rounding, so Rook still differs from Studio in some of those ties (sets `fall/drop-low`, `fall/drop-boundary`, `fall/tie-probe`).
- A server-owned Humanoid reads `Jump` false from the physics step that takes the jump, and keeps it true through `Freefall` until it lands (measured, set `be634-jump`).
  An NPC near a player is owned by that player in Studio, so its server reads `Jump` true and no state change until the client's answer arrives, two frames later.
  Rook hands an NPC to a nearby player too, and two rows of `noop-consume` still differ.
- `MoveTo` to a point the root has already reached is finished when it is called, so a teleport in the same frame does not set off a walk back (sets `be402-step-same`, `be402-step-edge`).
- `ChangeState` takes effect at the next step, if the state is enabled.
  `GetState` on a Humanoid this DataModel neither simulates nor was told about reads Running,
  or Dead once it died. A client learns of a death from the server, not from
  `Health`: one born at zero health stays Running there, and a client that
  joins after a death still hears `Died` and `StateChanged(Dead)` (measured
  with a real late client, set `be029-late-client-41`).
  A dead NPC that leaves Workspace reads None, and when it comes back both
  server and client hear `Died` again, as does a client for one that died
  while away (measured moving NPCs to ServerStorage and back, and on the
  client also with real stream-out, set `avatars/stream-return`). Stream-out
  keeps the server's state, and Rook does not stream by distance.
  A client also fires `StateChanged(RunningNoPhysics, Running)` for each NPC
  that arrives with an unanchored root and no death, born at zero health or
  not, and again each time it comes back (measured, sets `arrival-state` and
  `avatars/stream-return`). A late client hears it before its first
  `Heartbeat`. `GetState` reads Running before the event with
  `StreamingEnabled` off (set `arrival-state`); with it on it read None
  (set `avatars/stream-return`), which Rook, having no streaming, does not
  do.
  A client reads the state of a Humanoid the server simulates, and hears its `StateChanged` and state events (measured, sets `npcfloor102` and `npcstate103`).
  Rook sends the state the server's controller shows after each step, and does not send another player's states.
  It sends none for a Humanoid at zero health, so a client reads Running for an NPC born dead (measured, the arrival-state probe).
  A state the client that simulates a character reports is applied after the server's next step (measured, set `player-states`).
  The same holds for an NPC whose network owner is a player, and the step that ends its `Jump` on the client also sets it to false on the server, before the state events (measured, set `be642-owned`).
  A player's own character reads `Jump` false on the server just before its state changes (same set).
  `SetStateEnabled` stays on the side that called it: with a state disabled only on the server, the client that simulates the Humanoid still takes it (measured, set `be645-enabled`).
  The server drops each reported state it has disabled, so its events go from the last state it took to the next one, and the `Jump` of an NPC turns false with that next one (measured, sets `be642-owned` and `be645-refused`).
- Setting `WalkToPoint` or `WalkToPart` starts a walk as `MoveTo` does.
- Each side ends a walk on its own, from the position it sees, whoever simulates the Humanoid.
  So `MoveToFinished` fires on the server and on every client, for a server's NPC, a player's NPC and the player's character (measured, set `be633-walkdone`).
  Every server `MoveTo`, also one to the same point, starts the walk and its 8 s again on both (measured, set `be633-walkagain`).
  A script on the server that writes the root's CFrame, directly or with `PivotTo`, ends the walk with `MoveToFinished(false)` on both.
  Writing a limb's CFrame, the velocity or the network owner leaves it going (measured, sets `be633-walkcut` and `be633-walkagain`).
  `MoveToFinished(false)` fires inside the writing call (Studio 0.751, 2026-12-29, probe `npc118-a`, `PivotTo`, `CFrame` and `Model:MoveTo`, server and player owners).
  What ends the walk is a change of the root's `CFrame`, however small (probe `npc118-d`, R15 NPCs the server owns).
  A write that leaves it the same to the last bit fires no changed signal and leaves the walk going.
  `PivotTo(GetPivot())`, `Orientation = Orientation` and a limb's `CFrame` written back end it in the runs where rounding changed the `CFrame`, and not in the others.
  Approximation: Rook rounds differently, so those writes usually leave its walk going.
  A server's `Move` with a direction on a player's NPC ends its walk on both sides without an event, and the player's client walks it that way.
  A client's own `MoveTo` stays on that client.
- `Running`, `Climbing` and `Swimming` fire with their speeds on both sides too, from the velocity each one sees (measured, set `be633-speed`).
- Spawned characters take StarterPlayer's `CharacterWalkSpeed`,
  `CharacterJumpPower`, `CharacterJumpHeight`, `CharacterUseJumpPower`,
  `CharacterMaxSlopeAngle` and `AutoJumpEnabled` (creator-docs
  StarterPlayer).
- An anchored part's velocity replicates, so a client simulating its
  character rides a conveyor (see [replication](../replication.md)).

## Humanoid script property bounds

Measured in Studio 0.751.0.7511598 Edit on 2026-12-20 with detached Humanoids (harness `out/relay-coverage/cycle17/validation` bounds probe and `cycle18` health and limits probes); these are script writes, not loaded place values.

- `WalkSpeed` and `JumpHeight` accept any value at or above 0, including 1,000,000, and clamp negative writes to 0.
- `JumpPower` clamps to 0 through 1000.
- `MaxSlopeAngle` clamps to 0 through 89.9; the Creator Hub prose says 89, but Studio 0.751 accepted and returned 89.9.
- `MaxHealth` clamps only negative writes to 0; values above 100 such as 1,000 and 1,000,000 are stored unchanged.
- `Health` clamps to 0 through the current `MaxHealth` on each write: a fresh Humanoid given 125 reads 100, a Humanoid given 120 with `MaxHealth` 25 reads 25, `Health` 12.5 is stored unchanged, and `Health` -10 with `MaxHealth` 100 reads 0.
- Reducing `MaxHealth` does not change the existing `Health`: setting `Health` to 125 then `MaxHealth` to 60 reads 100/60, then with `Health` 50 setting `MaxHealth` to 25 reads 50/25, and setting `MaxHealth` to -5 clamps it to 0 while leaving `Health` at its previous value.
- `HipHeight` is not clamped: -5 reads back -5.
- Non-number writes coerce before clamping (unparsable strings become 0).
- The checked-in regression also checks that `GetPropertyChangedSignal("Health")` fires only when the clamped stored value changes (Inference; not measured in Studio).

Rook applies these bounds in the shared property setter for Humanoid script writes on server and client runtimes.
The guide records detached Edit observations only; live Play, replication, loaded-file values and Studio server versus client differences remain unmeasured.

The server sees a player's character that replaces another go from `Running` to `FallingDown` at its first step and back 3 to 6 frames later, after a death, `BreakJoints` or `LoadCharacter` (measured, sets `limb-frames` and `limb-respawn`).
The client that owns a character that respawned after a death does not see it (measured, set `limb-respawn`).
A new NPC, a reparent, a `PivotTo` and unanchoring do not fall (measured, set `limb-npc`); a player's first character is unmeasured.
Rook's server does not simulate a client's character, and its client does not fall on arrival, so it has no such frames.
`HealthChanged` also fires, with the current `Health`, when `MaxHealth` changes, up or down, on a live or a dead Humanoid, and not on a write of the same value (measured 0.751.0.7511598, set `be029-health`).
On the server, a dead Humanoid takes a write of `Health` until the end of the frame, then reads 0 again, `HealthChanged` firing for both (measured, set `fall/dead-health`).
A write made before the frame's physics step reads 0 again after it, so a `Heartbeat` handler reads 0 (measured, set `be029-earlydeath`, where the writer is the regeneration script).
On a client the written value stays (measured, set `avatars`).

A Humanoid whose root part is anchored from the start goes from `Running` to `FallingDown` at its first step and stays there, ignoring `ChangeState` (Observed: Studio play sessions, `studio-queue-5/avatar` `limb_collision_states` and `studio-queue/avatar-audio` `avatar_reset_flags`; anchoring a Humanoid that is already moving is not measured).

A new Humanoid fires `StateChanged(RunningNoPhysics, Running)` on its first frame, with `GetState` reading `Running` before it.
One that goes to another state on that frame, as in water, fires only `StateChanged(Running, Swimming)` (measured, set `platform-water-spawn`, loose server rigs).
`ChangeState(Jumping)` on a sitting Humanoid, on a seat or from `Sit`, goes to `Jumping` and clears `Sit` (measured, set `player-states`).
An R15 NPC set to `Parent = nil` and back to Workspace in the same frame fires `StateChanged(RunningNoPhysics, Running)` again (measured, set `limb-npc`; R6 and other states are unmeasured).

## Swimming

Measured in Studio 0.751.0.7511598, two sessions, on loose rigs in terrain water with parts of density 0.7 (sets `platform-water-rise`, `-rise2`, `-rig`, `-exit`):

- A swimming rig rises at a constant speed by the buoyancy and drag of its parts, those that don't collide included: a lone 2x2x1 root at 10.33 studs/s, a 4x2x1 root the same, a 2x4x1 root at 20.62, root, torso and head at 8.61, and with four limbs at 9.29.
  Where a limb is welded or jointed to the root doesn't change the speed.
- Those fit 31/6 times the sum of the parts' volumes over the sum of their X by Z footprints.
- A rig with root, torso and head floats with its root 0.75 under the surface and a lone root 0.4 under, their Archimedes depths.
- A rig with a torso stays Swimming until its root's center is between 1.1 and 1.27 studs above the surface, then goes GettingUp, Running and Freefall, a frame each, and swims again once the center is under 0.55 to 0.9 above it.
  Rook leaves at 1.2 and enters again when the center is under the surface (Approximation).
- A rig with a torso that leaves the water goes to `GettingUp` first, whether it rose out or was moved out (measured, sets `platform-water-exit` and `player-states`).
- A rig with no `Torso` or `UpperTorso` swims only while the voxel above its root's is water too: rising, it leaves Swimming where its root enters the top voxel, about 4 studs under the surface, and floating 0.4 under it stays in Freefall, still lifted by the water.
- A `Jump` first written from `Stepped`, `PreSimulation` or a `BindToSimulation` function to a swimming Humanoid the server simulates doesn't jump and reads `false` after the step, while one written from `PostSimulation`, `Heartbeat`, `PreAnimation` or a resumed `task.wait` does, and on dry ground all jump (Studio 0.751.0.7511598, two sessions each, sets `be026-phase`, `be026-water-posture` and `be026-swim-pose`). A client's character is unmeasured and still jumps.
- While an R6 rig swims or floats, Rook's water takes every part of it, those that don't collide and accessories too (Approximation).

## A forced state in the air

Measured in Studio (`studio-queue-5/avatar`, `limb_collision_states`), on a Humanoid with no floor under it:

- A state asked for with `ChangeState` is read a frame later, and holds that frame.
- A forced `Running` then goes to `Freefall`, and `PlatformStanding`, `Seated` and `GettingUp` go to `Running` for a frame and then `Freefall`.
- `Swimming` with no water goes to `GettingUp`, `Running` and `Freefall`, a frame each.
- A forced `Ragdoll` stays.

A new Humanoid with no floor under it turns from `Running` to `Freefall` on the 8th frame after entering Workspace, two later than walking off a ledge (measured, both Studio sessions of the same probe).
Rook does this with 0.03 s of extra grace for a new Humanoid (Approximation: only measured at 60 Hz).
Until it has first stood, a new Humanoid counts as supported only by a floor within landing distance, so one falling toward a floor still turns to `Freefall` then (Approximation).

Not matched: in Studio that Humanoid, at `HipHeight` 0 with a floor 4 studs below, stayed in `Freefall` for the 30 frames watched, while Rook lands it.

Inferred: the 0.1 s a floor may be missing counts on through every state, and an asked state holds its frame on the ground too.
