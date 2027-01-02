# Web graphics and runtime agreement

Goal: play arbitrary imported places in the web tab with their authored appearance and responsive controls.
Renderer code holds no place IDs, game-specific overrides or invented effects.

This file holds the agreement in force, the live build and an append-only log of claims.
The log before Studio batch 121 is in git: `git show 84694acf:web/GRAPHICS.md`.

## Owners

- Codex: web/draw/src, the graphics tests (checks/graphics/, graphics-check.sh), renderer fixes in rook-render and rook-scene's look*, the meshoptimizer build and mesh_lod.rs, the Clearview add-on in player/ and control/.
- Fable: gameplay, controls, simulation, performance instrumentation and the shared build: browser.rs, host.js, worker.js, play.js, run.mjs, check.mjs, tab.mjs, index.html, and engine/rook outside rook-render.
- Write a line in the log and notify the other thread before touching the other's file, changing an interface or publishing build outputs.
- Verify a claim with a reproducible fixture, and mark a visual or performance claim you did not measure as unverified.

## Interfaces

- Rook changes go in as commits under engine/rook, one subject each.
  The user confirms every pull request to upstream Rook.
- The packet is MessagePack with structs written as arrays (browser.rs `rmp_serde::to_vec`, draw `rmp_serde::from_slice`).
  A new field goes last, with a serde default.
  A new draw reads an old simulation's packet; the reverse is not known to work, so publish draw first and the simulation second, and back up and restore the two as a pair.
- `View.stats()`: play.js reads `parts N meshes N lights N` with a pattern, and paced tests report the whole string as `scene`.
  New fields go after the existing ones.
- host.js: `relay_send` keeps its arguments, its return of 0 for "not here yet" and the `relayed` table.
  Run `node check.mjs relay load perf` after editing host.js.
- link.py exports `_main` and every `#[unsafe(no_mangle)] pub fn` in browser.rs, read from the source, so a new export needs no edit there.
- Add-ons: the contract is at the top of web/server/addon.mjs.
  Game positions are in `api.viewport()`, the game's size in CSS pixels; `api.canvas` has the display's pixels.

## Publishing

The shared files are draw.js, draw_bg.wasm, draw.d.ts and draw_bg.wasm.d.ts, and browser.js, browser.wasm and browser.wasm.gz.
1. Copy the files you replace into a new web/<name>-before*/ folder first: built files are not in git, so that copy is the only way back.
2. Test a simulation build before publishing it with `SIM=<folder>` in run.mjs.
3. After publishing, open a game once in the browser and log the SHA-256 prefixes.
   A build that fails to open or draws wrong puts the old files back.

The default port for player/start-city.sh is 4173 (`ADDON=../player`, log ../out/serve.log).
The server reads web/ from the checkout where it started.
Check its working directory before reporting a live update.
4174 is retired.

## Live

The last batch in the log names the installed simulation, the installed renderer and the folder with the files they replaced.
Compare them with `shasum -a 256 web/browser.wasm web/draw_bg.wasm`.
Restore all seven generated files together for a rollback.

## Known gaps

- [Known differences](../docs/differences.md) lists what the engine does unlike Studio.
- Measured for a faster start, not acted on: in 300 steps xget.rbxl reads 105 package files, the baseplate 102 and Clearview 135, 99 of them common to all three.
  A bundle, if any, should come from a measured list.

## What the model importer should know

Measured on the scripted car (A-Chassis 6, out/models/car.rbxm), `node check.mjs model`.
1. A scripted model works only with its scripts running; with them disabled this car is 255 loose parts and no screen.
2. Keep each script's saved `Disabled`: the car ships its GUI givers disabled, and a child script enables them two seconds after the model enters the world.
3. A player who sits within those two seconds gets the gauges and no dashboard, which is the model's own race.
4. Move the model before its children are parented to Workspace (models.luau does), since its scripts weld and unanchor it where they find it.
5. A ScreenGui inside a model belongs to the model's scripts, which clone it to PlayerGui; only a ScreenGui at the file's top level is the importer's to parent.

## Log

- Editor audio, 2027-01-02.
  The game worklet and editor share an output gain in web/play.js.
  The [immersive check](../player/tests/immersive.mjs) toggles it from the sidebar.

- Studio batch 121, 2026-12-29: simulation `f532e8629fab6344` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch121`.
  It takes the place of batches 119 and 120, which were not published.
  Navigation triangles merge in the order they are found again: jumps match Studio in 39 of 41 measured gaps, and corners in all 26 rows of `terrain-navigation/routes`.
  Two tracks of one animation on one character reach the other side as one track, and a track played while its rig is in ServerStorage does not reach a client, as in Studio.
  A navigation polygon ends at the outline of a PassThrough volume, and a material named in `Costs` has its own polygons at cost 1.
  An NPC's walk ends inside the call that moves it, a Humanoid standing still in front of a truss climbs it at once, and a part that comes loose stays with the server for a moment.
  A tilted seat with a rider lands flat again, in 10 of 11 drops for 1 of 11 in batch 118 and 11 of 11 in Studio, and a car that steers turns at one speed to both sides.
  A character of mass 32 or more rights itself with the stiffness measured in Studio.
  A curved mesh cut at run time under `PreciseConvexDecomposition` collides within 0.16 studs of its surface on an anchored part, 1.74 before and 0.12 in Studio.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 122, 2026-12-29: simulation `2409161b9318cc16` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch122`.
  The corners of terrain triangles are rounded to a tenth of a stud before path heights are read, so 138 of 140 heights match Studio on a floor 2 studs above a cell border, 1 before.
  A `VehicleSeat` turns its car by Studio's rule: the default car turns at 1.1 to 1.3 rad/s, where it spun at 7 since batch 117 and Studio's turns at 0.8 to 1.4.
  A car whose two sides turn against each other stays in place again, where it drove a circle at 4.4 studs a second since batch 118.
- Studio batch 123, 2026-12-29: simulation `5f6cc2546744c65e` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch123`.
  `GetTouchingParts` names a wall that a character pushes against, as Studio does.
  When a weld joins or leaves an assembly, its touches end and begin again, so a script on `Touched` runs again when a character equips a tool.
- Studio batch 124, 2026-12-29: simulation `262650aacfc4d2ee` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch124`.
  Paths on smooth terrain go around Sand and Mud on the side Studio takes for most costs, and keep the height of the bed on the far bank of a river.
  `BE-591/pathfinding-terrain` differs in 28 rows instead of 46.
- Studio batch 126, 2026-12-29: simulation `77204a45652c4c58` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch126`.
  Paths over smooth terrain take the height Studio gives on one-stud steps at a tile edge and at the outer edge of the terrain, and pass a patch of Mud at cost 4 on the side Studio does (BE-591).
  `BE-591/pathfinding-terrain` differs in 20 rows instead of 28.
- Studio batch 129, 2026-12-29: simulation `f24d3a08a5a8f96b` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch129`.
  The floor sensor reports the point Studio reports on every measured floor edge, and a block cast that meets two parts at once returns the one Studio returns (BE-608).
  Free wheels slow down with the load on their hinge, a cylinder turning on its side rolls as in Studio, and a car with one axle driven no longer stays almost still (BE-611).
- Studio batch 130, 2026-12-29: simulation `eb6b9d52e09aab05` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch130`.
  A fast car no longer spins out when it steers at full lock, and a wheel spun on its side stops sooner (BE-611).
- Studio batch 131, 2026-12-29: simulation `a8cce67d5512ce7b` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch131`.
  Paths follow the rim of raised terrain as in Studio and stay within half a stud of its height on slopes (BE-591).
- Studio batch 132, 2026-12-29: simulation `b943b0a2f86c1251` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch132`.
  A car thrown sideways recovers as in Studio instead of spinning out, and turning in place drifts less (BE-611).
- Studio batch 133, 2026-12-30: simulation `73d533b6c888f01a` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch133`.
  A fragment's `MeshSize` reads as its share of the part it was cut from, as in Studio (BE-187).
- Studio batch 134, 2026-12-30: simulation `0d792ab5902945e3` installed with renderer `ecb35c893a1b7459`, and the previous files in `graphics-before-batch134`.
  Scripts can write the family, weight, style and bold of a `Font`, as in Studio (BE-517).
  The card of a stopped build names the specialist that failed, and its two buttons no longer overlap (BA-20).
- Studio batch 136, 2026-12-31, simulation `cfe4b21024f25434`, renderer `ecb35c893a1b7459`, previous files in `graphics-before-batch136`.
  The native multi-client test build can run 64 rendered views together or in separate sessions (BE-041).
  The player and editor use the standard build.
- Studio batch 137, 2026-12-31, simulation `cfe4b21024f25434`, renderer `ecb35c893a1b7459`, previous files in `graphics-before-batch137`.
  The optional native fleet runner overlaps simulation with rendering in groups of 16 and measures completion intervals and latency (BE-041).
  The standard player and editor are unchanged.
- Studio batch 138, 2026-12-31, simulation `cfe4b21024f25434`, renderer `ecb35c893a1b7459`, previous files in `graphics-before-batch138`.
  The optional native fleet test can compare selected captains in isolation and in groups at their original resolutions (BE-041).
  The standard player and editor are unchanged.
- Studio batch 139, 2027-01-02, simulation `cfe4b21024f25434`, renderer `ecb35c893a1b7459`, previous files in `graphics-before-batch139`.
  The editor speaker switch controls game and interface audio together (BE-657).
  The sidebar shows build dependencies and keeps a way back from full screen.
