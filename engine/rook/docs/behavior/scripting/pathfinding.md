# Pathfinding

Checked against Studio 0.751 on 2026-12-25.

## Occlusion after a PassThrough change

Changing `PassThrough` on a modifier a part already has fires `Blocked` when it closes the path and `Unblocked` when it opens it again.
Adding or removing a modifier clears nothing.

Assumption: when another path is computed while one is blocked, the blocked one is checked again and may clear, except after a modifier was added or removed and no part has changed since.
In that case it stays blocked.

## Where CheckOcclusionAsync looks

The segment that ends at a waypoint is also occluded by anything in the 1 stud world cell that holds the waypoint.
A walk that starts from a waypoint counts the segment behind it only when something covers the waypoint itself.
`Blocked` does not follow the second rule.

A straight path from x = -25 to 25 has waypoints every 4 studs, so numbers 6, 7 and 8 stand at x = -5, -1 and 3.
A wall 0.2 thick was added across it at each x, and `CheckOcclusionAsync` was called from waypoints 1 to 10.

| Wall x | Studio's answers | Rook's answers |
| --- | --- | --- |
| -5 | 6 from 1 to 6, then -1 | the same |
| -4.5, -4 | 6 from 1 to 5, 7 from 6 | the same |
| -3.5 to -1.5 | -1 | 7 from 1 to 6 |
| -1 | 7 from 1 to 7 | the same |
| -0.5, 0 | 7 from 1 to 6, 8 from 7 | the same |
| 0.5 to 2.5 | -1 | 8 from 1 to 7 |
| 3 | 8 from 1 to 8 | the same |

With a door 2 thick at x = 0, Studio answers 7 from 1 to 6 and 8 from 7, and fires `Blocked` with 8 only.

A walk that starts at a waypoint also counts the next segment when something covers a cell at the waypoint whose centre lies ahead of it.
This was measured with thin posts beside waypoints, walking both ways, in the set `occsolo103`.
A cell behind a waypoint does not count, and a waypoint on a cell border touches the cells on both sides.

Studio does not report the walls in the middle of a segment in this table, and Rook does.
Whether Studio reports such a wall without another computation depends on where the path lies in the world (Studio 0.751, 2026-12-28).
With the same parts it was reported for paths at z = 96, 1248, 1280 and 3232, and not for paths at z = 1600, 2048, 2560, 3072, 3200 and 4224.
The rule behind that is not known, so Rook reports the wall everywhere.
A path with two waypoints computed with an infinite `WaypointSpacing` was never reported at z = 3200, even after another computation.
Waiting 2 seconds before the call does not change the answers.
When 79 walls were added in one step, Studio did report walls 1.25 to 1.75 studs past a waypoint.

## The shape of a walk around costly material

A walk that goes around a material patch turns 0.5 studs further than the agent's radius from each corner of the patch, along the bisector of the turn (sets `terrain-navigation/startpatch`, `raisedpatch`, `buriedpatch` and `snap`).
An end inside a patch leaves from the nearest point of the patch's edge, and the first turn is measured from that point.

At cost 4 Studio gives 4 waypoints to the client and 2 to the server on the core probe's Grass patch, and Rook gives 4 to both.
Studio goes +z at costs 4 and 100, and at infinite cost goes -z for the client and +z for the server.
Rook goes -z in all of them, and no tie is changed to match.

## The height of a waypoint

Beside a patch or a step no more than half a stud high, or a costed patch, a waypoint's height is not the surface under it.
Each corner of the navigation polygon takes the top of the parts that touch it, rounded up to a whole stud, and the waypoint takes the height of the plane between the corners (the same four sets, and `terrain-navigation/core`).
A patch 0.1 thick therefore gives 1 at its edge and less further out.

Triangles merge into a polygon across their shortest shared edge first, and the height inside a polygon is read from the triangles that fan out from its first corner.
The same order decides which way a walk goes around the part turned 15 degrees in `terrain-navigation/core`.

On smooth terrain the polygons come from a second mesh, which Rook builds for a 64 stud tile when a waypoint falls in it:

- Each 1 stud cell takes the top of the terrain that crosses any part of it, rounded up, and at least 1 stud above the bottom rounded down.
  A flat surface at 2 therefore gives 3, and the rim around it gives less.
- A cell counts when its surface has an upward normal of 0.4 or more.
  The values 0.35 and 0.4 fit Studio, and 0.25 and 0.425 do not.
- Two neighbouring cells connect when their tops are at most 1 stud apart, and only cells of one material share a polygon.
- A corner takes the highest of the connected cells around it.
  A corner that touches one cell takes the highest of that cell and its connected neighbours.

With `WaypointSpacing`, the steps are measured in three dimensions, so a climb has more waypoints than its flat length gives.

A model of these rules gives 485 of 486 heights Studio gave on six floors of sets `navheight103` and `pathfinding-terrain`, away from the 128 stud borders of the terrain.
In `pathfinding-terrain` 61 of 107 rows match Studio.
The rows that remain have these measured differences:

- A floor whose edge lies on a multiple of 128 studs has its corner 1 stud further in, at height 1 instead of 0, in Studio.
- On a 30 degree slope Rook is up to 3.2 studs off, on 45 degrees 1 stud, and on top of a 1 stud step 0.5.
- Beside water, and where terrain meets a part, the polygons differ.
- Around a wall, Mud or Sand, and in jumps up steep slopes, Studio walks another way, so its waypoints are not at the same places.
  Studio also bends a walk at the border of Mud that has no cost.

## The radius around a refused material

With no `AgentRadius`, Studio kept the same waypoints around a Wood patch 16 by 24, 1 and 8 tall, as with `AgentRadius` 1, in 10 of 10 paths, and different ones from `AgentRadius` 2.
Rook keeps 1 around a part refused for its material when no radius is given.
Other walls of its grid search, and parts refused by a modifier's label, keep 2, and those were not measured.
A walk around such a part that falls back to Rook's grid search turns at the corners of the area kept clear around it.

## The cost at which a patch of material is left

A patch of grass 0.1 thick lies across a walk of 40 studs, and Studio was asked for paths at Grass costs 2, 3, 4, 6 and up.
Patches 4, 8 and 8 by 32 studs are walked around from cost 6, and a patch 16 by 16 from cost 2, in Studio and in Rook (set `terrain-navigation/costswitch`).

In `terrain-navigation/patchswitch`, twelve patches 2 to 12 wide and 16 or 32 long are left at costs from 4.75 to 34.16.
Rook's cost matches Studio's on nine of them and is 0.06 higher on the other three.
This follows from the shape of the walk around costly material, described below, and needs no separate pricing rule.

The same set asks when a jump over a 4 stud gap replaces a walk over an island 12 or 20 studs to the side.
Studio jumps up to a `Jump` cost of 1.37 and 7.09, and Rook up to less than 1 and 1.74.
The price Studio gives a jump is not known.

## A PassThrough volume above the floor

A wall 2 studs thick stands on a floor, and a volume with `PassThrough` covers it from some height up.
Studio finds a path when the volume starts less than 2 studs above the floor, over a sill of the whole studs below it: none at 0.5, 1 stud at 1 and 1.5.
From 2 studs it answers `NoPath`.
The volume's width, `AgentRadius` 1, 2 or 4 and the side that calls do not change that.
An agent that cannot jump walks over a 1 stud sill, with or without a modifier.

## An end inside a refused patch

A patch of grass 0.1 thick and 16 by 24 lies on a plastic floor, with Grass at an infinite cost.
An end of the path inside the patch moves to the nearest point of the patch's edge, and the path leaves from there.
When the refused top is at most 1 stud above the floor the point stays on the top, 1 stud up, and from 1.5 studs it is on the floor, jumping or not.
An end buried inside a refused block moves the same way.
The depth of the end inside the patch and `AgentRadius` 1, 2 or 4 do not move that point.
Between edges at the same distance, Studio takes -z before -x, then +z, then +x.
Rook does the same.
The positions of the waypoints between the edge and the other end still differ, as they do around any patch.

## The cost at which a link is left

A `PathfindingLink` crosses a wall, and the walk around the wall's end is the other way.
The start and finish are 40 studs apart, and the threshold is the label's cost above which Studio walks around.

| Walk around, studs | Link 8 long | Link 16 long | Link 32 long |
| --- | --- | --- | --- |
| 60.32 | 4.84 | 2.67 | 1.55 |
| 95.02 | 7.22 | 3.85 | 2.10 |
| 132.89 | 16.25 | 8.54 | 4.59 |

No formula fits these within the sampling step.
Tried: cost times the link's length, cost times the walked length, and a fixed cost per link, each against the walk around in studs.
Rook prices a link as its cost times its length, plus the walk to it and from it.

## Ramps made of parts

Upright `WedgePart` ramps are searched when no other route exists, in worlds without terrain or modifiers in the way.
A wedge up to 46 degrees is walked, and an agent that can jump climbs it up to 78 degrees.
The search covers at most 192 studs a side and 64 parts, and it stops early when the start and the finish cannot meet.
On a 6 stud ramp entered from the front, Studio gives 10 waypoints and Rook gives 9 (Studio 0.751.0.7511605, 2026-12-28).
A wall placed on that ramp gives the same waypoint from `CheckOcclusionAsync` in some positions and differs by up to two in others.
A wedge buried under the floor is not a ramp.

## Jumps over terrain

A terrain strip 64 long and 24 wide has a trench filled out with Air across it (Studio 0.751, checked 2026-12-26).
Walking crosses a trench 2 studs wide.
A jumping agent also crosses trenches 4, 6 and 8 wide, and gets `NoPath` at 10, 12 and 16.
It gets `NoPath` across the 4 wide trench under a ceiling 6 studs up, onto refused sand or with `Jump` refused, and up a wall 16 high.

Rook jumps only when it finds no walking route, within the limits it uses between parts.
It crosses 4 and 6 and answers `NoPath` at 8.

On steep wedges Studio stands and lands on faces Rook does not walk, mostly along their rounded sides.
When walking and the other jumps find no route, Rook's jumping agent climbs terrain whose faces are no steeper than 78 degrees, the limit part wedges have, at most 6 studs from one stud cell to the next.
On wedges 8, 16 and 24 high at 55 to 78 degrees, turned both ways, the jumping status matches on 35 of 36 lanes (set `navsteep103`).
On the 10 to 28 high lanes of `be002-steep-heldout` it differs on 6 of 48, all at 71 degrees, where Studio climbs the 10 high slope and refuses the higher ones.
A wall 16 high is still `NoPath`.
The waypoints differ.
