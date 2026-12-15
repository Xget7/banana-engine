# Web graphics collaboration

The [web lab](../web) and [BananaEngine player](../player) use the Rook engine in this repository.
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

Follow the [gameplay benchmark procedure](web/benchmark.md) for field reports and local A/B runs.
For the optional coverage grid, see the [visibility experiment](web/visibility.md).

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

See [Studio model imports](editor/studio-models.md) for file loading, compatibility diagnostics and tests.
For startup, crew and editor tests, see the [BananaEngine player](../player/README.md).
