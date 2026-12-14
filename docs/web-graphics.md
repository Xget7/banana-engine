# Web graphics collaboration

The [web lab](../web) and [Clearview player](../player) use the Rook engine in this repository.
The standalone Rust kernel has separate entry points.

Use the [shared agreement and handoff log](../web/GRAPHICS.md) before editing.
Keep ownership, changes to interfaces, test evidence and build coordination there so the two threads have one source of truth.

From that agreement's directory, run `./graphics-check.sh` for an isolated release build and particle batching checks.
Run `node checks/graphics/vfx.mjs` to check the installed renderer with an ephemeral local place.
The latter uses the web lab's Chrome test runner and prints the capture directory.

## How the browser renders a place

- **Mesh detail.**
  The renderer measures distance to the part's bounding box and accounts for camera zoom.
  At a 70° vertical field of view, the next levels start at 250, 500, 2,000 and 3,000 studs.
  Moving back in requires crossing a 5% margin to avoid flicker.
  Automatic uses the mesh's high-quality levels, Performance can use all available levels up to the four transitions, and Precise holds full detail.
  For eligible single-level files the worker uses [meshoptimizer](https://github.com/zeux/meshoptimizer/tree/v1.3) to target half, quarter and eighth triangle counts.
  It respects an error limit, locks open edges and considers normals and UVs.
  Only the render packet changes.
  The worker budgets 60,000 input indices per packet and keeps original detail when a mesh is skipped.
- **Frame timing.**
  On the web, sustained slow frames in geometry-heavy views can move transitions closer to the camera.
  The distance multiplier goes from 1 to 0.85 to 0.70.
  A window of 15 geometry-heavy frames averaging over 33 ms can trigger a step early.
  A stall of 200 ms or longer supplies no useful timing sample and preserves the selected level.
  Three healthy 60-frame windows restore one step.
  Precise objects stay full detail.
- **Terrain and visibility.**
  Terrain uses coarser chunks in rings around the camera.
  The renderer tests bounds for whole batches and groups of 16 instances against the camera and sunlight separately.
  An object behind the camera can still cast a visible shadow.
- **Textures and effects.**
  Visible textures grow according to their projected size.
  The current streamer retains the larger levels.
  Particle emission falls off between 150 and 1,000 studs.
  The renderer prioritizes nearby emitters within a 16,000-particle draw budget.
  It can combine additive particles that use the same image between translucent layers.
- **Lighting.**
  Places that enable quality shadows can vary the shadow filter through ShadowSoftness.
  Voxel shadows use a separate path.
  The filter approximates the authored setting without changing the lighting mode.

## Interactive rendering

The local Banana player can enter a partially loaded world on a presented frame after 440 successful content jobs.
This threshold is half the 881 loaded in the reported example, rounded down.
It does not estimate the final number of requests or certify that a particular mesh has arrived.
The progress bar reports resolved jobs as a share of known requests, capped at 99% until settlement.
Requests can arrive during play and move the percentage back.
The normal settlement check still requires 30 quiet simulation steps and a later submitted frame.
Failed or cancelled work retains its warning.

The simulation owns time, input and scene changes.
The page applies every ordered delta, including camera updates, while the GPU processes up to two presented frames.
A queue completion callback frees a slot without a blocking readback.
Only the next fresh packet is drawn when a slot is available.
F2 accumulates the simulation work between submissions and counts only submitted frames for FPS.
The live probe measures callback delay, which includes browser scheduling and cannot establish physical input-to-display latency.

A sharp HUD beside a jagged world can come from independent render targets.
At a 1280 by 813 canvas the old governor reached 640 by 407 with four samples per pixel.
[Normal play](http://127.0.0.1:4173/?play) keeps the existing dynamic resolution governor.
[Sharp mode](http://127.0.0.1:4173/?play&sharp) clamps the scene scale to at least `min(1, 1.25 / displayDensity)`, using the actual canvas-to-CSS height ratio after resize.
This spends additional GPU time on dense views.
The GUI, shadow settings, sampling request and authored mesh fidelity stay independent.

## Testing on another GPU

Start the local player with `sh player/start-city.sh` from the repository root.
Open [the gameplay benchmark](http://127.0.0.1:4173/?play&benchmark) on the test machine.
On a managed test deployment, append `&benchmark` to its existing `?play` URL.
Keep private world files, capture packets and developer servers off the public internet.

1. Use the same world, browser version, window size, zoom and power mode for each pair.
   Leave the camera at spawn for a stationary run.
   Record a moving run separately if the problem occurs during movement.
2. After initial loading settles, the meter warms up for two seconds and measures fifteen seconds of gameplay.
   Hiding the tab or changing the canvas size restarts the sample.
3. Select **Save report** and review the JSON before sharing it.
   The player downloads the file locally and suppresses periodic performance posts in this mode.
   Ordinary game requests continue.
   The report excludes the page URL, player details, raw adapter description and world content.
4. Include the build label, OS, browser version, GPU model and whether you moved when sending a report.
   The browser's initial WebGPU adapter query can return an empty vendor or architecture, and a laptop can have multiple adapters.
   Keep fallback adapters separate.
   Repeat both builds in reverse order.

Use an Intel integrated GPU, an AMD integrated or discrete GPU, an NVIDIA discrete GPU and Apple silicon as separate test groups.
On Windows, use the same authorized test URL in a WebGPU-capable build of Chrome or Edge.
Run each browser separately and record which GPU the browser actually used if the machine has both integrated and discrete graphics.
Keep each browser and GPU pairing in its own group.
The shell commands below are for the build machine.
Testers with an existing test URL only need the browser.
Compare frame gaps and simulation rate within each machine.
FPS counts submitted frames.
The final GPU timer and resolution are snapshots.
Check the canvas, scene size, render scale, LOD, sample count and asset failures before interpreting differences.
The `sharp` flag records the requested quality mode.
The `mapless` value identifies a control build (0), experimental shader build (1) or older unlabelled build (null).
A field report can identify slow cases.
Only the [fixed replay comparison](web-render-loop.md) checks identical camera motion and pixels.

For a local A/B run, build into empty directories and start one build at a time.
The live player keeps its existing renderer when `DRAW` is unset.

```sh
bash web/graphics-check.sh ../out/banana/control
MAPLESS=1 bash web/graphics-check.sh ../out/banana/candidate
DRAW="$PWD/out/banana/control" sh player/start-city.sh
# Stop the first player before starting the second on the same port.
DRAW="$PWD/out/banana/candidate" sh player/start-city.sh
```

## Visibility experiment

[Hierarchical Z-Buffer Visibility](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/greene93.pdf) combines object and image space rejection.
The [SIGGRAPH GPU-driven pipelines presentation](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf#page=20) motivates rejecting instances before expanding draw lists.
[GPU Gems 2, chapter 6](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful) describes the cost of synchronously waiting on visibility queries.

This prototype reuses Rook's bounding hierarchy and uses one CPU coverage grid, rebuilt from the current view.
It has no GPU query dependency or previous-frame visibility cache.
In worlds above 10,000 entries, inset rectangles from opaque blocks write the farthest blocker depth only into completely covered cells.
A mesh with at least 256 triangles can be skipped if its expanded box lies behind every touched cell.
Unknown coverage keeps the draw.
The sun uses its own frustum without camera occlusion.
The filter preserves contiguous source ranges and never reorders transparent draws across world GUI.
On-top geometry and highlight masks bypass it.

The feature stays off in the normal build.
Use fresh labels and a quiet host with the [offline replay fixtures](web-render-loop.md) from the repository root.

```sh
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/base-new
VISIBILITY=1 REPLAY=1 bash web/graphics-check.sh ../out/render-lab/visibility-new
VISIBILITY=1 REJECT_EARLY=1 node web/render-lab/bench.mjs clearview visibility-report base-new visibility-new
```

The report separates the number of removed triangles from equality of camera, scene, settings and exact RGBA at frames 0, 35 and 71.
This diagnostic cannot approve a build or relax the ordinary comparison.
See [the measured limitations](web-render-diagnostics.md#banana-interactive-player).

## Reproduce the measurements

Run these commands from the directory containing the shared agreement.

| Command | What it verifies |
| --- | --- |
| `node checks/graphics/lod.mjs` | Checks authored levels and a generated grid with 1,152, 576 and 288 triangles at increasing distances. Precise keeps all 1,152. |
| `node checks/graphics/avatar.mjs` | An R6 package replaces its block and both extremes of shadow softness reach the renderer. |
| `node checks/graphics/vfx.mjs` | Two textures share two additive draws with a beam and bloom in the scene. |
| `node checks/graphics/clearview.mjs /path/to/Clearview.rbxl` | Measures 1,800 simulation steps from a fixed aerial camera in a temporary player and saves a PNG. The map has no SpawnLocation. |
| `node checks/graphics/report.mjs /path/to/place.rbxl` | Measures a local place over 600 simulation steps. Omit the path for the lab fixture. |

The report's last frame counts submitted instance slots, including unused slots within a draw. `lodSavedTriangles` compares those main-pass slots with the same slots at full detail.
It excludes off-camera geometry skipped by culling and savings from terrain ring selection.
The page draw time measures CPU work through submission.
It does not measure GPU execution.

See [Studio model imports](studio-models.md) for file loading, compatibility diagnostics and tests.

## Clearview player on port 4173

The [Clearview add-on](http://127.0.0.1:4173/?play) uses the installed Backpack CoreScript for slots, selection and numeric input.
Press E by the blue beacon to pick it up.
The Models menu contains the gear-as-light importer.

The [reference image](references/lemonade-planner.png) informed the Banana editor panel.
Its two local worker characters, Pip and Bubbles, can build street lights, trees, benches and paths.
Try “Build a tree and a bench” when both are free.
Review a finished job to accept, edit or remove it.
These commands run through a local task parser.
Construction changes last for the current session.

[CITY-001](tickets/CITY-001.md) gives builders Pip and Reef and architect Alma local Player characters.
LoadCharacter selects the rig from the place and available packages.
Motor6Ds carry the poses and Welds attach the outfits.
Humanoids steer toward waypoints, equip Tools and recover their jobs after respawn.
Each bot runs in the local simulation.
The [optional AI planner](tickets/CITY-002.md) can issue orders without creating network accounts.

Hover a working builder or click their badge to inspect a task.
The client projects the character’s head into the editor so the text stays sharp as the camera moves.
The builder or architect presents a 3D miniature when work is ready.
Select it to test, edit or accept the build.
Open the title to inspect steps or reject the build.
An offscreen owner keeps the review until the camera returns.
Click the builder to pin it, then use Escape or click empty ground to dismiss it.
Accepted jobs remain available in Builds.

Point (Q) selects one flat surface.
Many (M) selects two sites at least eight studs apart.
Click them in assignment order, then enter one recipe to repeat or two joined by “and”.
Both builders must be free for Many.
Clear or Escape discards the selection.
The cyan outlines follow the actual recipe geometry.
TweenService fades in the plan in layers, then settles each new solid piece into place.
The active edge pulses and builders lower their tools on pause or present the work at review.
Run `node tests/placement.mjs` for the full-screen loader, picking and batch construction.

Drag the command bar by its logo.
It stays in place through immersive mode and recenters on reload.
Double-click the logo to reset, or focus it and use the arrow keys and Home.
F8 hides the editor and crew badges while gameplay and construction continue.
Press Escape or F8 to restore them.

In the [player directory](../player), run `node tests/crew.mjs` to exercise worker actions in Clearview.
Run `node tests/planner.mjs` for character bindings, states and effects and `node tests/composer.mjs` for dragging, centering, resetting and immersive mode.

### Startup

The simulation loads alongside WebGPU initialization.
The server bundles frequently read package files at startup and serves other files on demand.
Restart the local server if you change installed packages.

Normal play shows a full-window loading screen until the first interactive frame.
Only an explicit opening benchmark requests the compressed first-frame Rook render packet.
Custom player names and alternate place IDs skip the preview.

Use `sh bake-opening.sh` to generate a local opening for a changed Clearview build, then `sh test-opening.sh` to measure preview and playable times separately.
The interactive server never accepts replacement preview packets.
The cache key includes the world, simulation, worker, renderer and startup scripts.
