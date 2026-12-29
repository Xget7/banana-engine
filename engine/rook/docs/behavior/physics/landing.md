# Landing

Checked against Studio 0.745 on 2026-11-06.

- A part dropped flat stays flat. Over 0.5, 2, 5, 12 and 30 studs, 2 x 2 x 1
  boxes leaned at most 1.62 degrees and 4 x 1 x 4 boxes at most 0.26, and
  rose as elasticity says (Plastic on Concrete, about 0.3).

## Grazing an edge

Measured in Studio 0.747 on 2026-11-12: a 2-stud Plastic ball dropped
past an anchored 2 × 1.2 × 4 brick, overlapping the brick's side by a set
amount, server-owned.

- Clear of the brick (0.01) or overlapping by 0.0036, it drops straight
  past and stays where it lands, whether the brick is up in the air or
  standing on the floor beside where the ball lands.
- Overlapping by 0.06 to 0.2 it catches the brick's top edge, picks up
  10 to 15 rad/s of spin and rolls 15 to 25 studs away.
- In between it depends on where the 240 Hz steps fall: at 0.03 it caught
  from drops of 0.05, 1 and 4 studs and missed from 0.3 and 16; at 0.05 it
  missed from 5.
- A ball rolling slowly off a ledge curls over the edge at once (its
  center drops as the sphere's would pivoting on the edge), so edges
  aren't ignored, only shallow brushes in passing.

## Parts that overlap

Measured in Studio 0.751 on 2026-12-24: pairs of server-owned parts unanchored while overlapping, one of them anchored or both free.

- Anything deeper than 0.05 studs is gone after the first frame, leaving 0.05 and no velocity.
  This held for depths of 0.06 to 16 studs, parts of 0.2 to 32 studs, densities of 0.01 to 100, balls, a part resting on top under gravity, and two free parts.
  Under gravity a part made or moved 0.05 or more into a floor still reads 0.050 deep after 300 frames, and one 0.001 to 0.04 deep stays where it was put, 0.002 lower.
- Depths of 0.02 and 0.04 stay as they are.
- A part whose `CFrame` a script sets into another, once or every frame, or a welded model `PivotTo` puts there, is separated the same way, and its velocity stays zero (server-owned 2-stud cubes and two-cube models, 0.2 to 1 stud deep).
- Two free parts split the move by their masses to the power -0.3: unanchored, the lighter takes 50% against an equal one, 55.2% against one twice as heavy, 66.6% against 10 times and 79.9% against 100 times.
  Density ratios 2 to 100, size ratios up to 125, equal masses of different sizes, the X, Y and Z axes and off-center contacts all fit to 0.0002, so shape, size and inertia don't enter.
  A welded pair counts with the mass of both parts.
- A free part that has been asleep (60 and 180 frames at rest) stays where it is, and the other takes the whole move, whether its `CFrame` is set into it, it is created into it or it is unanchored into it.
- A `CFrame` move into a part that rested only 2 to 30 frames has no single answer: in some sessions it splits like unanchoring, in others the resting part also falls by one step's gravity, as a part waking does, and takes less (37% against an equal one).
- Every contact of a part is resolved together, not added up: a block sunk into four floor tiles and a welded row sunk into one floor rise by the depth less 0.05, a stack of two sunk parts ends with both contacts 0.05 deep, and a part sunk 0.5 and 0.2 into two facing walls ends equally deep in both.
- A character's root and head, welded with a Humanoid, separate like parts, from a wall or a floor, and take 72% of the move against a free part of 25 times their mass, as the masses give.
- A union that is one convex piece (two cubes in a row, or `CollisionFidelity` Box or Hull) separates like a part, along the shortest way out of that piece.
- A union of several pieces (an L with `CollisionFidelity` Default or PreciseConvexDecomposition) has no single depth left: a cube in its end face stops 0.05 deep, while one on its arm, touching the upright, comes all the way out, even from 0.02.
  The two sides still split the move by their masses.
- A cube on a slack rope, or on a prismatic constraint along the overlap, separates like a free one, and one on a prismatic constraint across it stays.
  One held by a ball socket swings out instead, 0.199 studs from 0.2 deep and 1.205 from 1 deep.
- A cube sunk into the top of filled terrain stays where it is.
  Sunk into its side, it was thrown 2 studs from 0.2 deep and stayed from 1 deep.
- In Rook a union of several pieces keeps 0.05 deep on every face, a ball socket is left to the solver, and so is terrain (Approximation).
- MeshParts were not measured.
- Under a later load (2-stud cubes, a floor, a part 1, 10 or 100 times as heavy set on top without speed), a cube made 0.04 or 0.2 into the floor stays 0.042 or 0.050 deep for 300 frames.
  A cube that fell 2 studs rests 0.050 deep too, and one made exactly on the floor 0.005.
- Sliding without friction, a cube left deep doesn't keep that depth: it reads 0.03 at 10 studs/s, and 0.00 to 0.05 at 40, which differs between sessions.
  At 10 studs/s it crosses onto a second floor flush with the first without tilting, and tips 2 to 3 degrees onto one 0.03 higher.
  At 40 studs/s the sessions disagree: a cube passes flat in one and tumbles in another.
  Onto a higher second floor at 10 studs/s it passes 0.03, passes 0.05 and 0.1 in some sessions only, and is stopped by 0.2 and 0.5.
- Tipped onto another face by a force, cubes made 0, 0.04 and 0.2 into the floor all come to rest 0.02 to 0.044 deep.

## In Rook

- On the first step after a body is made or moved by a script, its contacts are solved together until none is more than 0.05 studs deep, shared by mass to the power -0.3, and the speed that step added along them is taken away.
  Each round a body takes one move that satisfies all its contacts, halfway where two opposite ones can't both be, so the order of the contacts doesn't change the result.
  Approximation: it stops after 512 rounds, so a stack of 20 or more parts made inside one another keeps some overlap.
  A part asleep before the step stays where it is if the other one can move.
  Approximation: Rapier's push within that step still moves it up to 0.02 studs first.
  Each pair it leaves more than 0.01 studs deep keeps that depth until it comes apart: the contact hook tells Rapier the two faces meet there, so Rapier's push doesn't take them further out.
  The speed and spin the first two steps added are taken back, the second for the impulse Rapier carries over.
  Approximation: a pair left that way stays that deep while it slides or tips, where Studio lets it rise part of the way, by no single rule.
  Under a load of 1, 10 or 100 times its mass it is within 0.011 of Studio's depth.
  Contacts between moving parts are as stiff as those against anchored ones (60 Hz, set `physics-overlap-load`).
  A stack that sags under its load is not pushed apart.
- A part freed inside an anchored one while a ball socket hangs it from an anchored part swings about the socket until its deepest corner is 0.05 deep, and stays there at rest.
  In Studio one 0.2 deep with the socket 4 studs above moves (0.199, 0.005) and one 1 deep (1.205, 0.186), which is that turn (set `physics-overlap-kinds`).
  Rapier's push left it swinging at 1.9 to 2.9 studs a second.
  Approximation: only with one joint, no limits and the two attachments together, so a part moved away from its socket is still pulled back too fast.
- Approximation: assemblies held by any other joint or constraint, terrain and shapes made of several pieces (meshes, unions) keep Rapier's slow push.
  Characters are parted like parts, as is a union or mesh whose saved collision is one hull.
  Approximation: the two-cube bar `UnionAsync` makes offline is not one, so it keeps Rapier's push where Studio parts it like a part.
  A ball whose center sits exactly on a face is left where it is, where Studio pushes it out.
- A part that lands and bounces slows along the ground by its friction times the whole normal impulse, `(1 + elasticity)` times the speed it arrived at, and stays level while the line of that impulse stays inside what it touches with (Studio 0.751, set `landslide103`: 30 studs/s on friction 0.3 leaves 8.2 at elasticity 0.5 and 1.1 at 1; a 2 by 6 by 1 part at 20 tips at 1.8 rad/s).
  Rapier's bounce pass has no friction, which spun the same parts at up to 11 rad/s, so for a body bouncing alone off one anchored surface Rook solves all corners, bounce and friction together.
  A part of elasticity 0 is struck the same way with nothing coming back, so it lands flat without turning (Studio, set `landslide103`: a 4 by 1 by 4 part at 30 studs/s keeps 14.8, and one at 8 stops).
  Approximation: a body with joints, on two surfaces at once or on a conveyor keeps Rapier's solve.
- A body resting on one floor sits a little below its top (0.0014 studs), and Rapier, solving the next floor alone, met its side face there and stopped the body dead.
  So a contact of a body moving across the ground faster than 0.2 studs/s is dropped where it points sideways and the two overlap in height by 0.05 or less (and by less than half of the thinner one), plus the depth a sunk body is kept at, so one kept 0.05 deep passes on too (Studio, the load probe's `slide` rows).
  Approximation: only between two convex shapes, so a floor made of a mesh or a several-piece union can still catch a body.
  Approximation: such a body also goes up a step of 0.05 or less at any speed, where Studio at 40 studs/s can tumble onto it.
- Approximation: a ball or cylinder rolling over a seam ends a little behind one on a single floor: 0.02 studs for one seam at 10 studs/s, 0.17 for a wheel over 4-stud tiles at 20, and a car loses up to 0.3.
- A light part holds a heavy one: a cube 100 times as heavy set on a 2-stud cube sinks 0.055 into it, where Studio's sinks 0.056, and the lower cube 0.011 into the floor ([below](#a-light-part-under-a-heavy-one)).
  Approximation: one dropped onto it from 5 studs still goes through it, and so does one 200 times as heavy set on it.

- Rapier solves bounce after the step, one pass over a contact's points in
  turn, which can't be configured. The first points turn the body and the
  last can't undo it, so a box dropped 2 studs ended on its side, and more
  solver iterations changed nothing.
- The contact hook merges the points of a contact that has only just begun
  into one at their middle for its first step, so the bounce goes through
  the middle. Tilted landings have one or two points and rarely change.
- Hooked pairs lose Rapier's contact reuse: on every moving body that
  doubled a large place's server step (11.5 to 23 ms, and 30 to 67 ms). So
  only bodies gravity alone moved over the last step have the hook. A body
  landing is one of those, one resting or driving along isn't, and the
  same places then showed no change over three rounds.
  A body moving across the ground has it too, for seams: 200 cubes sliding
  on tiles take 0.70 ms a step instead of 0.67, and 1,000 stacked cubes no
  more than before.
- Rapier keeps a contact's points while the shapes barely move, so a
  rolling cylinder's points trailed its axle and pushed it on: one lying on
  a flat floor picked up 1 stud/s^2, where Studio's stays at rest
  (`studio-queue-21/seatopen`, the `rest` rows).
  A pair with a cylinder is worked out again once the two turn against each
  other, and a cylinder's collider has a hook so Rapier never recycles it.
- Parry's search for the nearest points loses precision on a large box: on a
  60 by 1200 floor its normal tilted up to 4 degrees now and then, which
  kicked a resting wheel along. A cylinder lying over a box's face, wholly
  within its edges, has its two contacts worked out directly instead.
- Approximation: a body a force or mover pushes in the air isn't noticed,
  and lands as Rapier has it.
- Rapier stops every overlap at once, and extends a contact in a straight
  line within the step, so a ball passing an edge it barely overlaps (or
  misses by less than Rapier's 0.02-stud lookahead) took a sideways
  shove and spin from it. The hook lets a falling body's grazing contacts
  (it moves more across them than into them) and settling ones (slower than
  2 studs/s) sink 0.05 studs before they
  push back, which lets through the brushes Studio
  ignores and still catches overlaps of 0.06 or more (Approximation: the
  in-between cases always pass). A body that has just landed keeps the
  hook one more step without that allowance, because Rapier goes on
  reusing a pair's last contacts once the hook is off, and those must not
  carry it; the landing merge above had the same problem.

## Open differences in resting and bouncing parts

Measured 0.751, set `physics-rest`, probe `rest_contacts`, two captures.
A 2 stud Plastic box dropped on an anchored floor rebounds at about half its impact speed every time in Studio (41.7 to 20.8, 21.7 to 10.8, 12.1 to 6.0, 7.1 to 3.5 studs a second), so it touches the floor five times before it rests.
Without gravity it rebounds at elasticity times the impact speed, within 0.4%, for elasticity 0 to 1 and speeds of 1 to 80 studs a second, and not at all at 0.5 (probe `rest_bounce`).
Rook's solver also rebounds at elasticity times the speed at the start of the impact step.
A speed read after the frame is lower by the gravity of the frame's later steps.
The 0.05 stud sink allowance held a small rebound inside the floor, so it applies only to grazing contacts and to ones slower than 2 studs a second, which settle a part as deep as Studio does (1.998 for a 2 stud box, against 2.000 without it).
With no rebound to hold, every falling contact keeps the allowance below a combined elasticity of 0.01: a part of elasticity 0 dropped 2 or 4.5 studs on Plastic (combined 0.005) stays 0.050 deep in Studio, blocks and balls, all 8 copies in both sessions (set `rest-scenes`, probe `rs_bounce`).
In the step it bounces, Studio also lifts the box out of the floor and moves it at the rebound speed: from 4.5 studs it rises 1.227, 0.342, 0.094 and 0.012.
Rook does the same for a falling body that lands on anchored parts only, and rises 1.233, 0.349, 0.111 and 0.034.
The lift and the move cost no more energy than the part came in with, so nothing gains height at elasticity 1.
Taking their whole cost out of the rebound instead gave 1.097, 0.296 and 0.077 and only four touches.
At elasticity 1 a box or ball falls from 4.45 to 3.61 studs in 8 seconds. Studio's sessions disagree there: one holds at 4.55, the other climbs from 5.05, the ball to 11.08 (probe `rest_apex`).
Approximation: a body that lands on another moving body stays as deep as it hit.
Approximation: a box dropped from 0.05 rises 0.018 and Rook reports touching until the faces are 0.02 apart, so it begins touching once where Studio's does three times.
Two boxes resting face to face keep equal tilts in Studio.
In Rook, two that start 0.05 studs inside the floor do not list each other in `GetTouchingParts`: parting moves each to its resting depth, so neither falls onto it and tilts.
Without gravity Rook (main, probe `rest_bounce`) still differs: it loses 2.3% at elasticity 1, rebounds 2% at elasticity 0 and bounces at 0.5 studs a second.

A block dropped from 0.2 to 1 stud onto a flat anchored block bounces straight up, but onto a mesh with `Hull` fidelity it is struck at one point and leaves spinning at 2 to 33 radians a second, wherever it lands on the face (set `edgespin103`).
The two Studio sessions strike different points, so Rook keeps the whole face and a box near a rim stays where Studio's can tumble off (set `edgerest103`, and the 7th box on the 4 sided prism of `wide-faces`).
A box let go touching the face stays in both engines, except that Studio's mesh also drops one whose centre is 0.05 studs inside the rim.

## Free spin

Measured 0.751, probe `rest_spin`, two captures.
A written `AssemblyAngularVelocity` or `ApplyAngularImpulse` turns a part from the first step after it, by the same angle and with the same decay in Studio and Rook.
A part made in the same frame is stepped further by Studio in that frame: 5 steps of 1/240 s in one session and 6 in the other, where Rook takes 4.
So after 0.4 s of spin such a part is about one step further round in Studio, which Rook does not copy.

## A light part under a heavy one

Measured 0.751, set `physics-overlap-load`, two sessions: a 2-stud cube of density 1 on an anchored floor, and a second one of density 1, 10 or 100 set on it, after 5 seconds.

| Load | Lower cube in the floor, Studio | Rook | Upper cube in the lower, Studio | Rook |
|---|---|---|---|---|
| 1 | 0.005 | 0.003 | 0.007 | 0.002 |
| 10 | 0.005 | 0.003 | 0.025 | 0.015 |
| 100 | 0.005 | 0.011 | 0.056 | 0.055 |

A lower cube that already was 0.05 deep stays 0.050 deep in Studio under every load, and 0.052 to 0.061 in Rook.
One Studio session of the 100 times load ended 0.011 above the floor instead.

A soft contact in Rapier gives way in proportion to its impulse over its own effective mass.
The mass is that of the light cube and the impulse that of the whole stack, so the depth grew with their ratio, to 0.139 at 100 times.

- A contact is as soft as before down to 0.003 studs against an anchored part and 0.028 between two moving ones, then keeps 0.06 and 0.25 of that softness.
  Rigid contacts with the floor held the lower cube at 0.005, but with stiff ones above them the pair kept trembling: at up to 0.44 studs a second under 50 to 100 times the mass, and with these values not at all in 72 pairs of 15 to 100 times.
  At 0.002 studs a wheel bouncing over the seams of a floor already met the stiff part: a quarter of 24 runs ended more than 0.45 studs from the same run on one floor, against 0.22 before and 0.21 with 0.003.
- Some contacts have no impulse that satisfies them, such as a block squeezed between two anchored ones or a part whose joint holds it inside the floor.
  There a rigid contact pushes harder every step until the body jumps out, so four kinds stay as soft as before: those of a body with a constraint, those deeper than Rapier's fastest push can answer (0.16 studs), those in their first step, and the part of a load past what that push answers.
- A wheel has a constraint, so it rests and drives as before.

## Stacks under load

Measured 2026-12-25 (Studio 0.751, set `platform-stacks`, two sessions): towers of 5, 10 and 20 cubes of 2 studs, built touching, sampled every 0.1 s for 2 s.

| Tower | Top cube after 1 s, Studio | Rook | Deepest contact after 1 s, Studio | Rook |
|---|---|---|---|---|
| 5 | 0.128 and 0.219 down | 0.031 | 0.050 and 0.048 | 0.011 |
| 10 | 0.474 and 0.496 | 0.128 | 0.055 and 0.066 | 0.025 |
| 20 | 1.12 and 1.15 | 0.438 | 0.061 and 0.062 | 0.034 |

In Studio a contact stays near 0.05 deep whatever it carries, so a tower's height falls about in step with its number of cubes.
In Rook a contact is a spring down to 0.028 deep: its depth grows by about 0.0026 studs for each cube it carries, so a tower ends higher than Studio's.
The towers of 20 fall by themselves in Studio after about 1.4 s, at different times in the two sessions.

The trials below were made on softer contacts between moving parts (30 Hz), where the towers ended 0.116, 0.502 and 2.105 down.
No solver setting gave Studio's numbers:

- A stiffer contact spring (45, 60 or 90 Hz for 30) shrinks every tower together: at 60 Hz the tower of 20 is 0.55 studs down but the tower of 10 only 0.14.
- 8 or 16 solver iterations, or 4 internal iterations per solver iteration, leave the depths as they are.
- The allowed linear error changes nothing.

Inference: matching it takes a contact that gives way freely to about 0.05 and then stiffens, which would be a contact hook on resting pairs and is not built.

### The stiffening contact hook, tried and not built

Measured 2026-12-25 on Rook's towers: the hook made a resting contact deeper than a free depth push as if it were several times deeper past that depth.

| Free depth, factor | Top drop of 10 at 1 s | Top drop of 20 at 1 s | Deepest contact of 20 |
|---|---|---|---|
| off | 0.502 | 2.107 | 0.207 |
| 0.045, 4 | 0.386 | 1.151 | 0.086 |
| 0.05, 6 | 0.396 | 1.097 | 0.077 |
| 0.055, 6 | 0.415 | 1.160 | 0.081 |
| 0.1, 8 | 0.502 | 1.603 | 0.114 |
| Studio | 0.474 and 0.496 | 1.12 and 1.15 | 0.061 and 0.062 |

The tower of 20 matches, the tower of 10 ends shallower than Studio's, and the tower of 5 is untouched.
It fails on cost: a hooked pair loses Rapier's contact reuse, and the hook alone, with a factor of 1, took the median step of 1,000 stacked cubes (100 towers of 10) from 15.2 to 32.3 ms on a loaded machine.
With 0.055 and 6 the medians of 12 interleaved runs were 20.7 ms for 13.3 (stacked), 2.0 for 1.8 (falling boxes) and 2.1 for 2.3 (sliding cubes), with runs spreading over a factor of 2 to 3.
A free depth of 0.1 leaves towers of 10 unhooked, so the stacked scene costs the same within that spread, but only the taller towers change and not enough.
