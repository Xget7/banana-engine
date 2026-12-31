# M21 Performance and scale

1. A benchmark set: the archive's largest and heaviest places, timed in
   CI with `rook-player --bench`.
2. Level of detail and culling for huge part counts.
   - Evidence (2026-10-27, dev build, a 103k-instance place with 85,674
     parts and terrain in 10,975 meshes, holding still): the main pass
     draws 9.4M triangles in 5,445 draws, everything inside the view at
     full detail, terrain included. Mesh files now draw their own lower
     levels where Studio does ([file meshes](../behavior/meshes/file-meshes.md#levels-of-detail),
     2026-10-27), but that place's 136 mesh files are versions 1.00 to
     2.00 with one level each: its triangles are terrain and unions.
     Culling tests every run of 16 instances in the place against the
     view each frame (1.2 to 1.3 ms of CPU recording), with no hierarchy.
     Particles step every emitter each frame, seen or not (small there).
     What scales with what changes instead, and is fine: scene updates
     (858 parts moving each frame, 2.4 ms with the particles' step), the
     light voxels ([local lights](../behavior/lighting/local-lights.md#how-rook-does-it)),
     world GUI binding ([world GUI](../behavior/gui/world.md#drawing)).
   - Before building any: what Studio draws far away (view distance by
     graphics quality, small parts culled at a distance), measured in
     Studio. `RenderFidelity` is measured (file
     meshes, above); the levels Roblox makes for old MeshPart meshes
     aren't fetched yet.
   - Terrain (built 2026-10-27): far terrain is drawn from coarser voxels
     in rings around the camera, as Studio does, and crossing a ring
     meshes only the chunks whose level changed, off the frame; the same
     place draws 4.3M triangles in 782 draws holding still
     ([terrain level of detail](../behavior/terrain/detail.md)). Left:
     how far Studio's rings reach at lower graphics quality.
3. StreamingEnabled as Roblox does it, server and client.
4. Script performance where the corpus run shows it matters.

## Multiplayer stress tests

The native stress runner requires the opt-in `multi-client-testing` feature.
The normal player and editor builds exclude shared property storage, journal resizing and incremental delivery to local test clients.
No player setting enables the test mode.
Run the native examples from `engine/rook` on a machine with a graphics adapter.

```sh
cargo run --release -p rook-client --features multi-client-testing --example fleet -- shared 16
cargo run --release -p rook-client --features multi-client-testing --example fleet -- independent 16
cargo run --release -p rook-client --features multi-client-testing --example fleet -- independent 64 --views=49,1,17,33
```

The [fleet example](../../crates/rook-client/examples/fleet/main.rs) keeps 64 client worlds active by default.
In `shared`, 64 players fire at one another across one server.
In `independent`, each player has a separate server with 63 automated ships.
Ships replace humanoid avatars in both runs.
The test checks each player's private property write, server reply, damage on every ship and changing pixels from every camera.
It exits unsuccessfully on a failed check.
An optional folder after the frame count names an existing directory for one PNG per client.
Only `independent` accepts a single final `--views=...` argument after the frame count or folder.
Use unique decimal captain IDs from 1 through 64 without signs, leading zeros or spaces.
The last command runs four separate 64-ship battles and prints `view_ids=1,17,33,49`.
For an isolated comparison run it again with `--views=49`.
Only that server and client start.
Captain 49 keeps the same bots, input settings, camera, resolution and capture name (`tablet-49.png`).
The renderer saves each PNG before reading the next view.
Use a separate capture run because encoding images changes CPU and wall time.

Consecutive blocks of 16 IDs use the following profiles in order.

| Profile | Logical viewport | Render target | Input |
| --- | --- | --- | --- |
| Desktop | 1920 x 1080 | 1920 x 1080 | Mouse and keyboard |
| Controller | 1920 x 1080 | 1920 x 1080 | Gamepad connected |
| Phone | 844 x 390 | 2532 x 1170 | Touch enabled |
| Tablet | 1024 x 768 | 2048 x 1536 | Touch enabled |

The rendering thread starts the GPU while the main thread creates the sessions.
The main thread keeps each Luau VM and its scene cache.
For each group it hands the renderer the selected scenes, their changes and the simulation time.
The handoff waits until the renderer takes the group, so the simulation can prepare one more group while the GPU draws.
Each scene returns to its own cache in camera order.
Before starting the next round, the simulation waits for all active scenes to return.
If the final group has more than eight cameras, the renderer waits until all but eight have finished on the GPU before returning the final scene.
Each independent server steps once before its view.
The shared server steps once before the first group.
The test checks that all active simulation clocks agree in every round.

Startup runs through the last view's first frame.
The test finishes pending uploads before each readback so a lone camera sees the same sky as a full run.
It reads back the first two rounds and finishes pixel checks before timed steps start.
One GPU draws every active camera in sequence per round, reuses one full-resolution target per profile and finishes each group before taking another.
Each round advances the fixed simulation clock by one step even if drawing takes longer.

FPS per view counts completed rounds per wall second.
Total FPS multiplies that rate by the active camera count.
Round p50, p95, p99 and maximum measure intervals between completions, including the initial step and final GPU wait in the run.
Latency p95 measures from starting the simulation round through completing its last camera.
Overlapping rounds can increase latency even as throughput rises.
Simulation, scene extraction, command recording and time blocked on the GPU are wall times per round and can overlap.
The GPU wait excludes work the GPU finished before the wait.
Only active profiles are reported.
Mean draw time per selected camera in each profile covers applying its scenes, drawing and waiting for the GPU, excluding simulation and extraction.
The main pass counts report triangles and draw calls across measured frames.
The results describe the host running Banana Engine.
Physical device performance and Roblox runtime performance require separate measurements.

On Linux, run the built executable under `/usr/bin/time -v` for process CPU time and maximum resident memory.
Measure the same binary profile, workload and screen count on both revisions.
For a separate test of 64 default avatars with client and server scripts, use this command.

```sh
cargo test --release -p rook-engine --features multi-client-testing --lib sixty_four_clients_finish_one_round -- --ignored
```
