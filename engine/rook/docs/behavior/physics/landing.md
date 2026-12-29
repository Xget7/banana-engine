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
  The pair then stays where that leaves it, because a contact less than 0.051 deep pushes nothing apart ([below](#a-light-part-under-a-heavy-one)).
  The speed and spin the first two steps added are taken back, the second for the impulse Rapier carries over.
  Approximation: a pair left that way stays that deep while it slides or tips, where Studio lets it rise part of the way, by no single rule.
  Under a load of 1, 10 or 100 times its mass it is within 0.003 of Studio's depth.
  Contacts between moving parts are as stiff as those against anchored ones (60 Hz, set `physics-overlap-load`).
  A stack that sags under its load is not pushed apart.
- A part freed inside an anchored one while a ball socket hangs it from an anchored part swings about the socket until its deepest corner is 0.05 deep, and stays there at rest.
  In Studio one 0.2 deep with the socket 4 studs above moves (0.199, 0.005) and one 1 deep (1.205, 0.186), which is that turn (set `physics-overlap-kinds`).
  Rapier's push left it swinging at 1.9 to 2.9 studs a second.
  Approximation: only with one joint and no limits.
  A part moved away from its socket comes back [by its joint's rule](joints.md#a-part-moved-off-its-joint) first.
- Approximation: assemblies held by any other joint or constraint, terrain and shapes made of several pieces (meshes, unions) keep Rapier's slow push.
  Characters are parted like parts, as is a union or mesh whose saved collision is one hull.
  Approximation: the two-cube bar `UnionAsync` makes offline is not one, so it keeps Rapier's push where Studio parts it like a part.
  A ball whose center sits exactly on a face is left where it is, where Studio pushes it out.
- A part that lands and bounces slows along the ground by its friction times the whole normal impulse, `(1 + elasticity)` times the speed it arrived at, and stays level while the line of that impulse stays inside what it touches with (Studio 0.751, set `landslide103`: 30 studs/s on friction 0.3 leaves 8.2 at elasticity 0.5 and 1.1 at 1; a 2 by 6 by 1 part at 20 tips at 1.8 rad/s).
  Rapier's bounce pass has no friction, which spun the same parts at up to 11 rad/s, so for a body bouncing alone off one anchored surface Rook solves all corners, bounce and friction together.
  A blow that turns a corner's sliding around rubs nothing: with -22 studs/s along the ground before it, a tilted part turning at -22 rad/s keeps exactly -22 after it, and at +22, where the corner goes on sliding the same way, it drops to 12.6 (Studio 0.751, probe `be607-blow`, 10 of 10 cases follow this).
  So each corner is first struck without friction, and only those that still slide the way they arrived are rubbed.
  A 4 by 1 by 4 Seat with an R15 rider, dropped tilted 15 to 25 degrees, lands flat in 11 of 11 drops in Studio and in 10 of 11 in Rook, which tips over at 25 degrees (set `be607-seatedge`).
  A part of elasticity 0 is struck the same way with nothing coming back, so it lands flat without turning (Studio, set `landslide103`: a 4 by 1 by 4 part at 30 studs/s keeps 14.8, and one at 8 stops).
  Approximation: a body with joints, on two surfaces at once or on a conveyor keeps Rapier's solve.
- A body resting on one floor sits a little below its top (0.0014 studs), and Rapier, solving the next floor alone, met its side face there and stopped the body dead.
  So a contact of a body moving across the ground faster than 0.2 studs/s is dropped where it points sideways and the two overlap in height by 0.05 or less (and by less than half of the thinner one), plus the depth the body already stands at, so one 0.05 deep passes on too (Studio, the load probe's `slide` rows).
  Approximation: only between two convex shapes, so a floor made of a mesh or a several-piece union can still catch a body.
  Approximation: such a body passes a step of 0.05 or less at any speed and stays that much deeper in it, where Studio lifts it by up to 0.03 and at 40 studs/s can tumble onto it.
- Approximation: a ball or cylinder rolling over a seam ends a little behind one on a single floor: 0.02 studs for one seam at 10 studs/s, 0.17 for a wheel over 4-stud tiles at 20, and a car loses up to 0.3.
- A light part holds a heavy one: a cube 100 times as heavy set on a 2-stud cube sinks 0.059 into it, where Studio's sinks 0.056, and the lower cube 0.002 into the floor ([below](#a-light-part-under-a-heavy-one)).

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
The 0.05 stud sink allowance held a small rebound inside the floor, so it applies only to contacts that graze a side.
A part that lands slower than 2 studs a second settles by the depth every contact gives way to ([below](#a-light-part-under-a-heavy-one)).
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
| 1 | 0.005 | 0.002 | 0.007 | 0.004 |
| 10 | 0.005 | 0.002 | 0.025 | 0.019 |
| 100 | 0.005 | 0.002 | 0.056 | 0.059 |

A lower cube that already was 0.05 deep stays 0.050 deep in Studio under every load, and 0.051 in Rook.
A cube of 10 times the mass that fell onto the lower one ends 0.034 deep in Rook, and 0.025 in Studio.
One Studio session of the 100 times load ended 0.011 above the floor instead.

Studio's contacts follow one rule in these sets and in `be607-long`:

- A contact less than 0.051 studs deep is not pushed apart.
  It gives way slowly under its load, at about 0.0035 studs a second times 1 plus the load's mass over the support's.
- Past 0.051 it is a stiff spring.

Rook solves contacts by that rule ([Rapier changes](../../../../../web/vendor/rapier3d/VENDORED.md#contact-sink)).
The depth no longer depends on how the solver shares the load, and a contact at rest needs no hook.
Such speeds are 1e-5 studs in a step, less than a 32-bit position 100 studs up can hold, so a body carries what rounding left out to its next step.
A slow drift that rounding used to hide far from the origin now shows there too: a frictionless block wedged half a stud deep between two walls moves 0.23 studs in a second at 33,000 studs, as it already did at 0, and Studio's stays (set `physics-overlap`).

### Heavy parts dropped onto light ones

Measured 0.751 on 2026-12-29, two sessions: a 2-stud cube asleep on an anchored floor, and a second one 3 to 200 times as heavy let go above it, after 5 seconds.
"Holds" is a load at rest on the cube, "beside" one that slid off it, and "through" one that pushed the cube out of the world.

| Load | Height | Studio | Rook |
|---|---|---|---|
| 3 | 0.5 to 15 | holds | holds |
| 10 | 0.5 to 5 | holds | holds |
| 10 | 15 | holds, through | holds |
| 30 | 0.5 and 2 | holds | holds |
| 30 | 5 | holds, through | holds |
| 30 | 15 | through | beside |
| 100 | 0 | holds | holds |
| 100 | 0.5 | holds, beside | beside |
| 100 | 2 | beside | beside |
| 100 | 5 | through | beside |
| 100 | 15 | through | through |
| 200 | 0 | holds, beside | holds |
| 200 | 0.5 | beside, through | beside |
| 200 | 2 to 15 | through | beside |

Where both hold, the two contacts end within 0.03 studs of Studio's and the load leaves the cube at up to 2.5 studs a second, against 3.8 in Studio.
The exception is 10 times from 15 studs, which rebounds at 9.9 against 0.1.
Before, the cube threw a load of 3 to 30 times back at 2 to 12 studs a second.

- While two parts still close at more than 1 stud a second, the contact between them builds up its push over several solver steps, so stopping a heavy load does not throw it back.
  A contact deeper than 0.15 studs that is not closing at a stud a second counts as wedged and is pushed out by the spring.
- Some contacts have no impulse that satisfies them, such as a block squeezed between two anchored ones or a part whose joint holds it inside the floor.
  A rigid contact would push harder every step until the body jumps out, so a contact stays as soft as before on a body with a constraint, and once its push is at Rapier's fastest.
- A wheel has a constraint, so it rests and drives as before.

## Stacks under load

Measured 2026-12-25 (Studio 0.751, set `platform-stacks`, two sessions): towers of 5, 10 and 20 cubes of 2 studs, built touching, sampled every 0.1 s for 2 s.

| Tower | Top cube after 1 s, Studio | Rook | Deepest contact after 1 s, Studio | Rook |
|---|---|---|---|---|
| 5 | 0.128 and 0.219 down | 0.039 | 0.050 and 0.048 | 0.016 |
| 10 | 0.474 and 0.496 | 0.188 | 0.055 and 0.066 | 0.052 |
| 20 | 1.12 and 1.15 | 0.660 | 0.061 and 0.062 | 0.063 |

In Studio a contact stays near 0.05 deep whatever it carries, so a tower's height falls about in step with its number of cubes.
In Rook the lowest contacts reach that depth within a second and the ones above, which carry less, are still on their way.
The towers of 20 fall by themselves in Studio after about 1.4 s, at different times in the two sessions.
In Rook they stand, 0.976 down after 2 s.

Inference: Studio's towers reach their depth in the first 0.1 s because its solver does not carry the whole load up the tower in one step, so the lower contacts start under a load they do not hold.
Rapier's does, and more or fewer solver iterations, a stiffer spring (45, 60 or 90 Hz) or another allowed error did not give Studio's numbers.

Contacts between two moving parts take about 6% more processor time for 1,000 stacked cubes kept awake, and none for 1,000 sliding wedges.
