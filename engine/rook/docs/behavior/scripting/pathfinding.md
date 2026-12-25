# Pathfinding

Checked against Studio 0.751 on 2026-12-25.

## Occlusion after a PassThrough change

Changing `PassThrough` on a modifier a part already has fires `Blocked` when it closes the path and `Unblocked` when it opens it again.
Adding or removing a modifier clears nothing.

Assumption: when another path is computed while one is blocked, the blocked one is checked again and may clear, except after a modifier was added or removed and no part has changed since.
In that case it stays blocked.

## Where CheckOcclusionAsync looks

Studio does not report a wall that only crosses the middle of a segment.
Rook sweeps the whole segment, so it reports such walls.
The rule Studio follows is not known.

A straight path from x = -25 to 25 has waypoints every 4 studs, so numbers 6, 7 and 8 stand at x = -5, -1 and 3.
A wall 0.2 thick was added across it at each x, and `CheckOcclusionAsync` was called from waypoints 1 to 10.

| Wall x | Studio's answers | Rook's answers |
| --- | --- | --- |
| -5 | 6 from 1 to 6, then -1 | 6 from 1 to 6, 7 from 7 |
| -4.5, -4 | 6 from 1 to 5, 7 from 6 | 7 from 1 to 7 |
| -3.5 to -1.5 | -1 | 7 from 1 to 7 |
| -1 | 7 from 1 to 7 | 7 from 1 to 7, 8 from 8 |
| -0.5, 0 | 7 from 1 to 6, 8 from 7 | 8 from 1 to 8 |
| 0.5 to 2.5 | -1 | 8 from 1 to 8 |
| 3 | 8 from 1 to 8 | 8 from 1 to 8, 9 from 9 |

With a door 2 thick at x = 0, the waypoints are the same in both.
Studio answers 7 from 1 to 6 and 8 from 7, and fires `Blocked` with 8 only.
Rook answers 8.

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
