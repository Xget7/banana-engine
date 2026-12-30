# BasePart:BindToCollisionSummaries

No Studio run was made for this guide on 2026-12-20; the behavior comes from headless Rook tests and the local Creator Hub snapshot.

## Declaration

Creator Hub snapshot 2026-12-18T21:25:37Z declares `BasePart:BindToCollisionSummaries(callback: Function): RBXScriptConnection` in `engine-api/classes/BasePart.md` (SHA-256 `2076baba3fa541ff5c7b83e4b8d14e018f40838c8a16c47f9ca4f1bf76821872`, lines 3785-3857).
It is also declared in the pinned reflection database (`members.json`) with Security None and Basic capability.
The method throws when `callback` is nil or the part is not a descendant of Workspace.
It returns an `RBXScriptConnection`; `Disconnect` ends the subscription, and destroying the part disconnects its subscriptions.
The local Creator Hub Collisions page (snapshot 2026-12-18T21:25:37Z) lists the summary fields and reporting rules.

## Summary fields

Each callback receives an array of tables, at most once per frame after the physics step, with:

| Field | Rook value |
| --- | --- |
| `Time` | Cumulative physics substep time in seconds when the contact was recorded |
| `Part0` | The subscribed part |
| `Part1` | The other part, including Terrain |
| `Point` | Average world point of the active solver contacts in the patch |
| `Normal` | Unit normal pointing away from `Part0` |
| `RelativeVelocity` | Velocity of `Part1` relative to `Part0` at `Point`, from pre-solver body velocities |
| `Area` | Convex hull area of the patch's world contact points, or 0 below three points |

Summary tables are readonly (`set_readonly(true)`).
If both parts of a contact are subscribed, each receives its own summary with itself as `Part0` and the opposite normal.

## Recording and lifecycle

Physics records contacts only while a subscription exists.
Moving bodies' pre-solver velocities are snapshotted before each 240 Hz substep.
After the substep, active solver manifolds touching a subscribed part are recorded.
Terrain contacts are grouped across colliders by part pair and contact normal.
Contacts with `CanCollide = false` (sensor colliders) and pairs whose bodies are all fixed or sleeping are skipped.
The server also reports what a client simulates, as Studio does (set `be105-summaries-owner`).
On a client, pairs another machine simulates are skipped.
Unsubscribing the last connection for a part stops recording for it; disconnecting all subscriptions clears buffered summaries.
Destroying a part makes `Connected` false immediately and drops pending and future deliveries.
Delivery runs on a task loop after the physics step and invokes each active callback on its own Luau thread, so callback errors reach output like event errors.

## Evidence

- Red regression before implementation: `out/relay-coverage/be105-collision-summaries/red.log` shows the two new Lua tests failing with `Part:BindToCollisionSummaries is not implemented in Rook yet`.
- Green regression: `cargo test --locked --offline -j 3 -p rook-lua-space --lib tests::base_part::collision_summaries` is 2 passed.
- Physics-level tests in `rook-physics/src/tests/contacts.rs` cover contact orientation, area, substep summaries, separation control, unsubscribe, `CanCollide = false`, sleeping pairs and Terrain contacts.
- The Lua test covers argument validation, a part outside Workspace, repeated subscriptions, `Disconnect`, `Connected`, immediate disconnect on `Destroy`, readonly summaries, unanchored and welded parts at nonzero coordinates, and contact followed by separation and return.

## Limits and Inference

- No Studio capture was made; error wording for a part outside Workspace, callback timing within the frame, and exact contact patch selection are local choices or Approximation.
- Rapier contact clustering can merge near-normal manifolds of a composite shape into one solver cluster, so a non-convex part may report fewer summaries than one per convex hull pair.
- The contact patch is averaged from active solver contacts; penetration skin and prediction can include contact slightly before or after geometric touch, as with Rook's `Touched`.
- `RelativeVelocity` uses pre-substep velocities at the post-substep contact point, not a second narrow-phase pass before the solver.
- Area is the projected convex hull of contact points, an estimate rather than Studio's exact patch area; points fewer than three report 0.
- Terrain water is a sensor and produces no summaries.
- Callback delivery happens at task resumption, after `PostSimulation` and before `Heartbeat` in the frame order, not inside the simulation stage.
- Contact recording is local to the DataModel's physics world; no replication of summaries exists or is emulated.
