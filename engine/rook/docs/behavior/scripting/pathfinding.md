# Pathfinding

Checked against Studio 0.751 on 2026-12-29.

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
A material named in `Costs` has its own polygons also at cost 1: the finish of a walk over a Grass patch 0.1 thick is then 0.38 up (set `BE-591/core`).

The height inside a polygon is read from the triangles that fan out from its first corner.
Triangles merge into the polygons a walk is searched on in the order they are found, the first pair that fits first.
With the pair that shares the shortest edge first, 17 rows of `BE-594/jumpshift` and 8 of the corners in `terrain-navigation/routes` differ from Studio, against none, and only the walk around the part turned 15 degrees in `terrain-navigation/core` matches better.

On smooth terrain Rook builds a height mesh for each 64 stud tile visited by a waypoint.
The pair with the shortest shared edge merges first on this mesh.

- Rook rounds terrain vertices to tenths of a stud on materials with a random vertex shift, such as Rock.
  On smoother materials it uses a finer grid near cell corners.
  Let dx, dy and dz be the distances to the nearest whole stud on each axis.
  If dy + max(dx, dz) is at most half a stud, round Y to eighths and snap X and Z to a cell boundary only within 0.05 stud.
  Elsewhere keep tenths.
  This is an approximation inferred from waypoint heights.
  Rounding every vertex to sixteenths lost 13 of 72 matching heights on a gentle slope.
- Each 1 stud cell takes the top of the terrain that crosses any part of it, rounded up, and at least 1 stud above the bottom rounded down.
  A flat surface at 2 therefore gives 3, and the rim around it gives less.
- A cell counts when its surface has an upward normal of 0.4 or more.
  The values 0.35 and 0.4 fit Studio, and 0.25 and 0.425 do not.
- Two neighbouring cells connect when their tops are at most 1 stud apart, and only cells of one material share a polygon.
- A corner takes the highest of the connected cells around it.
  A corner that touches one cell takes the highest of that cell and its connected neighbours.

Where a river and its bed overlap, the higher rounded surface determines the material.
Water wins a tie.
The comparison uses the surface height before thickening thin spans to one stud.
On the river in `BE-591/pathfinding-terrain` that puts the waypoint in the water at 1 and the one on the far bank at 0.35.

A part beside terrain contributes its top and material to the same contours.
When the part supports the waypoint, the waypoint keeps the height of the part.
At a seam where the two heights are equally close to the supporting surface within 0.01 stud, Rook prefers the higher one.
For `WaypointSpacing`, check the horizontal distance remaining to the next turn or endpoint.
When it exceeds the spacing, advance one spacing along the three-dimensional segment, sample the new surface height and repeat.
A climb can therefore have more points than its horizontal length suggests.
A point on a cell edge can continue along either walkable cell.

## Heights on inclines

The edge cells beside a steady climb can reach a higher level on only a fraction of the cell.
On the 45 degree wedge, rounding those fragments up kept the path climbing well onto the flat top.
Rook looks for a run of four consecutive one-stud rises in four horizontal studs along X or Z.
For each cell in the run or touching it, even diagonally, lower its top by one stud if all three conditions hold.

- Every face reaching the highest level is steeper than 45 degrees.
- Those faces cover less than three quarters of a square stud in horizontal projection.
- They reach at most halfway up the last stud.

Apply the correction once, on the height mesh.
Applying it to individual steep faces without the neighbouring run made the 30 degree wedge and shallow steps worse.
The two wedges rise 16 studs over runs of 16 and 28 studs in `BE-591/pathfinding-terrain`.
For these and the runs of 12 and 8, Studio and Rook agreed on all 864 sampled voxel occupancies rounded to bytes.

A separate check used 25 parallel walks at one-stud spacing on each wedge with jumping off.
At each Studio waypoint, interpolate Rook's height between the path samples nearest its X position.
The mean absolute height error fell from 1.61 to 0.25 stud over 1,585 samples on the 30 degree wedge and from 0.49 to 0.39 over 1,634 on the 45 degree wedge.
This measures height only.
The two paths can still take different turns and have different numbers of waypoints.

## Raised floors inside one tile

In `BE-591/rimrise`, walk along X on an isolated 40 by 24 Grass floor with both ends one stud inside its edges.
The probe takes seven walks at each of three heights, one, two and three studs above a voxel boundary.
The outer walks retain their endpoints even where the surface turns down at a corner.
On the three-stud rise the straight walk along the positive Z edge continues through a polygon boundary without restarting the spacing.

Rook fits planes to a flat, single-material interior with an exposed rim, wholly inside one tile.
The floor must have no parts across it and no missing interior support.
A corner can use a steeper supporting face after the usual headroom and material checks.
The following construction is inferred from Studio 0.751.0.7511605 on this floor and on 32 by 24, 48 by 32 and 40 by 16 floors.

- With two studs of fill, the two corners at minimum X slope down one stud over a triangle with legs of three studs.
- With three, all four slope down.
  The leg on each axis reaches two studs inward from its minimum or three from its maximum.
- With one, the level changes across the interior.
  The diagonal runs from the minimum X edge four studs short of maximum Z to the maximum X edge four studs past minimum Z.
  The plane on its positive Z side rises one stud toward the line two studs inside the far edge.
  Along the minimum Z edge, the two peaks are one stud inside the edge, one stud from the left end and two from the right.

On the one-stud rise at Z = 11, the last two points at spacing 2 have (X, Y) of (18.06, 2.88) and (19, 1).
The distance between them exceeds 2 in three dimensions.
A further step there would incorrectly add (18.95, 1.09).
On the opposite edge the last two X positions are 18.95 and 19.
A fixed minimum distance between waypoints would discard a real point.

A separate Studio check varied direction, spacing and endpoint offsets on 40 by 24, 24 by 40 and 32 by 32 floors.
It recorded the count and the first, middle and last four waypoints to four decimal places.
Those readings went from 0 to 74 matches in 88 walks.
The remaining differences include reverse walks where Studio also turns sideways at the rim.

## One-stud steps at tile edges

In `BE-591/pathfinding-terrain`, a Grass floor 64 by 24 with its top centred at (656, 200, 496) has a one-stud step covering the positive X half.
Walk between X = −24 and X = 24 along the centre, starting and ending 3 studs above each level.
With infinite spacing Studio gives endpoint heights of 0.07 and 2.77 relative to the floor, in both directions and with either value of `AgentCanJump`.
Taking the highest point of every clipped triangle put the second endpoint at 2.27 in Rook.

Rook infers which parts of the rim join the lower contour before building the height polygons.
The search mesh keeps its original heights.

- In the one-stud border of a tile, find a cell one stud above a four-stud voxel boundary beside a floor cell at that boundary on the same side.
- Follow cells at the higher level, including diagonal neighbours.
  Only adjust a group that meets a single side of the tile border.
- Lower a cell in the group by one stud if the faces that reached its top cover less than one square stud in horizontal projection and none is walkable.
  A face with an upward normal component of at least 0.64 counts as walkable.

Following every connected rim into the interior also changed heights on isolated platforms.
Requiring the lower floor to meet the same tile edge leaves those platforms alone.

For a separate check, Studio 0.751.0.7511605 walked seven lines across each of 26 one-stud steps, varying the floor size, the position of the riser and the offset within the tile.
With one-stud spacing and jumping off, the number of endpoints matching to three decimals rose from 128 to 198 out of 364.
Every previously matching endpoint still matched.
The mean absolute height error at the endpoints fell from 0.270 to 0.180 stud.
On three layouts that reached or crossed a second tile edge, the mean error rose by up to 0.017 stud.
All 182 paths still had at least one differing waypoint.

## The outer Z edge

A terrain chunk spans 128 studs and contains two navigation tiles along each horizontal axis.
At the lowest occupied chunk boundary along Z, the first tile has a different height mesh.
To reproduce this in Studio 0.751.0.7511605, fill a Grass block 64 by 8 by 32 with its top centre at (400, 200, 400).
With jumping off and infinite spacing, walk from (−24, 3, −6) to (24, 3, 6) relative to that centre.
The endpoint heights are 1 and 0.3268.
Repeat with a second block centred 1,024 studs farther along Z and the second pair is 0.8345 and 0.3125.
Build the farther block first and query it before adding the nearer one, and it too gives 1 and 0.3268.
Adding the nearer block kept the already queried path at those heights in Studio.
The first pair held at nine X positions and fifteen elevations in separate sweeps.

Rook uses the minimum Z of the occupied chunks across the whole terrain when building the height mesh.
At that edge it drops the overhang outside the first row.
Within each four-stud voxel along the row it leaves out the lower lip where a neighbouring surface is one stud higher.
This is an approximation inferred from the waypoint planes.
It matches the recorded walks on the 64 by 32 floor, including the spaced walk along its centre.
The comparison uses the current terrain bounds, so a distant edit that changes those bounds can rebuild an earlier tile in Rook.
The planes at interior chunk boundaries and on partly filled edges still differ.

## Materials on a level surface

The material on a path can change within a four-stud terrain voxel.
In Studio, the centre line through a patch of Sand or Mud from −8 to 8 along X and −12 to 12 along Z on Grass enters the patch at X = −4 and leaves at X = 8.
The two ends of the patch along Z have triangular edges.
Swapping the inner and outer materials changes which side owns the boundary.
In Studio 0.751.0.7511605, walks from X = −24, Z = 0 ended at the centres of 1,120 one-stud cells across these two patches.
Another 840 walks used seven other pairs drawn from Grass, Mud, Sand, Concrete and Snow.
Rook matches the final labels of all 1,960 walks.
At three decimal places 31 final heights differ by up to 0.093 stud.

Rook uses the following rule on level ground.

- At a corner of the four-stud square, use the most frequent material among the four touching cells.
  Break a tie by the lower terrain material index.
- Number the columns and rows of the square from 0 to 3 along increasing X and Z.
  Normally, the triangle where the column is smaller than the row takes the material at the low-X, high-Z corner.
  The rest takes the low-X, low-Z corner.
- When the low-X, low-Z and high-X, high-Z corners differ and the other two agree, use the other diagonal.
  Where the column and row sum to at least 3, use the high-X, high-Z corner.
  Elsewhere use the high-X, low-Z corner.

For a walk across these boundaries, the route search uses the contours of the surface and keeps separate polygons even at equal cost.
As for parts, the first pair that fits merges first for the search.
The height mesh still uses the shortest shared edge.
A turn keeps the label of the polygon entered before the agent radius displaces the waypoint.
A finish inside a refused material projects onto the nearest allowed polygon, which puts it at −4 on the centre line of either patch.
The simplified outline of a patch can cut across the edge of a cell.
Rook uses the polygons for material restrictions and checks the cells for gaps in the floor.

On tiles with a level material boundary, the outside edge of the floor can affect which side of the patch a walk takes.
When all materials in the tile and its one-stud border are traversable, the search includes faces whose upward normal exceeds 0.2, the foothold threshold.
The height calculation and the search beside a forbidden material keep the 0.4 threshold.
Including footholds in the latter search lost the infinite-cost Mud route.
The choice of threshold is inferred from routes, and the walk still needs physical support for each leg.

For the 16 by 24 patch on a 64 by 64 floor, Studio 0.751.0.7511605 gave the same routes for Sand and Mud when each was tested at both positions.
The positions differ in the location of the tile boundary.
With the floor centre 16 studs past the X tile edge and 48 past the Z edge, cost 4 takes the positive Z side and cost 16 takes the negative Z side.
In a sweep in increments of 0.25 from cost 5, the first negative Z route was at 6.5 in Studio and 5.5 in Rook.
With the centre 16 studs past both tile edges it was at 12 in Studio and 9.75 in Rook.
Across 372 paths with both materials at both positions and another 274 with closer cost intervals, the foothold rule reduced the number of different paths from 127 to 65.
Every previously matching path still matched.

## Remaining differences on smooth terrain

In `BE-591/pathfinding-terrain` 87 of 107 rows match Studio.

- Comparing the 14 spaced waypoints in order, the largest height differences fell from 3.47 to 0.41 stud on the 30 degree slope and from 0.99 to 0.19 on the 45 degree slope.
  Both engines now reach height 16 at X = 10.29 on the latter.
- All 21 walks of `BE-591/rimrise` match.
  Walks closer than one stud to the exposed edge, reverse walks along the edge and fractional fills can still differ.
  Vertical rays over 40 by 24 Grass floors raised by 0 through 4 studs gave the same 920 hits out of 1,200 in both engines.
  All hit heights agreed within 0.0001 stud at four decimal places, but some normals differed.
- Changing the small region limit from 20 to 50 matches 32 more heights on the first floor and loses 20 on a 45 degree slope.
  Changing the rounding or the diagonal of every terrain quad also loses matches.
  Sampling 1 to 8 points along each side of a cell instead of clipping the triangles gives no more matching heights on 12 floors.
- Around the wall Studio gives six waypoints and Rook gives four.
  Across water at cost 20 Studio goes to the edge of the river and Rook goes straight.
  Including the height of each portal in the material cost calculation did not resolve the different switching costs.
- The 55 degree climb jumps near the centre in Studio and near the edge in Rook.
  At 65 degrees Studio gives six waypoints and Rook gives nine.
- The low agent gets a straight path through the 8 stud tunnel in both engines.
  The final height is 1.15 in Studio and 0.96 in Rook.
  The ray readings on both tunnel roofs and the occlusion results after terrain edits also differ.

## The radius around a refused material

With no `AgentRadius`, Studio kept the same waypoints around a Wood patch 16 by 24, 1 and 8 tall, as with `AgentRadius` 1, in 10 of 10 paths, and different ones from `AgentRadius` 2.
Rook keeps 1 around a part refused for its material when no radius is given.
Other walls of its grid search, and parts refused by a modifier's label, keep 2, and those were not measured.
A walk around such a part that falls back to Rook's grid search turns at the corners of the area kept clear around it.

## The cost at which a patch of material is left

A patch of grass 0.1 thick lies across a walk of 40 studs, and Studio was asked for paths at Grass costs 2, 3, 4, 6 and up.
Patches 4, 8 and 8 by 32 studs are walked around from cost 6, and a patch 16 by 16 from cost 2, in Studio and in Rook (set `terrain-navigation/costswitch`).

In `terrain-navigation/patchswitch`, twelve patches 2 to 12 wide and 16 or 32 long are left at costs from 4.75 to 34.16, and Rook leaves all twelve at the same costs.
A patch needs no price of its own: the search adds up straight pieces between the middles of the edges the walk crosses, each times the cost of the polygon it lies in.
Those pieces are measured in three dimensions, with the raised corners described above, which makes a walk over a patch 0.1 thick slightly longer than its flat length.

`Jump` costs 4 when an agent gives it no cost, and a cost the agent gives replaces that 4 instead of multiplying it.
The same set asks when a jump over a 4 stud gap replaces a walk over an island 12 or 20 studs to the side.
Studio jumps up to a `Jump` cost of 1.37 and 7.09, and Rook up to the same costs.
In `parity/BE-594/jumpplaces`, 21 gaps are asked at ten `Jump` costs from 0.5 to 11 where the path jumps (Studio 0.751, 2026-12-29).
`jumpswitches` asks the same gaps for the cost at which each stops jumping, and `jumpshift` asks 20 more with the gap elsewhere in its tile.
Rook matches 19 of the 21 gaps in place and in cost, and all 20 of `jumpshift`.
Gaps `out 4 8` and `gap 5 16` still jump elsewhere, and the reason is not known.

Climbing and dropping keep their price relative to a jump over a gap, and with a `Jump` cost that was not measured.

## A PassThrough volume above the floor

A wall 2 studs thick stands on a floor, and a volume with `PassThrough` covers it from some height up.
Studio finds a path when the volume starts less than 2 studs above the floor, over a sill of the whole studs below it: none at 0.5, 1 stud at 1 and 1.5.
From 2 studs it answers `NoPath`.
The volume's width, `AgentRadius` 1, 2 or 4 and the side that calls do not change that.
An agent that cannot jump walks over a 1 stud sill, with or without a modifier.

The navigation polygons end at the outline of the volume, also where the sill crosses the whole floor.
A waypoint beside the sill is therefore 1 stud up, and beside a plain 1 stud step across the floor it is on the floor (set `BE-591/sill`, Studio 0.751).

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

A `PathfindingLink` is one more connection in the search over the navigation polygons, not a price compared with the length of the walk.

- The search goes from the start to the middle of each edge it crosses, and from the last one to the finish.
  Each piece costs its length times the cost of the polygon it lies in.
- A link connects the polygon under one end to the polygon under the other, and costs the distance between its ends times the cost of its label.
- A polygon keeps the point where the search first reached it, also when a cheaper way in is found later.
  A link reached first therefore moves the point to which the walk around is measured, and a formula over the lengths of the two routes cannot give the cost.
- The search ends at the polygon of the finish, so a link inside the last polygon is never taken, however cheap.
- An end on the border of two 64 stud tiles belongs to the tile on its positive side.

The same wall and link can therefore give another cost at another place in the world, where the tile borders cut the floor into other polygons.

This gives all 48 costs of set `linkcurve-nav103` to the 3 decimals it was measured with, at three places in the world, for links 8 and 16 long and walls that end up to 44 studs further.
It also gives every row of `terrain-navigation/linkcost`, with links 8, 16 and 32 long.

| Wall ends at | Link 8 long | Link 16 long |
| --- | --- | --- |
| 28 | 11.195 | 5.945 |
| 32, a tile border | 15.387 | 8.193 |
| 36 | 17.271 | 9.135 |

Set `linkwhole-nav103` seems to show a link from the start to the finish that is left at a cost of 0.05 whatever the walk around.
It shows nothing about the cost: it looks for a `Custom` waypoint, and a path that starts on a link has none.

The first turn after a link is measured from where the link was entered, not from where it ends, so the waypoint beside that corner can lie on its other side (set `terrain-navigation/linkends`).

Rook uses this search when the start, the finish and the links lie on one level of parts and there is nothing to jump over or climb for that agent.
Elsewhere it still prices a link as its cost times its length, plus the walk to it and from it.
Links between levels, over terrain and beside jumps were not measured.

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
