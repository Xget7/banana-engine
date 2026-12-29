# Scene queries

Checked against Studio 0.746 on 2026-11-06.

Rays, shape casts, regions, overlaps and touching parts
(`rook_physics::query`).

Queries see the current DOM, not last frame's physics: scripts often
create or move a part and query in the same frame (Observed: a ray hits a
part created or moved just before it).
So every query first brings the
world up to date, then puts the colliders of bodies moved or rebuilt
since the last step where they are now, in the broad phase too (Rapier
only does that when it steps).
Filters (`CanQuery`, ignore lists,
collision groups) are read from the DOM per candidate, so they're always
current as well.

Observed in Studio 0.742 unless noted:

- A part is skipped when both `CanCollide` and `CanQuery` are off
  (`CanQuery` alone does nothing while `CanCollide` is on).
  `Transparency` doesn't matter; anchored and unanchored parts count.
- Rays don't hit a part they start inside (or on the surface of), and
  reach at most 15,000 studs (`query::MAX_RAY_LENGTH`).
- Region3 and the `GetPartBounds*` queries test each part's `Size` box
  (`shape::world_box`); touching faces count.
  Rook finds the candidates
  in an index of every part's `Size` box (`query/bounds.rs`), so a
  turned cylinder or wedge is found near its box's corners, where its
  shape's own bounds don't reach. `GetPartsInPart` and
  `GetTouchingParts` test real shapes and need the parts to overlap
  ([overlaps](#overlaps)).
- A ray's `Position` is rounded as the hit part places it.
  Saved Studio rows on a part turned 45 degrees read (2.8284268, 100, -2.8284268) for a ray straight down at (2.828427, -2.828427).
  Inference: the origin and direction are turned into the part's frame, the hit is found there and turned back, which gives all 48 saved ray positions.
  Rook uses the same arithmetic for a WorldModel's rays, which no saved row covers.
- Terrain: rays and shape casts hit its surface, water's too unless they
  ignore water, and report Terrain with the material hit; a ray starting
  inside it hits nothing until it leaves.
  Region3, the `GetPartBounds*`
  queries and `GetPartsInPart` never return it; `GetTouchingParts` does
  where a part overlaps its solid surface, whatever the part's
  `CanCollide`.

## Include and exclude lists

`RaycastParams` and `OverlapParams` take `ExcludeInstances` and
`IncludeInstances` beside the older `FilterDescendantsInstances` and
`FilterType`.
Measured in Studio 0.748 on 2026-11-22 with rays through
walls, one inside a Folder:

- Both read nil until set, and can be set back to nil.
- Every list narrows what the query can hit, so they intersect: with
  `FilterType` Include over a Folder and `IncludeInstances` naming a wall
  outside it, nothing is hit.
- Exclusion wins: a part both included (by either list) and excluded is
  skipped.
- Descendants count, as for `FilterDescendantsInstances`: naming a Folder
  covers the parts in it.
- An empty `IncludeInstances` hits nothing.
- An assigned table is copied: adding to it afterwards changes nothing,
  and reading the property gives a new table.

## WorldModels

Observed in Studio 0.747 on 2026-11-14:

- A WorldModel is a world of its own.
  Its queries find only the parts
  whose nearest WorldRoot it is, also inside Models in it, and not those
  of a WorldModel inside it, which its own queries find.
  A part directly
  in a ViewportFrame, outside the WorldModel, isn't found.
- Workspace's queries never find a WorldModel's parts, even a WorldModel
  in Workspace; nothing simulates them (an unanchored part in one stays
  put, a part on its floor touches nothing).
- Its parts still form assemblies under Workspace (measured 0.751 on
  server and client, set `assembly-sides`): welded parts report one
  `AssemblyRootPart`, mass and center, share a written velocity, and an
  anchored part's `AssemblyMass` is infinite. Impulses are ignored
  (`rook_physics::assembly::Assembly::read`).
- The same holds for a WorldModel in ReplicatedStorage or ServerStorage
  (measured 0.751.0.7511598 on server and client, set `be004-open`):
  welds and motors are active, `GetTouchingParts` lists the model's
  overlapping parts and an anchored part `IsGrounded`. A parentless
  WorldModel and a Folder outside Workspace give no assembly, and
  `GetVelocityAtPosition` reads zero there.
- A WorldModel out of the DataModel finds nothing; in it (a ViewportFrame
  in a ScreenGui, say), it finds its parts where they are now, moved or
  not, by the same rules as Workspace (`CanQuery` off with `CanCollide`
  on still counts).

Rook gathers a WorldModel's parts and shapes when it's first queried and
again only after something in it changed, which the journal Physics
reads anyway tells (`query/world_models.rs`); a WorldModel holds a model
or two, so its queries test its parts one by one.
Workspace's world is
the parts under Workspace with no WorldModel between
(`shape::in_workspace_world`).

## Model:MoveTo

`conformance/cases/physics/move_to.luau`; `Physics::rise_out_of_parts`.

- The model moves so its PrimaryPart, or its bounding box's center without
  one, is at the target, then up until nothing is in its way.
  All of it moves
  together, by the highest lift any of its parts needs.
- Each overlap lifts it to where it would rest on that part dropped from
  above, by real shapes: a ball over a block's edge sinks past the corner, a
  turned cube rests on its edge.
- *What's in the way.*
  Parts with `CanCollide`, anchored or not, in a group
  the model's part collides with. `CanTouch` and `CanQuery` make no
  difference.
  Terrain and water never are.
  Of the model's own parts, those
  with `CanCollide` off aren't tested.
- *How much counts.*
  A face merely meeting another doesn't lift it, from
  above or the side; sinking 0.0001 does.
- *Rising.*
  The check repeats from where it stopped, so a gap too small is
  passed.
  A gap counts as too small unless it's about 0.015 taller than the
  model: 0.01 is passed, 0.02 stops it.
- Outside Workspace, or empty, the model stays where it is and nothing is
  raised.

## Overlaps

Measured in Studio 0.749 on 2026-12-02, with 2-stud cubes near the origin,
where float error is a millionth of a stud; `query::overlaps::OVERLAP`.

- Shapes overlap once one sinks 0.0002 studs into the other: 0.00018
  doesn't count, faces that only meet don't either. `GetPartsInPart`,
  `GetTouchingParts` and `ArePartsTouchingOthers` share the rule, balls
  included.
  Far from the origin a position holds fewer digits, so the
  same offset typed in may land either side of it.
- A part pressed against another counts, as Studio lets a loaded contact sink: a 2-stud cube pushed at a wall with 0.3 times its weight sinks 0.005 to 0.007 studs, with 3 times 0.018 to 0.020, and the root of a character that walks along the wall 0.002 to 0.005 (Studio 0.751, probe `walldepth`).
  Rook's walker stays at the face, so `GetTouchingParts` also lists a part whose contact carries over a tenth of the lighter body's weight (Approximation; set `be623-slide`).
- `OverlapParams.Tolerance` lets a gap count as overlap: with a gap of
  0.03 between two cubes, a Tolerance of 0.02 finds nothing and 0.04
  finds the other cube.
  A gap of 0.01 is found at 0.05.

## Order and timing

Measured in Studio 0.749 on 2026-12-02.

- Regions, bounds and overlaps list parts in space, not in the order they
  were made.
  The world is cut into 256-stud cells, taken in order of x,
  then y, then z; inside one, parts come in Z-order (Morton order) of
  8-stud cells, a cell's z bit above its y bit above its x bit at each
  level.
  400 half-stud parts scattered over 200 studs came back exactly
  so; parts larger than a cell came before the small ones in their
  corner of it.
  Which way a part on a cell's edge goes, and the order
  inside one 8-stud cell, weren't settled.
- `FindPartsInRegion3` (and its lists, and `IsRegion3Empty`) don't see a
  part made in the same frame: ten tries out of ten found nothing until
  the next frame.
  A part only moved this frame is found where it is now.
  Rays, `GetPartBoundsInBox` and the other modern queries find a new
  part at once.

## ArePartsTouchingOthers and Shapecast

Measured in Studio 0.749 on 2026-12-02.

- `WorldRoot:ArePartsTouchingOthers(parts, overlapIgnored)` is true when a
  part in the list overlaps a colliding part outside it by more than
  `overlapIgnored` (default 0.0002, the [overlap](#overlaps) rule): parts
  in the list ignore each other, a part with `CanCollide` off isn't
  touched, an empty list is false.
  A cube 0.1 into another counts with
  0.099 ignored, not with 0.101.
  Anything but a BasePart in the list
  raises `All objects passed to ArePartsTouchingOthers must be
  BaseParts, got a <class>.`
- `WorldRoot:Shapecast(part, direction, params)` sweeps the part's own
  shape, unparented or not, and reports the hit as `Blockcast` does: a
  2-stud cube cast 40 studs at a wall 19.5 away hits at a `Distance` of
  18.5, `Position` on the wall's face; a ball the same; turned 45° the
  cube's corner reaches it at 18.086.
  A cast starting inside something returns nil.
  Studio 0.749 returned nil for an empty MeshPart.
  In 0.751.0.7511587 the same shape category swept its size box in Workspace and WorldModel on server and client.
  A downward cast through 9 studs with a 1.2 stud high part hit at 8.4 studs.
  Over 1,024 studs raises
  `Attempt to shapecast with distance 2000.000000.
  The maximum distance
  is 1024.`, and anything but a BasePart `Shapecast argument #1 expects a
  BasePart`.

Banana's sweep, checked against its own geometry and not against Studio:

- A cast whose size changes along its way stops where the resized shape first comes within `margin` of the target.
  Saved hulls and terrain are swept piece by piece, in Workspace and in a WorldModel alike.
- `Position` is on the target's surface, with or without a margin.
- Over 9,000 generated casts (blocks, balls, cylinders, wedges and corner wedges, turned or not, size gradients -1 to 0.5, margins 0 and 0.25) `Position` is within 0.003 studs of the target's surface and 0.005 studs of the cast shape on all but 42 of 4,686 hits, and no overlap deeper than 0.005 studs is missed.
  The 42 are casts whose walk, described below, ends before its corners surround the contact.
  A plane through the hit along `Normal` separates the two shapes to within 0.001 studs.
- A ball's margin scales with its radius under `SizeGradient`, for a ball Part in `Shapecast` as for `Spherecast`.
  Roblox documents this for `Spherecast` only, and the missed sweep below is the evidence for the Part (Inference).
  Every other shape keeps its margin.
- A ball's `Normal` points from the hit to its center, except on those casts.
- These bounds hold near the origin.
  At 10,000 studs a coordinate's own resolution is about 0.001 studs.

Regressions: `rook-physics` tests `sweeps::casts_meet_every_shape_where_the_grown_shape_touches_it`, `sweeps::a_ball_parts_margin_grows_with_it_as_a_spheres_does`, `sweeps::a_shrinking_balls_margin_shrinks_past_a_target`, `sweeps::a_rim_crossing_an_edge_is_reported_square_to_both`, `sweeps::crossing_edges_are_reported_where_they_cross`, `sweeps::aligned_block_contacts_are_weighted_by_face_width`, `sweeps::aligned_contacts_keep_their_weight_far_from_a_large_blocks_center`, `sweeps::a_face_met_along_an_edge_is_weighted_by_both_lengths`, `sweeps::a_tilted_block_is_met_at_its_lowest_edge`, `sweeps::width_weights_hold_through_quarter_turns_and_stop_at_a_visible_yaw`, `sweeps::flat_faces_of_every_shape_are_weighted_by_width`, `sweeps::an_edge_resting_askew_on_a_face_meets_it_where_studio_reports`, `sweeps::a_yawed_face_meets_a_face_where_studio_reports`, `sweeps::crossing_edges_meet_where_studio_reports`, `sweeps::a_rim_crossing_an_edge_meets_it_where_studio_reports`, `sweeps::growing_casts_meet_scaled_saved_hulls_in_both_worlds` and `sweeps::growing_casts_meet_terrain`.

### Where a shape cast reports its contact, 2026-12-22

Checked against Studio 0.751.0.7511598, two Play sessions per side.

Rook finds the contact with a GJK ray cast (van den Bergen, 2004) in the target's own frame, in 32-bit floats.
It keeps up to four corner pairs, one corner from each shape, and moves the cast forward each time the newest pair shows a gap.
`Position` is the kept corners of the target weighted by their share of the nearest point, and `Normal` is the direction of the last move.
Where many points touch at once, the corners the walk happens to keep decide which one is reported.
That Studio walks this way is an Inference from the positions it reports.

- The walk starts from the cast's corner furthest along its direction and the target's corner furthest against it, and does not keep that pair.
  In a target box, a positive component picks the high end of that axis and a negative one picks the low end, including signed zeros.
  When the sweep runs perpendicular to two box faces, or a rounded floor sensor sweeps a box, the sign of a zero in the target's frame is kept when the direction is reversed (Studio 0.751.0.7511605, Inference).
  Build 7511598 behaved as if it negated the whole direction, so a transverse `+0` started at the low end.
  In `blockcast-ties`, `-16 * Vector3.xAxis` gives negative transverse zeros and hits the middle of the shared span.
  With `Vector3.new(-16, 0, 0)` it hits the high end.
  Negating only one transverse zero leaves the result at the high end because the transformation into the box's frame adds a positive zero.
  Oblique casts negate the whole direction.
  The server cast `yaw-0.7854` still travels 8 studs, but its contact changes from `(1.0291, 1, 0.9433)` in 7511598 to `(1.3649, 1, -0.0791)` in 7511605.
  Both sessions of each build agree.
  The precise build where the choice changed between the two captures is unknown.
- It ends when the fourth pair lies within 0.001 studs of the plane of three others, or when the four surround the contact.
  The first three then give `Position`.
- If the cast has just moved and those three do not reach the contact, the walk goes on with the nearest face.
  Of the 24 captured casts where going on and stopping give different contacts, 21 match going on, none match stopping and 3 match neither.
- A cast without a size gradient takes its distance from an exact sweep first, and keeps that result if the walk disagrees by more than 0.05 studs.

In Workspace and WorldModel, when two sibling parts meet a block at the same distance, the one parented first wins.
Removing it and parenting it again puts it last.
Moving the other part 0.001 studs closer wins over that order (Studio 0.751.0.7511605, both directions).
A growing cast can reach the same plane one float apart depending on the corners it kept.
Rook treats adjacent representable distances as tied.
For parts with different parents Rook falls back to creation order, which is unverified.

A freshly generated union can have more than one corner furthest along the search direction.
Rook keeps the first such vertex in each collision hull.
Reversing the inputs to `UnionAsync` in Studio changed the contact in 41 of 72 paired casts even with the same size, pose and cast direction.
The two Studio sessions agreed on all 144 casts.
The order of the generated vertices remains unverified.

For flat faces and edges that share a direction this gives a simple weight.
When opposite ends of the two faces pair up, with target width `W`, cast width `w` at the hit and center offset `d`, `Position` sits `d * W / (W + w)` from the target's center.
A margin does not widen `w`.

Rows equal to Studio in every printed digit:

| Set | Rows per side | Server | Client |
| --- | --- | --- | --- |
| Flat faces with size gradients | 30 | 30 | 30 |
| Flat faces with offsets | 24 | 24 | 24 |
| Paired shapes | 31 | 30 | 31 |
| Edges | 72 | 59 | 60 |
| World positions, resting edges, yaw, wedges, margins and rims | 55 | 42 | 50 |
| Upright blocks, wedges, corner wedges, cylinders and balls | 39 | 26 | 26 |

The rest differ for these reasons:

- Two crossing edges end the walk on the sign of a rounding residue.
  Studio reports either the crossing or a point up to 0.6 studs along the target's edge, and changes between them for the same local geometry at another world position.
  Rook makes the same two choices but not always on the same row.
- Thirteen of the 39 upright casts differ for the same reason: the walk meets an exact tie between two corners or two faces, and the order of the operations decides it.
  One of them, `open-5720`, misses in Studio and hits in Rook.
- The order of those operations is not known.
  Orders fitted to two thirds of the rows match nearly all of them, and match the rounding-sensitive rows held out at 33 of 40 at best, where a random order gets 27.
  Orders with and without fused multiply-add fit equally well, so the saved rows do not decide between them.
- On the client, `target-parallel-4x4x4` and `turn-x.7-y.3-z.2` end the walk early in Rook and land 0.09 and 0.02 studs below the edge Studio reports.
- On the client, a block turned 45 degrees on a face, `yaw-0.7854`, differs by 0.02 studs in X and Z.
  The cause is not known.
- Cylinder rims on edges and sweeps 1599, 1677 and 2239 differ by up to 0.002 studs, most by 0.0001.

The harness stores the Studio runs under `out/relay-coverage/qual20-physics/probes/cast-shapes` and `out/relay-coverage/qual21-casts`, with the Rook replays and the model under `out/relay-coverage/qual21-casts/edge-rule`.

## The mouse

`conformance/cases/input/mouse_rules.luau`, on a Studio client.

- `Mouse.Target` and `Mouse.Hit` come from a ray 2,048 studs long from the
  camera: a face at 2,048 is hit, one at 2,049 isn't.
- On a miss `Target` is nil and `Hit` sits 10,000 studs along the ray.
- It sees what legacy rays see.
  Parts with `CanCollide` off count, and so do
  see-through ones, whatever else is set; a part with `CanCollide` and
  `CanQuery` both off doesn't. `CanTouch` makes no difference.
- `TargetFilter` leaves out an instance and everything in it.
- So does the local player's `Character`: the mouse looks through the
  whole model, accessories and any part put in it included, from any
  camera, so a click reaches what's behind it (measured in Studio 0.747,
  2026-11-11).
  Another character, such as an NPC, blocks it.
- It acts as the `Default` group, as legacy rays do: with a wall in a group
  that doesn't collide with `Default` in front of another, `Target` is
  the one behind (measured in Studio 0.749, 2026-12-02, with the group
  registered on the server).

## Collision group mutation checks

On 2026-12-20, two Studio 0.751.0.7511598 Play sessions ran the same
checks on Workspace, WorldModel and PhysicsService.
Missing names for
registration and rename and a missing collision flag failed argument
validation before client authorization.
An empty unregister name produced
the server-only error on clients and the invalid-name error on the server.
The legacy PhysicsService creation call also rejected the client.

The harness stores the paired traces under
`out/relay-coverage/world-batches/group-validation`.
The probes covered
ordinary scripts.
Plugin access and arbitrary argument coercions remain
outside this comparison.

## Retained path occlusion, 2026-12-20

Does computing another clear route activate obstacle notifications?
In two Studio 0.751.0.7511598 Play sessions, both server and client returned
`-1` from `CheckOcclusionAsync(1)` after wall insertion, even with listeners
and a second clear computation before insertion.
Computing a detour then
reported waypoint 4 on the retained path.
Removing and reinserting the wall,
then disabling and enabling collision, produced the sequence
`Blocked(4), Unblocked(4), Blocked(4), Unblocked(4), Blocked(4)`.

An anchored part that is moved onto a path fires `Blocked` without another computation (measured, `core` probe row `moving on path` and `links` probe row `wall on the floor`).
A part inserted there fires `Blocked` only when the path is old enough (Studio 0.751.0.7511605, 2026-12-28).
In 40 insertions over four Play sessions, a path at least 0.4 seconds old always fired.
Without an earlier `CheckOcclusionAsync` the youngest path that fired was 0.251 seconds old.
After one, some fired from about 0.204 seconds and others stayed silent up to 0.367 seconds, so Studio shows no exact limit.
How long the callback takes to arrive was not measured.
Checking the path before the insertion is not needed.
Rook fires from 0.3 seconds, an approximation chosen inside that range.
Below it, the wall is recorded without an event, and removing it fires `Unblocked`.
Walls that stay for less than 0.1 seconds are not reproduced.

Rook approximates this by tracking frame changes once an overlapping
computation detects an obstruction.
The earlier implementation started
tracking on any overlapping computation.
The paired probes are in
`out/relay-coverage/world-batches/path-reblock` in Banana Harness.
The experiment leaves the exact spatial update boundary, failed searches
and tracking after recomputing the retained path itself unresolved.

## Pathfinding argument validation, 2026-12-20

Two Studio 0.751.0.7511598 Play sessions on Glasswake-API returned the same
12 pathfinding outcomes on server and client.
The harness captures are in
`out/relay-coverage/world-batches/path-casts`.
A sparse options table with
only key 3 succeeded.
A mixed table containing index 1 and a named key
failed conversion to Dictionary, as did an array in Costs.
Rook uses the
presence of raw index 1 as the discriminator.
Other sparse layouts remain
unmeasured.

With a boolean start and missing distance, ComputeSmoothPathAsync reported
the Vector3 conversion first.
ComputeRawPathAsync with valid endpoints and
invalid distance text reported a float conversion error.
Legacy distance
acceptance alone leaves route length enforcement and smoothing unresolved.

## Path radius at grid crossings, 2026-12-20

In Glasswake-API, Studio 0.751.0.7511598, two Play runs on each side
produced identical waypoint coordinates in the harness fixture
`out/relay-coverage/world-batches/path-radius-default`.
On the same
flat floor, omitted options, an empty dictionary and explicit radius 1
gave a 1.5 stud lateral offset on the bending route.
Explicit radii
1.5, 2, 2.5, 3 and 4 gave offsets of 2, 2.5, 3, 3.5 and 4.5 studs.
At query Y 2000.25 the negative X route bent.
At 2001 the positive X
route bent.

Rook retains whether the caller supplied AgentRadius for this calculation.
The physical clearance radius is unchanged.
The shared mesh routes below reproduce every recorded waypoint in this fixture.

## Selecting a flat support, 2026-12-20

Studio 0.751.0.7511598 selected the lower level at query Y 2011 for
floor tops 2000.25 and 2020.25.
At 2011.01 it selected the upper level.
Creating the upper floor first gave the same midpoint result.
With the
upper top at 2021.25, the lower floor still won at 2011.5 and the upper
won at 2011.75.
See the paired server and client captures in Banana
Harness under `out/relay-coverage/world-batches/path-stack-order`.

Rook compares vertical distances to the projected waypoint heights
(the ceilings of the physical tops), breaking ties toward the lower top.
The physical top still controls geometry and clearance.
On an isolated
horizontal floor, all 170 elevation controls fit a strict distance below
65 studs for each endpoint.
The search requires a common flat support.
This does not establish jump reach, sloped-surface behavior or the ability
to pass through an overhead obstacle.
The raised slab controls in
`path-stacked-selection` require separate jump and clearance comparisons.

## Path grid crossings and floor extent, 2026-12-21

Two Studio 0.751.0.7511598 Play runs on each side in Banana Harness under
`out/relay-coverage/release-1-20261221/nav` and
`out/relay-coverage/release-1-20261221-r2` measured flat-floor routes from
X -15 to X 15 at Z 0 with explicit radius 1 and jumping disabled.
On an 80 by 80 floor with infinite waypoint spacing, an integral query Y
returned three waypoints with the middle at Z 1.5, while query Y 100.5 or
200.5 returned two.
An 80 by 12 through 80 by 80 width sweep all returned three waypoints.
On a 50 by 16 floor at integral query Y, infinite spacing returned two
waypoints and spacing 4 returned nine.
The X length sweep from 38 through 80 on 16-wide floors varied between two
and three waypoints without a monotonic boundary.
The shared mesh routes below attribute the bend to 64-stud tile edges and the simplified floor outline.
They reproduce the recorded width and length sweeps, including the narrow floor.

### Coplanar tile gaps, 2026-12-21

Studio 0.751.0.7511598 returned the same route statuses in two server and
two client runs across 60 no-jump cases on level, axis-aligned supports.
The cases varied the gap, its alignment with the world grid, the axis and
the direction of travel.

Rook infers that two eligible floors with equal transverse bounds have
continuous support when no whole one-stud cell fits between them.
For ordered edges `a` and `b`, this means `floor(b) <= ceil(a)`.
Obstruction checks use this rule, and mesh routes use the same one-stud grid.
Neither changes collision geometry.

With a 0.1-stud gap starting at X = 0, Studio retained a clear path
through opening, closing and reopening the gap.
No events fired.
At one and two studs, the no-jump recomputation returned `NoPath`.
The first blocked sample varied between client runs.
Event timing and
blocked indices remain unverified in Rook, as do material choices within
a gap and behavior on rotated or uneven tiles.

### Shared mesh routes, 2026-12-21

The `rook-navigation` crate's `mesh` module plans flat walking routes on a one-stud grid split into 64-stud tiles.
It traces and simplifies each region, merges it into polygons of up to six corners, searches across polygon edges and pulls the route tight.
These rules are inferred from Studio waypoints, because Studio does not expose its mesh.

Predictions were written before each Studio run, with two runs on the server and two on the client.
Repeats were identical.

| Unseen set | Paths | Matching before | Matching with the module |
| --- | --- | --- | --- |
| Blocks, turned blocks, floors and gates | 180 | 50 | 168 |
| Doorways with at least 5 studs of clearance | 140 | 112 | 140 |
| Tables, beams and doorways under 5 studs | 90 | 43 | 79 |

A match means the same status and the same waypoints to four decimals.
The regression tests in `rook-lua-space/src/tests/navigation/captures.rs` replay recorded Studio routes.

The mesh replaced four stages of the earlier search: the single grid crossing, the bridged floor search, the straight route between projected endpoints and the route along a shared block face.
A replay of 95 recorded sets matched 14,555 Studio rows both with those stages and without them.

These cases still differ:

- Some routes beside turned blocks take another corridor.
- Six of the 90 low-ceiling paths still differ: `doorway2` 3, `doorway14` 6, `table3` 6, `table9` 3 and 4 and `table12` 3.
- Exact ties on 45-degree floors can resolve to the mirrored route.
- Slopes still use the earlier grid search.
- A place without modifiers and links tries the earlier grid search first when `Costs` is set without a `Jump` entry, and the mesh when that finds nothing.
- Jumps to a goal on another level or over irregular floors still use the earlier planner.
- Stairs of 1-stud steps have no route.
- The mesh is rebuilt for each path, which took 11 to 28 milliseconds in a scene with 1,500 parts.
- The moment a blocked waypoint is first reported varies in Studio.
  Rook uses one fixed delay, described below.
- When a gap opens at a waypoint, Studio reports that waypoint and Rook reports the next one.

### Modifiers and links, 2026-12-22

Studio captures of modifiers and links are in `studio-queue-2/instance-services` (`pathfinding_effect`, `pathfinding_properties`) and `studio-queue-17` (`area_faces`).
The rules below come from the Creator Hub unless they say they are measured.
Studio walks a link both ways, only forward when `IsBidirectional` is off, puts one `Custom` waypoint with the link's label on the path, and finds no path for a dear link or a link without an end (measured, `pathfinding_effect`).
In the same set Studio finds no path through a `PassThrough` wall where Rook finds one, which is still open.
`PathfindingService.EmptyCutoff` accepts a write of a number or a string and still reads 0 (measured, `pathfinding_properties`).

- The area a modifier labels costs the label's entry in `Costs` per stud, whatever material lies under it.
- An entry of `math.huge` closes the area.
- `PassThrough` lets a path through the modifier's part and through the parts that part encloses.
- A link joins its two attachments, one way when `IsBidirectional` is off.
- A link costs its label's entry in `Costs`, and `math.huge` closes it.
- A path over a link has a waypoint with the `Custom` action and the link's label.
- A link connects only when each end is on a floor. Rook allows half a stud past the floor's edge and 1 stud above it (measured, `links` probe: no path with an end 1 stud beside the floor, 2 or 4 studs above it or 3 below).
- `CheckOcclusionAsync` from a waypoint before a link's `Custom` waypoint returns that waypoint's index, with nothing in the way (measured, `links` and `linkends` probes).
- A path with a waypoint more than 65,536 studs above or below the origin has no route.
- An area squared with the world reaches the whole studs it touches along each horizontal axis, low face in and high face out, however its part is turned (measured, `studio-queue-17`, `area_faces`; its paths along the other axis of a half-stud offset, and at 45 degrees, stay unexplained).

The Creator Hub leaves these open, so each is an Inference:

| Question | Rook |
| --- | --- |
| Cost of a label without an entry | 1 |
| Overlapping areas of parts that do not collide | The larger part's label wins, and a label it covers wholly closes nothing |
| A point on the face of a turned area's footprint | Inside on the low face of each of its axes, outside on the high one |
| A point of an area the agent is barred from | Takes no label from it |
| A `PassThrough` modifier destroyed or unparented | Stays in effect until a change to a part rebuilds a 64-stud tile its part stands on |
| A labelled part that collides | The label covers its top, and replaces its material |
| A labelled part that does not collide | The label covers every floor inside its bounds |
| Label of a waypoint inside an area | The area's label instead of the material |
| Modifier under anything but a part | No effect |
| Modifier without a label or `PassThrough` | No effect |
| `PassThrough` without a label | The part opens and leaves no label |
| Enclosed | The whole part lies within 1 stud of the modifier's bounds, and its top is more than 1 stud above their bottom |
| Start or goal inside a closed area | The path uses the nearest open floor |
| Which waypoint carries `Custom` | The one at the far end of the link |
| Cost of a link | Its length times the label's entry, plus 0.01 |
| Cost of the `Jump` label | It multiplies the cost of a jump, and `math.huge` forbids jumps |
| Obstacle across a link | Not looked for along the link |
| Change to a modifier or link | The next computed path uses it |

A link's far end carries `Custom` because the recorded jumps carry `Jump` where they land, and the Creator Hub describes both actions alike.
Switching `PassThrough` or moving a modifier's part in or out of the world also rechecks paths with listeners.

A route over links is a cheapest search across their ends, with each walk between them planned like any other path.
Floors too far apart to walk or jump between are never tried.
A search plans at most 256 walks.
On an Apple silicon Mac, a chain of 20 links took 33 milliseconds without jumps and 49 with them.

Costs are measured between the midpoints of mesh edges, as Detour does.
A path therefore leaves a costly area only when the price is clearly above the length of the way round.
In the tested floors the switch came at entries between 3 and 6.5 where the shortest way round is worth about 2.3.

Over irregular floors, a floor whose material costs `math.huge` stays closed even under a labelled part that does not collide.
A door that a `PassThrough` part encloses only partly stays solid.
Terrain, water and `AgentCanClimb` have no effect on paths.

### Jump links, 2026-12-22

A jumping agent searches the same polygons with jumps added as links between them.
Walking and jumping compete on cost in one search.
These rules are inferred from saved Studio waypoints.

| Link | Reach | Cost per stud |
| --- | --- | --- |
| Hop over a wall | 4 studs | 4 |
| Hop over a gap | 6 studs | 4 |
| Climb onto a top | 2 to 6 studs up | 2.75 |
| Come down from a top | 2 to 6 studs down | 5 |

- A start or finish inside a box, or on top of it, leads to the floor around it by a jump when the box stands on that floor and its top is at most 6 studs up.
  Rook does this only for an agent without `Costs`.
- A climb needs the top to continue on both sides of its lane.
- A part over the top closes a climb unless its underside is at least `AgentHeight` plus 7 studs above the floor the climb starts from.
- An agent can walk off a top 2 studs high where it meets a 64-stud tile seam.
- A part at least 7 studs above the agent's head closes hops over a gap toward lower X or Z when it covers the takeoff cell or the first cell of the gap.
  It never closes a hop over a wall.
- The agent takes off its radius plus half a stud before the link and lands half a stud after it.
  Where the floor ends sooner, the waypoint moves to half the free distance.
- The corner before a jump and the corner after it are both shifted as if the route bent at the takeoff.
- Equal routes are settled by a binary heap like Detour's, with hops linked before climbs.

The saved rows accept a hop cost above 3.75 and below 4.5, a climb cost of 2.75 to 3 and a descent cost above 3.75.
The descent cost of 5 per stud is fitted: 5 to 5.5 hop a 4-stud step 2 studs high inside a 64-stud tile, and 4.75 still climbs over it (`studio-queue-22/lanesweep` and `studio-queue-21/mixed`, 2026-12-23).
It made one path worse: in `edge_wide2high2back` (`studio-queue-22/lanesweep`) Rook now hops a step at a tile edge that Studio climbs.
One provisional row, `post-inside-back`, rejects 4.05, but only through a tie between mirrored lanes.

| Saved Studio set | Paths per side | Matching before | Matching with links |
| --- | --- | --- | --- |
| `jump13` | 196 | 176 | 196 |
| `jump14` | 198 | 171 | 198 |
| `learn4` | 392 | 384 | 392 |

The cover, half distance, corner and tie rules come from one Studio Play session on 2026-12-22 and stay provisional until a second one repeats it.

| `be560-routes/studio1` | Paths | Matching before | Matching with these rules |
| --- | --- | --- | --- |
| Server | 304 | 271 | 304 |
| Client, without `ledge` | 266 | 242 | 266 |

The rules were fitted to these sets, so the matches are not predictions.
`learn4` did not record waypoint actions.
`mesh/jumps.luau`, `mesh/gaps.luau` and `mesh/takeoffs.luau` hold recorded routes for the regression tests.

These choices fit every saved row equally:

- Whether a high part over the takeoff cell alone closes a hop.
  Rook closes it.
- Whether links that end in a polygon are tried before links that start there, as in Detour.
  Rook does not separate them.

The first `CFrame` change of a part always refreshes the mesh around it.
Later changes refresh it once the part has moved at least 0.2 studs since its own last refresh.
The mesh outlives the paths that used it.
In two Studio sessions on both sides, a 0.03125-stud move stayed unseen 1.6 seconds after every path had been destroyed.
Rook keeps the mesh for the session, so the moment Luau collects a path never changes a later route.
That Studio keeps it longer than 1.6 seconds is an Inference.

### Strips beside a tile seam, 2026-12-22

A block 60 studs wide stood 2 studs inside a tile seam on each side, with the start and goal inside it.
In two Studio sessions on both sides, an agent of radius 2 walked the 2-stud strip in 4-stud steps from (130, 160) to (128.232, 191.768) and turned there.
The portals along the strip are narrower than the agent, and one end of each lies on the seam.

Rook therefore lets a seam close a narrow portal only for an agent that cannot jump, or where either polygon is a low area.
A wall at both ends still closes it for every agent.
That the jump setting decides is an Inference.
Exempting the start and goal polygons instead fits the same saved rows.

| Saved Studio set | Differing rows per side before | After |
| --- | --- | --- |
| `pass33/top` | 105 | 0 |
| `pass33/depth` | 105 | 0 |

The rule was fitted to these sets, so the matches are not predictions.
`turned8`, a path for an agent that cannot jump, still differs: Studio crosses a narrow portal there that Rook closes.
`mesh/strips.luau` holds the recorded route for the regression test.

### Low ceilings and agent history, 2026-12-21

Does an earlier path change a later one?
In two Studio Play sessions on both sides, a lintel with 4 studs of clearance and a 3-stud opening admitted agents of height 2, 3 and 4 when it was the first scene.
Heights 4.5, 5 and 6 returned `NoPath`.
After other scenes had computed paths for the default 5-stud agent, all six heights returned `NoPath` at the same lintel.

Rook infers that the mesh remembers the tallest `AgentHeight` that has computed a path.
Floor whose whole-stud clearance is below that height becomes a separate area for each clearance.
Areas split polygons, so an opening on a tile seam can become two portals too narrow for the agent.
Rook keeps the memory for the session, separately for the server and the client; Studio's scope is unmeasured.

These rules are also inferred:

- A portal on a tile seam between areas needs the smaller of 2 studs and twice the radius.
- A seam link between two low polygons that touches no wall needs twice the radius.
- A portal out of the starting polygon stays open when both ends touch the same wall, because it crosses a pocket and not a gap.
- An `AgentHeight` below 1 counts as 1.

The area split and the portal rules were fitted to recorded sets, so those matches are not predictions.
After fitting, the low-ceiling set matches 84 of 90 paths and the blocks set matches 170 of 180.
Two low-ceiling paths that matched before the area split, `doorway2` 3 and `doorway14` 6, no longer match.
`mesh/captures.luau` holds the isolated lintel, two `doors` scenes, six low-ceiling scenes and the pocket scene `turned3`.

The following are unmeasured: whether `CreatePath` alone raises the height, whether a failed, distant or destroyed path does, and how a 1-stud clearance behaves.

### First report of a new obstacle, 2026-12-21

Studio did not report a new wall 0.1 or 0.18 seconds after insertion.
At 0.3 seconds, results varied between scenes and between runs of the same scene.
From 0.45 seconds, most walls were reported, while some on a tile corner stayed unreported until another path was computed.

Rook checks routes with listeners 0.25 seconds after the first change, or when another path is computed after a step has seen the change.
That first check sets the blocked waypoint without firing an event.
The delay is a fixed approximation of a varying one.

The first check skips a wall where a route along X crosses a tile line within 1 stud of a tile corner in Z.
Studio left such walls unreported at 1 stud below, 0.25 studs above and 1 stud above the corner, and reported one 4 studs away.
On the corner itself, two sessions disagreed.
Distances between 1 and 4 studs are unmeasured.

`Spherecast` with a radius below 0 raises `Invalid Radius. Must be greater than or equal to 0, got -1.000000.` (measured 0.751, set `physics`, probe `gaps/shapes`).
`GetPartBoundsInBox` with a size of -2 on every axis finds nothing (measured 0.751, same probe); Rook also finds nothing when only one axis is negative (Inference).
