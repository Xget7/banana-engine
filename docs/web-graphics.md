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
