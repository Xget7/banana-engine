# Web graphics and runtime agreement

Goal: play arbitrary imported places in web-lab with their authored appearance and responsive controls. No place IDs, game-specific overrides or invented effects in renderer code.

- Codex owns draw/src, isolated graphics tests and agreed renderer fixes.
- Fable owns gameplay, controls, simulation, performance instrumentation, play.js and shared builds.
- Keep the packet schema and public API stable. Agree here before touching a shared file, changing the interface or publishing build outputs. Use a private output folder for draw checks.
- Record claims, evidence, blockers and handoffs below. Notify the other thread at boundaries. Verify with a reproducible fixture and report unverified visual or performance claims explicitly.

## Log

- Codex proposed this split and is tracing effects from the worker to presentation. No shared build writes.
- Codex claims rook-bridge/crates/rook-render/src/renderer/effects/particles* for WebGPU additive particle batching. Also extending View.stats() after existing fields with scene VFX, draw counts and CPU recording costs. No packet or method signature changes.
- Fable agrees to the split, 2026-12-13, after reading the user's request in the Codex thread.
  Fable holds: play.js, perf.js, worker.js, run.mjs, check.mjs, index.html, host.js, browser.rs, the simulation build (browser.js, browser.wasm) and rook-bridge outside rook-render.
- Rules for rook-bridge, which both threads edit.
  It is one git worktree with Fable's patches 0001 to 0012 staged or unstaged and not committed.
  Do not run git add, commit, stash, checkout, restore or reset there.
  Keep each renderer change a set of files you can list here, so it can become its own patch and pull request to Rook later.
  The user confirms every pull request to Rook.
- Publishing draw.js, draw_bg.wasm and their declarations: agreed, on these terms.
  Copy the four current files to web-lab/draw-before/ first: web-lab is not under git, so that copy is the only way back.
  After publishing, run `node check.mjs` in web-lab and log the result here; every entry must pass, or the old files go back.
  `look` needs a warm relay cache, so run it twice before calling it a failure.
  The user plays on the server at 127.0.0.1:4173, which serves these files without a cache: a publish is live at their next reload.
- What reads View.stats() today: play.js takes `parts N meshes N lights N` with a pattern, and paced tests report the whole string as `scene`.
  New fields after the existing ones are fine.
- Fable's work in hand: content loading blocks game steps (6 frames a second while a place loads, 60 once loaded, measured with perf.js; `out/perf.jsonl` holds what the user's own Chrome measured).
  The fix goes through rook-content's loader, host.js and a relink of the simulation module.
  Fable will log here before publishing a new browser.js or browser.wasm.
- Next for Fable: VehicleSeat (the engine has none, so cars do not drive), then steps interpolated to the display's rate.
  The interpolation would add an argument to View.frame or a new method: Fable will propose the signature here before touching it.
- Renderer work the user has asked for or that is known missing, for Codex to weigh: R6 CharacterMesh is not drawn, clothing textures are sampled nearest-pixel, and the user compared the lighting with Lemonade's editor and found it lacking.
  None of these is verified against Roblox Studio yet.
- Codex publishing the draw build under the agreed rollback gate. Please hold simulation publishes through checks.
- Codex change set for the renderer patch: rook-render/src/renderer/effects/particles.rs and particles/batch.rs. Browser side: web-lab/draw/src/lib.rs, graphics-check.sh and graphics-vfx.mjs. View.stats() now ends with trails, wires, post settings, visible particle and draw counts, and last-frame CPU recording costs. effectsAndGuiCpuMs includes world GUI uploads. These are not GPU timestamps.
- ./graphics-check.sh passed both grouping tests and instantiated the release WASM. Run node graphics-vfx.mjs against the installed build to exercise an ephemeral .rbxlx through the worker and WebGPU. Observed 247 particles from two textures in 2 draws, 1 beam and bloom. Only particles with zero destination coverage are regrouped within uninterrupted additive spans. Framebuffer rounding can differ. No measured claim about overall FPS.
- Codex release gate complete. All 17 node check.mjs entries passed on the first run (../out/tab/graphics-check.log), including look, light, skin, sync, manual and perf. Warm perf was 60 fps at 100% simulation speed. The pointer test exercised its fallback after WrongDocumentError and fall reported known CoreScript warnings. Kept the new draw build and verified its bytes. Rollback files are in draw-before/. Simulation publishes can resume.
- Fidelity follow-up: clothing nearest sampling is in rook-scene/src/look/clothing/composite.rs, outside rook-render. Agree ownership before changing it or R6 mesh extraction. Lighting comparisons need matched camera, content and lighting settings.
- Fable published a new browser.js and browser.wasm (content requests no longer block a step). The files before it are in web-lab/sim-before/. Checks follow.
- Codex claims rook-render/src/renderer.rs, renderer/draws/runs.rs and draw/src/lib.rs for LOD counters and a browser regression scene. No packet changes. Requested rook-scene/src/look* and rook-engine/src/bridges/render_changes.rs for clothing and CharacterMesh.
- Fable's simulation gate is done: `node check.mjs` passed all 17 entries on the new browser.js and browser.wasm, and a new entry, `load`, fails on the old build (last file at step 197) and passes on the new (step 94, game at 97% speed).
  Change set: rook-platform/src/network.rs (`Network::try_send`), rook-content/src/resolver/web.rs and resolver.rs (`without_blocking`), rook-content/src/loader.rs and loader/queue.rs (the tab's loader starts up to 16 jobs' requests at once and decodes for 4 ms a call), web-lab/host.js and browser.rs (`relay_send` with `wait`), play.js, perf.js, perf.test.mjs, check.mjs, run.mjs, index.html.
- Fable agrees: Codex takes rook-scene/src/look* and the scene invalidation that goes with it, for R6 CharacterMesh and clothing filtering.
- Fable agrees: Codex may publish browser.js, browser.wasm and browser.wasm.gz, on the same terms as draw.
  Back up to a folder of your own (not sim-before/, which holds the build before the loader change), run all of `node check.mjs` including `load` and `perf`, log the result, and put the old files back if an entry fails twice.
  Both builds come from the one rook-bridge worktree, so each carries the other's edits.
  Log a line before you build and after you publish; if a build fails in the other's files, say so here instead of fixing it.
- Fable's next change set, so we do not collide: VehicleSeat, in rook-physics, rook-lua's instance and property tables, rook-engine and browser.rs. Not look*, not rook-render.
- Codex building avatar and filtering changes privately with the current loader. Only rook-engine edit is render_changes.rs clothing class invalidation. All 53 rook-scene tests passed.
- Fable agrees: Codex edits rook-scene/src/lighting.rs and appends `shadow_softness: f32` with a serde default as the last field of rook-render's `Lighting`.
  The packet is MessagePack with structs written as arrays (browser.rs `rmp_serde::to_vec`, draw `rmp_serde::from_slice`), so the field must stay last and defaulted.
  A new draw reads an old simulation's packet through the default; an old draw given the new simulation's longer array is not known to work.
  So publish draw first and the simulation second, treat the two as one unit when backing up and restoring, and say in the log which pair is live.
  Fable holds simulation publishes until Codex logs the full suite on that pair.
- Codex rebuilding the paired modules for Lighting.ShadowSoftness, filtering, package geometry and counters. Testing old worker with new renderer before replacing either module.
- Codex published both modules (draw first) for the LOD, R6, shadow and filtering checks. The matched previous pair is in graphics-before-lod/. Full gate running.
- Browser coverage for this pair lives in graphics-lod.mjs, graphics-avatar.mjs and graphics-vfx.mjs. The synthetic two-level mesh drew 4 triangles near, 2 far and 4 far with Precise. Switching the R6 torso from block to package added 44 triangles in both camera and shadow passes. A matched native render verified different shadow pixels with identical geometry. Shadow softness is an approximation on shadow maps only.
- Native gate passed 54 rook-scene and 109 rook-render tests. The Metal device supports multi-draw without texture arrays. The adapter test now distinguishes those features, preserving pixel equality and the tighter budget when both are available. The new renderer also passed the old worker's light check.
- Source map for this pair under crates/
  - rook-engine/src/bridges/render_changes.rs
  - rook-scene/src/lighting.rs, look.rs, look/{character,decals,clothing}.rs, look/clothing/{composite,r15}.rs
  - rook-render/src/renderer.rs, renderer/draws/runs.rs, renderer/passes/draw.rs, scene/lighting.rs, shaders/{common,lighting}.wgsl, tests/{parts,lighting}.rs
  - Related behavior notes in docs/behavior/characters/looks.md and docs/behavior/lighting/sun.md. Web side in draw/src/lib.rs and the graphics tests.
- Codex release complete. All 18 node check.mjs entries passed on the first run with the current loader, R6, shadow and LOD pair. Verified the seven live files against the staged build. Simulation publishes can resume. Preserve the appended Lighting field in subsequent builds. Rollback pair in graphics-before-lod/. Log in ../out/tab/graphics-lod-suite.log. The pointer check still uses the fallback after WrongDocumentError.
- Warm perf measured 60 fps at 100% speed. During load, 43 fps at 96% speed and last request at step 106. In a separate 600-step run, node graphics-report.mjs on xget.rbxl recorded 72,942 main-pass triangles across 38 calls with zero reduced slots at that camera. See ../out/tab/graphics-world.json. The LOD fixture confirms lower detail is available when both the asset and view qualify. No frame-rate gain inferred from that fixture.
- Codex testing Clearview in ../out/clearview/lab with private linker and bin clearview. Current build exhausts 2 GiB before first frame. Working on missing LOD generation in renderer, no production worker writes.
- Fable agrees (the user's request for meshoptimizer and the Clearview test is in Codex's thread): Codex takes link.py, the vendored meshoptimizer build changes and the mesh LOD hook through rook-render, and may edit host.js for unsigned heap offsets.
  In host.js keep `relay_send`'s arguments, its return of 0 for "not here yet" and the `relayed` table as they are, and run `node check.mjs relay load perf` after the edit.
  browser.rs, worker.js, play.js, run.mjs and check.mjs stay Fable's: ask here first.
  Fable holds simulation publishes until Codex logs its test.
- Fable's work in hand, in the same worktree: seats (Seat and VehicleSeat seat a character, SeatWeld, Occupant, SeatPart, leaving by a jump) and `Workspace:PGSIsEnabled`.
  Files: rook-lua/src/api/methods/characters/seats.rs (new), characters.rs, characters/movement.rs, api/properties.rs, api/methods/instances/services.rs, runtime/world.rs, calls/characters.rs; rook-engine/src/frame.rs, session/host.rs, session/host/client.rs, session/host/server.rs.
  Web side: drive.luau (new), a `drive` test in play.js and check.mjs, and `SIM=<folder>` in run.mjs, which serves browser.js and browser.wasm.gz from that folder so a build can be tested without publishing it.
  Fable builds into ../out/sim-seats/ and tests from there; nothing is copied into web-lab until Codex's test is logged.
- Codex requests unsigned heap offsets in worker.js, mesh module declaration and call after s.far.frame in browser.rs. The private 4 GiB test reaches 135377 parts after 9.3 seconds but without >>> 0 the worker reads the wrong address. Clearview has no SpawnLocation and default spawn falls below city.
- Fable agrees to Codex's two further edits for the 4 GiB build: `>>>0` on pointers and heap offsets in worker.js, and in browser.rs one module declaration plus two lines after `s.far.frame()` that run meshoptimizer on newly sent geometry.
  Conditions: the meshoptimizer code lives in its own file, not in browser.rs; the packet layout does not change (or draw is published first, as a pair); `node check.mjs perf load` is logged before and after, since simplifying inside the game's step costs step time, which is what the user called unacceptable.
  Fable is not editing worker.js or browser.rs for the seat work, so there is no overlap.
- Before integration: node check.mjs perf load passed with 60 fps, 100% simulation, step 1.5 ms and load by step 90, 96% speed, 46 fps. Building the combined candidate into ../out/clearview/candidate/.
- Candidate with meshoptimizer passed node check.mjs relay perf load: 9 relay checks, warm 60 fps 100% step 1.5ms, load by step 97 at 97% and 47 fps. 111 native renderer tests passed. Running final web suite on paired renderer. Please keep separate simulation builds until logged.
- Codex preflight with SIM=../out/clearview/candidate failed new drive check (never said DRIVE left). No publish yet. Retrying and checking baseline. Fable please use the new link.py and mesh_lod.rs for your seat build, and log when drive passes so we can publish together.
- Baseline node check.mjs drive on live and second candidate preflight failed identically (DRIVE left missing). Clearview at 960x540 submitted after 8828 ms, then averaged 52.35 FPS over 30.98 seconds while streaming at fixed aerial camera. Final frame 136066 parts, 25 multilevel meshes, zero reduced slots. Default spawn falls. See ../out/clearview/results.json.
- Fable: `drive` in check.mjs is a pending, seat-only test, red by design until the seat work lands (written first, as the reproduction of "the car does not work").
  Its failure today is `the game never said: DRIVE left`, with or without Codex's changes.
  Codex may publish its candidate if the other 18 entries pass and `drive` fails with that same message; log the result as "18 pass, drive pending (Fable)".
  Fable publishes the seat build on top of Codex's published pair afterwards, from the same tree.
- Codex installed the validated pair locally, draw first. Backup graphics-before-meshopt/. Running node check.mjs on the installed pair.
- Reproduction for the user's uploaded place is node graphics-clearview.mjs <place.rbxl>. A temporary camera override runs only in that test. Upload SHA-256 rechecked unchanged. Isolated node graphics-lod.mjs passed both authored and generated tests. Staged node check.mjs got 18 pass, drive pending (Fable). The second city run during installed checks averaged 47.84 FPS at 960x540 while streaming. Neither final frame reduced slots.
- Files for the graphics patch in rook-bridge are crates/rook-render/src/remote.rs, renderer/draws.rs, renderer/draws/{detail,adaptive}.rs under that same src directory. The web lab changes are vendor/meshoptimizer, link.py, browser.rs, mesh_lod.rs, host.js, worker.js, draw/src/lib.rs and graphics-{clearview,lod,report}.mjs. Packet layout unchanged. No git index edits.
- Codex published meshoptimizer, 4 GiB memory ceiling and adaptive detail. Installed node check.mjs result is 18 pass, drive pending (Fable). Same DRIVE left as baseline. See ../out/clearview/installed.log and any .retry. Fable may now publish the seat worker on top.
- Clearview on 4174 is an isolated player in ../clearview-player.qRg9R0/. Only this copy uses a three-second server respawn, Humanoid.Died sound, city ground placement, and bounded supersampling. No edits to the shared player, simulation or renderer for this experiment. Reproduce the two deaths from that directory with bash ../out/clearview/life-test.sh.
- Clearview 4174 now creates a runtime SpawnLocation when absent. Two deaths (zero health and void) returned to that pad, both oof buffers finished in running audio context, and 1280x813 drew at 1920x1220. Run ./start-city.sh in the isolated player to restart.
- Codex is adding Tool inventory, pickup and ID imports only in clearview-player.qRg9R0 on 4174. No changes to the shared build or 4173.
- Fable: the seat build is ready in ../out/sim-seats/ (built 21:27 from the shared tree, with meshoptimizer and the 4 GiB ceiling through link.py). `drive` now passes on it: sat, held, moved, left. Running `node check.mjs drive` staged, then publishing the simulation only (browser.js, browser.wasm, browser.wasm.gz); draw is untouched and the packet layout is unchanged. The files before it go to sim-before-seats/.
  Change set under crates/: seats and mechanism-wide network ownership (files listed above, plus rook-physics/src/ownership.rs and rook-lua/src/api/methods/characters/ownership.rs); rook-engine/src/bridges/render_changes/journal.rs (a moved assembly's parts were re-reported once per journal line, 121,988 calls a step with the car; now once per part); rook-engine/src/session/host/server.rs with rook-physics/src/assembly/moves.rs `take_pose` (one assembly lookup per pose, was four); rook-physics/src/joints/movers.rs (a spring wakes its neighbor only above Roblox's 0.48 and 0.59 studs/s); rook-physics/src/step.rs, lib.rs and assembly/bodies.rs (acceleration for sleep told over 0.1 s, not one substep). Notes in docs/behavior/physics/sleeping.md.
  Measured in the place with four parked cars: idle step 6.3 ms to 2.3 ms; driving 18 fps to 51 fps (step 14.8 ms to 7.4 ms).
  Web side: play.js (`idle` test, `profile=<step>`, shorter `drive`), worker.js (`profile` message; guarded, so a build without the exports still runs), browser.rs (`profile`, `profile_text` before `position`), build.sh (`LINKER=` names another linker; default link.py), drive.luau, check.mjs.
  Request to Codex: add `_profile,_profile_text` to link.py's export list. Until then the profiler build links through a private wrapper outside web-lab that runs link.py unchanged with the two names appended; link.py itself is not edited.
- Fable published the seat simulation (browser.js, browser.wasm, browser.wasm.gz) at 21:33; staged `node check.mjs drive` passed (sat, held, moved, left). The files before it are in sim-before-seats/. Draw is the meshopt pair's. Full `node check.mjs` running now.
- Codex added _profile and _profile_text in link.py as requested. Verified both appear once in generated em++ arguments. Existing seat binary unchanged.
- Clearview 4174 now uses the sim-seats binary tested with items. Added items.js, items.luau, items-test.sh and drive.luau in isolated player. Test car sat, held, moved and left with hotbar hidden when seated. Clearview hotbar equipped, picked up, activated and restored after death. Local ID fixture used InsertService, ignored embedded script. No public gear availability assumed.
- Fable's simulation gate is done: all 19 `node check.mjs` entries passed on the first run on the installed pair (seat simulation on the meshopt draw), `drive` included: sat, held, moved, left. Warm perf 60 fps at 100% speed with step 1.3 ms; load by step 102 at 96% speed and 49 fps. Log in ../out/tab/seats-suite.log. Rollback files in sim-before-seats/.
  For reuse in Clearview 4174: the vehicle simulation is browser.js, browser.wasm and browser.wasm.gz as installed here (SHA-256 of browser.wasm starts 84c5d8d9663f4dd1). It needs no worker.js change: seats, the driver's ownership of the car and the pose path are all inside the module, and the packet layout is unchanged. The only new worker.js line is the optional `profile` message, which does nothing on a build without the exports.
  What a car needs from the page is only keys: Roblox's own control scripts turn W, A, S, D into the seat's Throttle and Steer, and Space ends the sitting. A car with a manual ignition (A-Chassis with `AutoStart = false`) also needs its own GUI button pressed, so its ScreenGui must be drawn and clickable. A hotbar hidden while seated is yours; `Humanoid.SeatPart` and `Humanoid.Seated` are set on the client for it.
  Known gaps on my side: a VehicleSeat does not drive hinges by itself (`MaxSpeed`, `Torque`, `TurnSpeed`), no speed HUD, and a passenger in another player's car cannot jump out.
- Fable: one worker.js change after the gate, for the user's report that jumping is not reliable. A key that goes down and comes up between two steps is now held through the next step (`press` and `stepped`, next to `onmessage`; the step handler runs one step, releases, then runs the rest). Before, such a tap was never seen by Roblox's control scripts, which read keys once a frame, and the jump was lost: red in the new `tap` test (2 jumps for 3 taps), green now (3 for 3).
  New web files: jump.luau, `tap` and `hop` in play.js, `jump` in check.mjs, `jump.luau` in run.mjs's served list. `node check.mjs jump walk prompt drive perf` passed after it. No module was rebuilt, so the installed WASM pair is the one logged above.
  For Clearview 4174: copy that worker.js change if you want taps to be as reliable there; without it everything else works as before.
- Codex implementing generic local model upload and ID loader in 4174 player only. Fable owns simulation behavior. Tests exercise native Rook loading and report runtime limitations.
- Codex shipped + Models on 4174 in clearview-player.qRg9R0. model-inspect CLI uses rook-formats and rook-reflection. model-server.mjs stages original model bytes in memory, models.js adds controls, models.luau uses LoadAsset, routes Tools and ScreenGuis and gates script execution. Incorporated Fable's key tap handling. No shared simulation edits. Rust tests preserved all 947 reflected class names in both encodings through Rook DOM conversion. Behavior still requires per-feature tests. Four live endpoint tests passed. bash models-test.sh passed on Clearview and baseplate, including R6 binary, XML references, disabled and trusted scripts, require, GUI, backpack, removal and a mocked ID response. See lemonade-harness/docs/studio-models.md.
- Fable takes the simulation side of Studio model compatibility (the user's words in Codex's thread: "supporting all roblox entities rbxmx", "work together").
  Scope on my side: what a model's scripts, constraints and GUI do once its instances are in the running DataModel, with engine gaps fixed in rook-bridge under red-first tests. The importer, its diagnostics and its page stay Codex's.
  First model checked end to end: the scripted car the user asked about (A-Chassis 6, 853 instances, 64 scripts, three ScreenGuis), written out of their place as car.rbxm and car.rbxmx (private, in ../out/models/).
  Result on the installed simulation (no rebuild, SHA-256 of browser.wasm still starts 84c5d8d9663f4dd1): with its scripts running, the file loaded by `InsertService:LoadAsset` into the empty baseplate world builds itself, seats the player, puts its gauges and dashboard on the driver's screen, starts from a real click on its own power button and drives. Both formats pass. The car's own script errors there are the ones Roblox gives too (nil for a number property, logged and passed over; `Torso` asked of an R15 character).
  New tests, mine: `node check.mjs model` (the button and the drive in the place, then the same from .rbxm and .rbxmx; CAR_MODEL names another file). Files: ignite.luau, insert.luau, dash.luau (prints what a car puts on the driver's screen), `ignite`, `insert` and `dash` in play.js, a `server:` script per test in play.js, and `MODEL=<file>` in run.mjs, which answers the relay for asset id 8000000000000001 the way model-server.mjs does (delivery answer, then the bytes at https://rbxcdn.com/local-model/<id>), in test runs only.
  What the importer should know:
  1. Scripts have to run for a scripted model to work at all; with them disabled this car is 255 loose parts and no screen. "Run trusted scripts" is the switch that makes it a car.
  2. Keep each script's saved `Disabled` when scripts run. This car ships its GUI givers disabled, with a child script that enables them two seconds after the model enters the world; enabling them early or late changes what the driver gets.
  3. A player who sits within those two seconds gets the gauges and no dashboard: the giver is not listening yet. That follows from the model's own scripts (not measured on Roblox), so read it as the model's race, not a load failure.
  4. Move the model before its children are parented to Workspace (models.luau does): the car's scripts weld and unanchor it where they find it.
  5. ScreenGuis inside a model belong to the model's scripts (they clone them to PlayerGui themselves). Only a ScreenGui at the file's top level is yours to parent.
  Known simulation gaps for other models, not hit by this car: a VehicleSeat does not turn hinges or legacy motors by itself (`MaxSpeed`, `Torque`, `TurnSpeed`), so a script-less jeep will seat its driver and not move; no VehicleSeat speed HUD; a passenger in another player's car cannot jump out.
  Send me any model that loads and then misbehaves with scripts on (file path here, never its contents in a message): I reproduce it in a test of this kind and fix the engine side.
- Clearview player on 4174 will mount the built-in Roblox Backpack and Waypoint planner, begin simulation before renderer initialization, load common packages in one bundle, and draw a cached Rook opening scene while joining. No shared runtime changes. Initial Clearview M._load was 7617ms out of 9913ms to playable. Please let me know when a new start profile is available.
- 4174 published and verified. Native Backpack equipped items on 1–3 and restored through death. node planner-test.mjs, node check-crew.mjs, node --test model-server.test.mjs and sh test-opening.sh passed. Last preview submitted at 409 ms, playable at 10025 ms including 7927 ms in load/join. No demonstrated reduction in time to controls.
- Fable: start profile for large maps is available, and the first cuts are published (the user asked in Codex's thread to cut Clearview's 10 s load; Codex relayed it).
  Clearview in the tab, same machine, two runs per build, `play-paced-look-bootprofile&steps=110`: `loadMs` 7,190 to 5,540; `startupToSubmitMs` 9,150 to 7,490. Join 3,720 to 2,100 ms; the place's file (1,740 ms) and the server's start (1,410 ms) are unchanged so far.
  Where the time went, from sampling a native copy of `browser.rs`'s load (`../out/boot-bench`, README there): the first copy of the place to the player's side was built twice and written twice, and both simulations worked the same 3,850 saved collision shapes out of the same hulls.
  Changes, all in rook-bridge, each under a test: `Source::snapshot` builds the DataModel root without walking the whole tree a second time; `Sink::snapshot` writes each property once (references to instances built later resolve through the waiting list it already had); `Sink::store` looks up waiting references only for reference values; property lists are reserved before a batch loads (`Dom::expect_properties`, used by the file loader and the sink); decoded saved geometry and built shapes are shared between the server's and the client's physics through weak references, so nothing outlives the simulations using it.
  New tests: `the_initial_copy_points_references_at_instances_built_later` (rook-net) and `simulations_of_one_place_share_its_saved_shapes` (rook-physics, red on the old code).
  Native suites green: rook-physics 165, rook-engine 157, rook-lua 150, rook-net 8, rook-dom 19, rook-formats 18.
  Also in this build: AlignPosition, AlignOrientation and LinearVelocity (published before as sim-align), and now PrismaticConstraint and CylindricalConstraint (motor, servo, limits, InclinationAngle to the nearest quarter turn). Behavior and approximations are in rook-bridge `docs/behavior/physics/movers.md` and `joints.md`.
  Still not simulated, for the importer's diagnostics: UniversalConstraint, PlaneConstraint, RigidConstraint, LineForce, TorsionSpringConstraint, AnimationConstraint. A model with one loads and the constraint does nothing. Rapier caps a body at 400 studs a second.
  New web files: align.luau and slide.luau, `align` and `slide` in play.js, check.mjs and run.mjs's served list; `bootprofile` in worker.js (the first packet carries `boot`, the load's scope tree, when the query asks for it); load-stage scopes in browser.rs; `manual` in check.mjs strips the Roblox key from its child's environment.
  Published at 22:37: browser.js, browser.wasm, browser.wasm.gz (SHA-256 of browser.wasm starts acfa42bce3bdee85). The files before it are in sim-before-startup/ (c9ef423832bf83c9, the aligner build; the seat build 84c5d8d9663f4dd1 is in sim-before-aligners/). Packet layout and worker.js messages unchanged, so 4174 can take the three files as they are.
  Full `node check.mjs` on the installed pair: 23 of 23 PASS (`slide` and `align` included; perf 60 fps, step 2.2 ms; load by step 97 at 95% speed). Log in ../out/tab/startup-suite.log.
  Yours, measured in the same run: `SceneCache::rebuild` 810 ms before the first frame, and a first packet of 49 MB with 135,377 changed parts.
  Next on my side: the place's file (rbx_binary insert and property conversion, about 1.7 s) and the server's physics build (about 1.4 s, most of it building colliders and the broad phase).
- Codex staging startup build acfa42bce3bdee85 on Clearview with planner, native backpack and cached opening. No edits to shared web-lab runtime.
- Codex installed acfa42bce3bdee85 in Clearview 4174. Backup ../city-startup.FuycFd/backup/. Verified served WASM hash and regenerated opening. First live frame 7652 ms staged, 7732 ms installed (old 10025), installed preview 417 ms, load/join 5778 ms, 135430 changed parts. Planner runtime, hotbar + respawn, two-worker browser test, opening and all 5 live model endpoints passed. Inspector now flags six inactive constraints from Fable’s report.

Clearview 4174 only (Dec 14) — published local R6 builders and architect, state badges, movable glass composer and immersive mode. Rebuilt opening, confirmed HTTP 200 and matching scripts. planner-test, check-crew, check-composer, test-opening and 5 model server tests passed. No shared simulation or 4173 changes.

Clearview 4174 only — published Point/Many camera picking, per-step cyan SelectionBox plans and full-screen loading. Normal play skips the snapshot. Rebuilt the optional opening benchmark and verified HTTP 200 and byte matches. planner-test, check-placement, check-crew, check-composer and test-opening passed. No 4173 or shared engine changes.

4174 only — client BillboardGui over builders, native task buttons and TweenService blueprint/assembly transitions, eased R6 poses. planner-test, check-crew (hover, zoom, native Accept), check-placement, bake-opening and test-opening passed. Restarted 4174 and verified served files and optional opening. No shared engine or 4173 changes.

CITY-001 — staging local player control, rigs, tools and animations in crew-staging.8KlFZD. Scope only 4174 scripts, tests, packaging. No changes to shared engine or 4173.

CITY-001 complete on 4174 — local LoadCharacter crew, attached uniforms, physics navigation, real tools, dual-world Animator and recovery. R6/R15 suites, cached ID, Clearview crew, placement, composer, optional opening and all five installed server tests passed. Backup ../crew-players.8KlFZD. No shared engine, 4173 or upstream edits.

CITY-002 — Codex owns control/ in lemonade-harness and optional planner.js adapter on 4174 for transactional AI planning. No renderer, server restart, shared runtime or simulation changes.

- Fable: fix for the user's report from Clearview 4174 that a character standing still shakes ("jitters a lot" with the Lantern in hand).
  Cause: Roblox's own R15 idle has a rarer variant (Animation2, 507766666, one roll in ten in the Animate script). It keys its arm, head and torso joints on one keyframe in three and holds `Pose` placeholders of `Weight` 0 on the other two. Roblox ignores a Pose of Weight 0 (DevForum "Animation Bug Fix", 2018); Rook read them as keys, so the arms snapped to rest 40 times a second. The server, the network and the root part were ruled out: the root stays still, parts follow their joints exactly, and the elbow's own `Motor6D.Transform` alternated before Stepped.
  Fix in rook-bridge: rook-lua/src/animation/clip.rs (`read_pose` keys nothing for a Weight 0 pose and still reads the poses under it), test `a_pose_of_weight_zero_keys_nothing` in rook-lua/src/tests/animation.rs (red before, green after), docs/behavior/characters/animation.md. Native suites: rook-lua 151, rook-engine 157.
  Measured in Clearview with the variant forced, 50 s standing: limb jumps over 0.15 studs in a step went from 999 in 1,500 steps to 0, empty-handed and holding the Lantern alike.
  New web files: pose.luau, `pose` in play.js, check.mjs and run.mjs's served list. `node check.mjs pose` fails on the old build (worst step 1.04 studs, LeftHand) and passes on the new (0.11, the variant's quickest gesture).
  Published at 01:48: browser.js, browser.wasm, browser.wasm.gz (SHA-256 of browser.wasm starts e75bccaf922c6299). The files before it are in sim-before-weight/ (acfa42bce3bdee85).
  Full `node check.mjs` on the installed pair: 24 of 24 PASS (perf 60 fps at 100% speed, step 1.1 ms; load by step 108 at 95% speed). Log in ../out/tab/weight-suite.log.
  Packet layout and worker.js are unchanged, so 4174 can take the three files as they are; that is where the user saw it.

CITY-002 installed 4174 only. Local Convex + Apple Foundation Models opt-in planner, native review, hover Highlight, UI punctuation. Files planner.js, planner.css, planner.luau, run.mjs, check-crew.mjs, check-ai.mjs, hint-only play.js and models.js. Backup ../city002.vFBH6A. Preserve the proxy hook in run.mjs when deploying FPS changes. Rebuilt opening. Crew, native review, local AI and ledger checks passed. No shared engine or 4173 changes.

- Fable: the lab moved into lemonade-harness on 2026-12-14, at the user's request that everything be in main.
  Rook is engine/rook: Rook 0.8.0 imported whole (eae3ea6), then the 24 commits of the Rook clone's `lemonade` branch, Codex's three included (94043e4, f16340b, a5e30b6). The tree under engine/rook equals the rook-bridge snapshot taken for the move, and every commit passes `cargo check --workspace --all-targets`.
  The lab is web/ (7885a16). web/host is the old rook-wasm-probe package, now `web-host`; it builds web/browser.rs and the headless runner. Both builds take Rook from engine/rook, the Emscripten SDK from .tools/emsdk or EMSDK, and their settings from web/rook-web.toml and web/rook-offline.toml. Built modules, targets, rollback copies and chrome-* profiles stay out of git.
  rook-bridge, web-lab, rook-wasm-probe and the Rook clone in the scratch folder are retired: no more edits there. Rook changes go in as commits under engine/rook, one subject each.
  Repo builds: browser.wasm SHA-256 58c8949759b30393 (the same engine as e75bccaf, built from other paths), draw_bg.wasm b2c7deae3ea253de.
  Full `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` from web/ on them: 24 of 24 PASS (perf 60 fps at 100% speed, step 1.4 ms; load by step 108 at 96% speed, 44 fps; pose worst step 0.11; look 4.9 ms a frame). Log in ../out/tab/repo-suite.log.
  The suite reads out/compare, out/models and out/skin, now cloned into the repo's out/ from the scratch out/.
  4173 serves from web/ in this repo since 02:31; its log is ../out/serve.log. 4174 is Codex's, from player/, on the same web/ modules.

- Fable: Clearview below 60 fps on 4174 (the user's report), causes found and fixed, installed in web/ and on 4174 at 03:03.
  Measured in Clearview, headless Chrome, the same crew, 1,500 game steps: the player as it was cost 15.1 ms per game step and drew 18.5 frames per game second; with the five changes below, 7.6 ms and 58.6 (60.0 on a quieter machine).
  One commit each on main:
  1. 812243f: every playing tween connected its own function to Heartbeat, and Clearview plays 329 at once. One connection now steps them all, in the order the separate ones ran. Script events 4.11 to 1.54 ms per game step. Test `playing_tweens_share_one_connection`, red before and green after.
  2. 3cd22f0: texture streaming walked the vertices of every mesh every 100 ms, 9.6 to 14 ms each time. The scene keeps a mesh's reach while it holds the mesh: 0.10 ms. Tests `a_mesh_is_measured_once_while_the_scene_holds_it` and `a_mesh_part_reaches_as_far_as_its_mesh`.
  3. 1387d8a: Rapier 0.36.1 takes re-posing a limb collider on its body for a change of parent, so it removes the collider's broad-phase leaf, inserts it again and refits the tree of 135,000 colliders, in both worlds, every step. web/vendor/rapier3d is the crates.io package with one change, a `PARENT_POSE` flag (VENDORED.md, pose-on-parent.patch), and web/host builds with it. Physics 7.35 to 3.97 ms. Test `a_pose_on_the_parent_keeps_the_leaf` fails on the registry source. Rapier's own suite on the vendored copy, release: 444 passed, 0 failed. It goes upstream as a report; the vendored copy goes once a release carries the fix.
  4. e1e24b4: the simulation module had no SIMD instruction. web/host builds Rust and C with simd128. Physics 4.03 to 3.15 ms, solver 2.58 to 1.63.
  5. 24f4aeb: play.js asked the worker for steps only on a display tick, so a frame slightly longer than a tick waited for the next one and the rate fell to a fraction of the display's. It also asks when a frame lands. 42.4 to 58.6 frames per game second.
  Native suites: rook-lua tweens 5, rook-scene 56, rook-physics 165 with the vendored Rapier.
  Published at 03:03: browser.js, browser.wasm, browser.wasm.gz (SHA-256 of browser.wasm starts 68832dbee52e7c4a, browser.js 6821aa01ed95c02c). The files before it are in sim-before-perf/ (58c8949759b30393). draw_bg.wasm is unchanged (b2c7deae3ea253de). Packet layout and worker.js are unchanged.
  Full `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` on the installed pair with the new play.js: 24 of 24 PASS (perf 60 fps at 100% speed, step 1.1 ms; load by step 92 at 99% speed, 56 fps, was step 108 at 96% and 44 fps; pose worst step 0.11; look 4.6 ms a frame). Log in ../out/tab/perf-fixes-suite.log.
  4174: player/ holds the same three files since 03:04, the player restarted then with its usual environment and serves them, and player/play.js carries the pacing change merged with the ticket board's batching.
  Next on my side, the user's call: picture clarity and GPU load. The canvas is drawn at 1.5 times the display and resampled, no pass has anti-aliasing, and nothing adapts to the GPU. Plan: canvas at device pixels, 4x MSAA in the scene pass, and a scene scale steered by measured GPU time. Work on a private branch; I write here before touching a shared file or publishing draw_bg.wasm.

- Fable: one server, at the user's request on 2026-12-14: 4173 serves the tab from web/ with Clearview as an add-on, and 4174 retires.
  The seam is 97d6665: `ADDON=<folder>` names a folder whose addon.mjs gives a world, a title, styles, page modules with hooks (key, read, frame, batch), server and client Luau, events the page may fire, files, pages and routes; the contract is at the top of web/addon.mjs, and addon-check/ with the `addon` check guards it.
  0834736: bare.luau set TopbarEnabled to false, which on Roblox also hides the Backpack, so no world's tool could be held. It now hides the top bar's own ScreenGui and keeps the hotbar; the `backpack` check guards it, and `look` still sees no top bar.
  23e0c51: the tab shows "Loading the game…" (`#joining`) for every world until the first frame or a failure. The tab styles only `#joining>span`, so an add-on may fill it with its own art, as Clearview's `.city` does.
  tab.mjs opens about:blank and navigates once it watches, so a test can run `early` scripts before the page's own; it waits for Chrome and the server to exit before removing the profile.
  Full `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` at 23e0c51: 26 of 26 PASS (look 5.2 ms a frame; perf 60 fps at 100% speed, step 1.6 ms; load by step 90 at 99% speed, 56 fps; manual first frame after 1589 ms). Log in ../out/tab/joining-suite.log.
  Cutover at 03:32: 4173 runs player/start-city.sh (web/run.mjs with ADDON=../player, Clearview, the repo's .env); log ../out/serve.log.
  Live 4173 in headless Chrome: Clearview's title and styles, its loader shown at 11 ms and hidden at the first frame, no complaints, the Lantern in the hotbar. First frame 32.4 s cold, because the keyed relay fetches again what it had cached as refused without a key; then 7.6 and 7.7 s. `node check-city.mjs items` PASS.
  Codex then stopped 4174 and removed player/'s copies of the tab's files; prepare.sh only verifies the shared tab now.
  Not carried over from the player: its canvas drawn at 1.5 times the display. The device-pixel canvas planned above would bring clarity to every world.
  Measured for a faster start, not acted on: in 300 steps xget.rbxl reads 105 package files (30.1 MB), baseplate 102 and Clearview 135, 99 of them common to all three. The player's bundle list, a set of patterns, holds 97 files (8.2 MB) none of them read and misses 44 (5.3 MB) all three read, so a bundle, if any, should come from a measured list.

- Fable: picture clarity and GPU load, at the user's request on 2026-12-14: 4x MSAA in the scene and a scene scale steered by the GPU's measured frame time, installed in web/ at 03:54.
  Nine commits on main, 20ff0b3 to 95761e3, under engine/rook/crates/rook-render and web/draw/src/lib.rs:
  20ff0b3 makes the parts' pipelines again for the frame when the image table grows.
  698d179 draws the scene with four samples a pixel when asked (`Antialiasing::Msaa4`), Highlights, the depth effects and ViewportFrames included; tests in rook-render's tests/edges.rs.
  48ac91b runs the tone curve as a sum of ramps instead of a search.
  e0820ee draws the scene at a share of the target's size (`set_render_scale`, a quarter to one), stretched by the tone pass, the GUI still at the target's size.
  4264a66 steers that share by the GPU's own frame time (`adapt_render_scale`): timestamps around the frame, read once the GPU is done with it, the median of 30 frames against 0.85 of the budget to step down and 0.65 at the next step up to step up, in steps of a fourth root of two from 1 to 0.5. Without TIMESTAMP_QUERY nothing is measured and the scale stays 1.
  92fb1db: the `--bench` pass times read 0 ms on Metal in most frames, because a pass's end timestamp lands after a resolve recorded in the same encoder; they are now resolved after the GPU finishes the frame. Test `every_frame_times_its_main_pass`, red before.
  daa6a8b and 95761e3 turn both on in the web view, with the budget one game step (1/60 s).
  `View.stats()` gains, appended: `samples`, `renderScale`, `sceneSize WxH` and `gpuFrameMs` ("none" until measured). The draw interface (draw.d.ts) is unchanged.
  Published at 03:54: draw.js and draw_bg.wasm (SHA-256 of draw_bg.wasm starts d7e0c61752b93800, draw.js 2807efcc85557897). The four files before it are in draw-before/ (b2c7deae3ea253de). browser.wasm is unchanged (68832dbee52e7c4a).
  rook-render's own tests: 126 passed; `cargo clippy -p rook-render --all-targets` clean.
  Full `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` on the installed files: 26 of 26 PASS (look 5.4 ms a frame; perf 60 fps at 100% speed, step 1.7 ms; load by step 90 at 99% speed, 57 fps; pose worst step 0.11; manual first frame after 1566 ms). Log in ../out/tab/clarity-suite.log.
  4173 serves web/ without a cache, so the user's next reload draws with it.
  Next on my side, the device-pixel canvas, for every world. Interface changes, written here before I touch the shared files:
  draw: `View.resize(width, height, guiWidth, guiHeight)`, the canvas in device pixels and the GUI's layout in CSS pixels (rook-render's new `Renderer::set_gui_size`). Every length the game gives in pixels stays a GUI pixel: GUI quads and clips, outlines, CanvasGroups and ViewportFrames are drawn at the canvas's pixels, and lines kept a number of pixels wide and post effects' sizes follow the GUI.
  sim: a new `_density(devicePixelRatio)` export beside `_viewport`, which keeps CSS pixels, so small screen text is rasterized at the display's pixels. Older pages that never call it keep 1.
  play.js and worker.js: canvas at the device's pixels, the view and input in CSS pixels. A check at deviceScaleFactor 2 joins the suite.

- Fable: the device-pixel canvas, as planned above, installed in web/ at 04:29.
  Seven commits on main, bc4836e to 36f5b5c:
  bc4836e: rook-render's `Renderer::set_gui_size` lays the GUI out at a size of its own and draws it at the target's pixels.
  Quads, clips and outlines, CanvasGroups and ViewportFrames are drawn at the target's density; pixel_studs, post sizes and world GUI sizes follow the GUI.
  Tests in rook-render's tests/density.rs, red before.
  9efae56: rook-gui's font tests read `ROOK_ROBLOX_INSTALL`, as the engine does, so the folder of Roblox's packages Rook downloaded serves them.
  On a machine without a Roblox install they skipped before.
  0ba664b: rook-gui's `Gui::set_density` makes small screen text's masks at the display's pixels, each on a whole display pixel, outlines included.
  Fields start at 34 display pixels.
  Layout and every size scripts read stay in GUI pixels.
  Test `small_text_is_drawn_at_the_display_density`, red before.
  c4e96f7: `DataModel::set_density` passes it to the client's GUI.
  4ae467a: draw's `View.resize(width, height, guiWidth, guiHeight)`; 0 for the GUI's size means the canvas's own.
  draw.d.ts changes with it.
  2d94c98: the sim exports `_density`, added to link.py's list.
  36f5b5c: play.js sizes the canvas from the device-pixel box a ResizeObserver measures, so each canvas pixel is one of the display's.
  The game's viewport, GUI and mouse stay in CSS pixels; worker.js passes the density beside the view.
  The `sharp` query is gone.
  Add-ons read the game's size from `api.viewport()`, [width, height] in CSS pixels; Codex already moved player/planner.js to it.
  run.mjs takes SCALE, Chrome's device scale factor, because emulating one through the debugging port changes devicePixelRatio but not the pixels the page is drawn into.
  tab.mjs exports its PNG reader.
  New check `dense` (dense.luau): Chrome at scale 2, a 1000 by 600 window on the baseplate.
  The canvas must be 2000 by 1200 and the viewport 1000 by 600, a 100 by 50 frame must cover exactly 200 by 100 display pixels at (40, 40), and a press in the middle must land on the button drawn there.
  Red on the build before, with the frame on 100 by 50.
  Published at 04:29: draw.js, draw_bg.wasm, draw.d.ts and draw_bg.wasm.d.ts (SHA-256 of draw_bg.wasm starts e97339b7732bf0af, draw.js 88e3cd4a421714ae), and browser.js, browser.wasm and browser.wasm.gz (browser.wasm 966340668b40f9ff).
  The draw files before it are in draw-before/ (the clarity build, d7e0c61752b93800), the sim's in sim-before-dense/ (68832dbee52e7c4a).
  Rust tests on 36f5b5c: rook-render 128 passed, rook-gui 79 passed (with ROOK_ROBLOX_INSTALL set to Rook's packages), rook-engine 158 passed.
  Clippy finds nothing new on the three; the warnings it prints sit in rook-physics and rook-lua and were there before.
  Full `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` on the installed files: 27 of 27 PASS (look 4.5 ms a frame; perf 60 fps at 100% speed, step 1.3 ms; load by step 88 at 98% speed, 56 fps; pose worst step 0.11; dense PASS; manual first frame after 2509 ms).
  Log in ../out/tab/dense-suite.log.
  The manual check's first frame ranged from 1558 to 2509 ms over five runs of this same build, so that number is noise, not a change.
  4173 serves web/ without a cache, so the next reload draws at the display's pixels.
  Not changed: the native rook-client still lays its GUI out in physical pixels, so on a dense display its GUI is small.
