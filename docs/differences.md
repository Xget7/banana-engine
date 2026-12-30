# Known differences from Roblox Studio

Banana Engine plays part of Roblox, and this page names what is known to differ.
Each item carries the ticket that measured it, and [the contribution steps](../CONTRIBUTING.md) show how to reproduce and fix one.

## How the engine is compared

A set is a small world with scripts that run in Studio and in Banana Engine, on the server and on the client.
Every value a script prints is one row, and a row is different when the two values disagree beyond the tolerance of its set.

On 2026-12-28 the whole collection ran on engine commit `28698b62` against saved captures of Studio 0.751.

| Measure | Count |
| --- | --- |
| Sets | 514 |
| Sets with every row equal | 202 |
| Rows | 94,489 |
| Different rows | 17,853 |

The count is not a compatibility percentage.
Sets were written where a difference was suspected, some repeat a world with fixed time steps, and one early difference in a frame by frame trace marks every later row.
Behavior without a set is unverified.

## How much of the API is there

The [inventory of the compiled engine](probe.md#game-script-api-inventory) was compared on 2026-12-29 with the Creator Hub reference of 2026-12-18 (BE-500).
It covers the 5,090 properties, methods, events and callbacks that classes declare, as an ordinary game script reaches them.

| Members | Count |
| --- | --- |
| Usable from a game script | 4,302 |
| Restricted for game scripts | 636 |
| Unavailable to scripts | 98 |
| Raise an error or do nothing | 33 |
| Missing from the member table | 21 |

Of the 33, 29 need Roblox's own servers.
4,286 of the usable members are named in a script recorded in Studio or in a conformance case, and that is an upper limit for the ones whose behavior was compared.
The 16 others are prompts for purchases and avatars, two `RunService` bindings and one method for translated text.
A usable member can still differ from Studio for some inputs, so none of these counts is a compatibility percentage.

## Known differences

Every ticket in this table is closed with the difference in its row.

| Ticket | What differs |
| --- | --- |
| BE-527 | Studio refuses `LogService:GetLogHistoryAsync` in a local session with two clients, and so does the engine. A successful read needs a Team Test with two accounts and has not been checked. |
| [BE-591](https://github.com/Xget7/banana-engine/issues/4) | A path jumps down slopes of 55 and 65 degrees at other places, and its waypoints on a slope can be up to 0.41 studs higher or lower. In a few worlds the route also differs: past a wall, across costly water, at the end of a tunnel, or between two sides of the same length. |
| [BE-594](https://github.com/Xget7/banana-engine/issues/5) | A route that jumps a gap beside a bridge may jump at another place along it, up to 10 studs away, and so change at another `Jump` cost. |
| [BE-607](https://github.com/Xget7/banana-engine/issues/14) | A tower of 20 cubes settles 0.66 studs in a second where Studio's settles 1.12, and a part moved away from its ball socket is pulled back too fast. |
| [BE-608](https://github.com/Xget7/banana-engine/issues/6) | A shape cast can report a different point along a face of a generated union or where two tilted edges cross. |
| [BE-611](https://github.com/Xget7/banana-engine/issues/15) | A `VehicleSeat` car turning on the spot hops less than in Studio and its wheels turn faster, one with a side held still goes 15% faster than in Studio, and one steered for more than half a second can drift onto another path. |
| [BE-614](https://github.com/Xget7/banana-engine/issues/7) | Under `Default` a few irregular meshes are still cut elsewhere, and under `PreciseConvexDecomposition` a mesh of more than 48 pieces is cut into fewer. |
| [BE-626](https://github.com/Xget7/banana-engine/issues/8) | A resting character holds its floor contact where Studio begins it again, and with a `HipHeight` of 2 its feet fire `Touched` on the server. |
| [BE-631](https://github.com/Xget7/banana-engine/issues/12) | A part that swings fast on a line 8 studs long loses 2 degrees more a swing than in Studio, and the default rig keeps Motor6D joints when `AvatarJointUpgrade` is Default. |
| [BE-633](https://github.com/Xget7/banana-engine/issues/16) | An NPC goes to the nearest player up to 0.15 seconds sooner, and a few dense or thrown parts change owner at another moment. A `PivotTo` that ends an NPC's walk fires `MoveToFinished` one step later, and one to exactly the same place does not end it. |
| [BE-646](https://github.com/Xget7/banana-engine/issues/13) | A character thrown upside down gets up sooner than in Studio, and one carrying a heavy crate on its head dips less. One walking into a wall rests 0.01 studs further out, and slides slower along a rough wall met at 52 to 75 degrees from head on. One falling past a ledge it overlaps by 0.02 studs can be pushed 0.08 studs off it. |
| [BE-649](https://github.com/Xget7/banana-engine/issues/9) | Two rows of a track that a client registers for itself read other values on the server. |

## Streaming

With `StreamingEnabled`, terrain is still sent whole.
At a target radius of 200 studs Studio keeps one 64-stud cube less than the engine.
A client's own `RequestStreamAroundAsync` returns only when it has a timeout.
[Instance streaming](../engine/rook/docs/behavior/replication.md#instance-streaming) has the rules.

## Physics

A dropped part, a stack under load and a free spinning part follow Studio closely and not exactly.
[Landing and resting](../engine/rook/docs/behavior/physics/landing.md#open-differences-in-resting-and-bouncing-parts) has the measurements.
Long traces of a tumbling or colliding body drift apart after the first contacts, in Studio between two sessions as well.
Rapier carries [local patches](../web/vendor/rapier3d/VENDORED.md).

## Layered clothing

Clothing around a recentered head cage differs from Studio by at most 0.000122 studs.

## Not included

- Roblox accounts, published places, matchmaking, purchases and moderation need Roblox's own servers.
- Roblox's avatar packages, fonts and default sounds are not in this repository.
- Speech synthesis and speech to text have no offline service.
- A VehicleSeat shows no speed display.
- R15 is the only supported body.

The page of each feature in [the behavior reference](../engine/rook/docs/README.md) states its own limits.
