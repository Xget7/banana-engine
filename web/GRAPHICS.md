# Web graphics and runtime agreement

Goal: play arbitrary imported places in the web tab with their authored appearance and responsive controls.
Renderer code holds no place IDs, game-specific overrides or invented effects.

This file holds the agreement in force, the live build and an append-only log of claims.
The history before 2026-12-14 04:30 is in git: `git show 0b227e8:web/GRAPHICS.md`.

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

- The installed renderer uses `draw_bg.wasm` at `88c2bba4ba5a972d` and `draw.js` at `ce7855545acb15d3`.
- The installed simulation uses `browser.wasm` at `5757e2e7c104a7c3`, built from the animation, avatar, property and navigation parity commits.
- `graphics-before-animation/` holds the simulation it replaced, `browser.wasm` at `b529a0b5487ee800`.
- `graphics-before-solids/` holds the simulation before that, `browser.wasm` at `89c4ab012d189e43`.
- `graphics-before-parity/` holds an older one, `browser.wasm` at `624c8facb173f35c`.
- `graphics-before-blueprint/` holds the renderer it replaced, `draw_bg.wasm` at `d2b0173dc6be163b`.
- The shared suite log for this pair is `../out/banana/recovery-suite.log`.
- Restore all seven generated files together from `graphics-before-recovery/` for rollback.
  That backup contains simulation `ec8598fde45d37c5` and renderer `0e8c6aa1d3ba2844`.
- The private upload-draining renderer under `../out/render-lab/` is for measurement only.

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

- Fable, 2026-12-14: this file compacted to the agreement in force; the log before it is in git.
  link.py reads its exports from browser.rs, so `_profile` and `_density` style additions need no second list.
  The tests take their Chrome from `CHROME`, with the flags Linux needs for headless WebGPU (web/chrome.mjs), and `CHROME_SANDBOX=off` for a Chrome that cannot make a sandbox.
  check.mjs runs in two tiers, `--tier correct` and `--tier timed` (look, perf, load), runs the correct tier `JOBS` at a time, and ends with a tally line.
- Load experiment, 2026-12-14.
  Private builds under out/load-lab.
  Preserve View.frame and the wire format.
  Add View.stage to consume every delta without presenting an obscured frame during pending work, explicitly enabled in the lab.
  Draw the first frame, periodic previews, all settling frames and all visible frames normally.
  Check scene parity, CPU submit time and the existing renderer's optional GPU time separately.
- Local installation under test.
  Backup of all seven generated files in out/load-lab/before.
  Default play waits for initial content with progress and failure reporting.
  Decoder workers, covered-frame staging and versioned blocks remain disabled by default.
  No packet changes.
  Run the full shared suite after installing.
- Installed simulation ec8598fde45d37c5 and renderer d904027169e671a5.
  All 27 shared checks passed on the installed files (out/load-lab/browser-suite.log), including load by step 88, performance 60 fps at full game speed on the small place, and the manual loading/error test.
  The Node suite passed 79 tests, including actual WASM decoder overlap and byte equivalence.
  Focus emulation verified the 6 to 1 to 6 worker budget.
  See docs/web-load-results.md.
  Clearview replay median to initial settlement was 54.36 seconds for the control and 29.19 seconds with all experiments.
  Additional failed work and variable scene counts blocked promotion.
  The large map remains degraded in both modes.
- Harness maintenance, 2026-12-14.
  Codex is organizing the server and test scenarios and applying first-party lint and formatting checks.
  Keep existing URLs, packet layouts and add-on contracts.
  No generated build replacement or Rook edits.
- Render lab.
  Private replay feature only, outside live 4173.
  Capture exact scene packets once.
  Replay identical bytes without the simulation.
  Lock detail and scale, compare submitted frames with stage-only work and a smaller diagnostic target.
  No new wire fields or live renderer methods.
- Render replay verification, 2026-12-14.
  The private feature drains Rook uploads before each measured draw and keeps fixed detail and scale.
  The six Clearview runs matched all three visual checkpoints.
  The isolated series exceeded the timing spread limit and both fixtures had failed content jobs.
  No promotion or installed renderer change.
  See [the replay procedure](../docs/web-render-loop.md).
- Render lab integration on main, 2026-12-14.
  The replay harness uses the optional page path and Chrome process ID in `web/tab.mjs`.
  The live probe is opt-in through `web/checks/loading/bench.mjs`.
  No further changes to `web/tab.mjs`, `web/check.mjs`, `web/run.mjs`, `web/link.py` or the Git hooks are planned for this experiment.
  Keep the derived exports, Chrome selection, screenshot folder creation and two test tiers from main.
- Harness check, 2026-12-14.
  The server now resolves the public scenario names through web/server/runtime-files.mjs.
  The editor loads on 4173 with the updated add-on manifest.
  Tests using openTab can record a single tab to an absolute MP4 path in VIDEO.
  The sound test measures the audio queue against a real clock and now runs in the serial timed tier.
  The initial parallel run failed sound and standalone retries varied.
  With the same world and build paths, the original and updated code each played 119200 frames without a drop.
  The final runs passed 23 correctness tests and 4 timing tests.
  The module suite passed 80 tests with SIM set to the installed build.
  No generated simulation or renderer files were replaced.
- Private render diagnostics, 2026-12-14.
  Codex uses disposable lab pages and copies under out/render-lab for pass timestamps, queue and content attribution, paired experiments and full suite timing.
  Keep the original tiers and checks, installed builds, packet and game interfaces unchanged.
- CPU transport experiment, 2026-12-14.
  Private copies under out/packet-lab test sparse light and pose updates against every original packet in both recorded worlds.
  Only web/checks/packets and the experiment notes belong to this work.
  The installed wire protocol, engine sources, shared builds and GPU trials stay unchanged.
- CPU packet verification, 2026-12-14.
  The private WASM probe reproduced 2,528 packets across four tapes with identical canonical bytes.
  The Emscripten sender smoke test matched all 32 frames in Node.
  No shared binary replacement or GPU run for this experiment.
  See [the transport experiment](../docs/web-packet-lab.md).
- Web integration, 2026-12-14.
  Integrate the server, tests, graphics checks and scenario moves with their callers and the loading changes.
  In check.mjs start the Node suites with their own reporter so a parent test cannot corrupt the tally.
  In render-lab use the shared add-on loader for the optional Clearview scripts.
  The measured build and the installed files stay unchanged.
- Web integration follow-up, 2026-12-14.
  Integrate the shared formatting pass on the web scripts, scenario helpers and add-on fixture after the tests moved.
  Keep the existing renderer, simulation, runner tiers and derived export list.
- Linux runner, Claude, 2026-12-14.
  Touched Codex's rook-render with notice: 2d27147 shares one Vulkan instance between headless renderers (the loader crashed under parallel tests), e60d6f5 and 4a06f90 fix two tests that never ran or ran on timing.
  rook-content links libstdc++ on Linux (dbb950a), and the Linux tests drive chrome-headless-shell (7b7116d).
- Banana progressive entry and image quality, Codex, 2026-12-14.
  Notified the shared player owner.
  Add an optional progressive entry policy in play.js and loading.js, keep the full readiness gate and check it in the loading lab.
  Measure the installed renderer's sample count, LOD and scene resolution in Clearview before testing a private build.
  Extend the private test to bound pending presentations, keep consuming every packet, retain adaptive detail through stalls and test dense meshes against each pass's frustum.
  Test conservative coverage from solid opaque blocks in the current view, independently of shadows.
  Compare the same recorded packets with fixed full-resolution rendering before installation.
  Count presented frames separately from packets in the web meter.
  Accumulate simulation work across deferred draws so F2 shows gameplay rate.
  Publish the ordinary interactive renderer only after the private movement, progressive entry and mesh detail checks.
  Leave the new visibility experiment disabled and keep the installed simulation.
  Private tests verified partial entry, placement during streaming, walking after settlement and authored and generated mesh levels.
  Installed the ordinary draw build `0861f496e451b413` with unchanged simulation `ec8598fde45d37c5`.
  All 27 browser checks passed with four correctness workers and sequential timed checks.
  The small fixture ran at 60 fps and full simulation speed.
  See [the separate Clearview measurements](../docs/web-render-diagnostics.md#banana-interactive-player).
  The full-resolution floor left Clearview at 3.9 draws per second in the live probe.
  Revise the installation to keep the original resolution governor for normal play and make the floor available with `?play&sharp`.
  Keep the queue limit in both modes.
  Installed draw build `7207576a0101654b` with simulation `ec8598fde45d37c5` after verifying the live queue and walking through the sharp view.
  The intermediate full-resolution pair is backed up in `graphics-before-adaptive/`.
  All 27 shared checks passed again on the final pair, with the small fixture at 60 fps and full game speed.
- Cross-adapter Clearview measurement, Codex, 2026-12-14.
  Run isolated shader and geometry experiments and combinations against the same offline camera tape on the local Mac and the project's NVIDIA runner.
  Keep diagnostic variants separate from the installed renderer.
  Add an opt-in benchmark to the shared player meter with a local report download for other adapters.
  Use the existing simulation step and submission clock and leave ordinary sessions unchanged.
  Commit `4a7f80c` adds the private MAPLESS builds and diagnostic series.
  Identical sealed WebGPU builds on the M4 Pro and RTX 2060 produced different results, and the Mac gameplay gain did not repeat in reverse order.
  Keep the specialized shader opt-in.
  [Measurements and controls](../docs/web-render-diagnostics.md#cross-adapter-shader-experiments) include the missing content, image variation and interrupted Linux run.
  [Field testing](../docs/web-graphics.md#testing-on-another-gpu) uses `?play&benchmark`.
  A real Chrome download contained 15 seconds of submissions with no periodic performance posts.
  Rook's gate and the 132 renderer tests with the feature enabled passed locally.
  The shared web run passed 26 of 27 checks.
  The audio check failed on the previous checkout too and subsequently passed on this checkout with 119,200 frames and zero drops.
  The installed renderer and simulation were unchanged.
  All four timed web checks passed together on the final rerun.
- Six renderer experiments, Codex, 2026-12-14.
  Track hypotheses, ownership and paired controls in [the GPU board](../docs/tickets/GPU.md).
  Work in rook-render and private graphics builds only.
  Leave the live binaries and simulation interface unchanged.
  Measured each feature alone and in combination with matched WebGPU binaries on Metal and Vulkan.
  The [before and after results](../docs/tickets/GPU.md#measurements) cover submission, frame time, GPU passes and the control image differences on Linux.
  Held every experiment because the recordings are incomplete.
  No shared renderer or simulation output changed.
- GPU-004 follow-up, Codex, 2026-12-14.
  Measure voxel lighting work separately from scene rendering using private replay builds.
  Keep the shared renderer, simulation and defaults unchanged.
  The [60 FPS follow-up](../docs/web/clearview-frame-budget.md) includes the measured light pass, direct draw and LOD trials.
  Full-frame comparisons use separate private builds that finish pending lighting work before capture.
  Neither timed replays nor the installed player changed their lighting budget.
  Keep the experiments off because the world is incomplete and the target frame budget was missed.
- GPU-007 through GPU-010, Codex, 2026-12-14.
  Measure offline geometry preparation, spatial visibility, command reuse and transparent vertex work on private builds.
  Preserve packet compatibility, authored fidelity and the installed player.
  The opt-in streaming probe belongs in rook-scene content scheduling before relay requests, preserving explicit gameplay loads.
  [BananaEngine geometry results](../docs/web/bananaengine-geometry.md) cover the original and fresh captures, fixed-input latency and queue throughput.
  Keep these experiments opt-in.
  No shared renderer or simulation output changed.
- GPU-011 and GPU-012, Codex, 2026-12-14.
  Profile the live spawn camera, make pipeline omissions diagnostic only and test constant indices, early alpha exit and worker overlap in disposable copies.
  The [live results](../docs/web/bananaengine-gameplay.md#gameplay-on-both-backends) distinguish GPU windows, CPU draw time and actual draw gaps.
  Keep the shared player unchanged.
- GPU-013 and GPU-014, Codex, 2026-12-14.
  The [M4 Pro investigation](../docs/web/bananaengine-transparency.md) compares the same draw order with general and specialized fragment entry points.
  A separate flag limits writes to the changed span of sorted transparent instances.
  Both experiments retain the existing packet and player interface.
  No shared build files changed.
- GPU-015, Codex, 2026-12-14.
  The [sky visibility trial](../docs/web/bananaengine-transparency.md#sky-sampling) reads clamped voxels before selecting the exterior light.
  It passed replay image checks but missed the gameplay target.
  The installed player is unchanged.
- GPU-016, Codex, 2026-12-14.
  The [material projection trials](../docs/web/bananaengine-transparency.md#material-projection) specialize lit UV materials and bypass wedge projection on the organic file path.
  Private builds only.
  No live player or packet changes.
- GPU-017, Codex, 2026-12-14.
  [Opaque built-in shapes](../docs/web/bananaengine-transparency.md#opaque-built-in-shapes) can omit terrain shading in the private renderer.
  Use `FIXED_DETAIL=1` when building for the `WALK=1` loading benchmark.
  The shared player, wire format and adaptive defaults are unchanged.
- GPU-018, Codex, 2026-12-14.
  [Private WebGPU draw preparation and shadow caster filtering](../docs/web/bananaengine-geometry.md#cpu-visibility-and-shadow-receivers) in rook-render and graphics-check.sh.
  Shared player and packet format unchanged.
- GPU-020, Codex, 2026-12-15.
  Private distant geometry proxies and CPU draw preparation in rook-render.
  Compare private diffuse lighting and texture filtering with an explicit adaptive walk in the loading benchmark.
  Keep the shared binaries and simulation unchanged.
- CPU-021, Codex, 2026-12-15.
  The [loading experiments](../docs/web/bananaengine-gameplay.md#simulation-and-loading) cover prepared content, decoder workers and simulation scheduling.
  Live play can ask for the next due batch before drawing.
  Use `overlap=off` to serialize them.
  Keep the shared binaries and renderer protocol unchanged during validation.
- GPU-022, Codex, 2026-12-15.
  Private full-resolution distance trials with original foreground shading, replay comparisons and focused walks.
  No shared player or protocol changes.
- GPU-023, Codex, 2026-12-15.
  Private camera reprojection and temporal reconstruction in the visibility lab.
  Compare full canvas renders to half-scale scenes, with the GUI outside history.
  Keep the shared renderer, server and packet format unchanged.
- GPU-023, Codex, 2026-12-15.
  Test a second still-camera step in a private temporal build.
  Refine small objects and distant mesh selection in the camera pass only.
- UI-024, Codex, 2026-12-15.
  Remove the play controls hint and use the existing first frame timestamp in the tab runner.
- Camera occlusion, Codex, 2026-12-15.
  Compare hierarchical block coverage with the same dense mesh frustum tests, settled lighting and baked detail in private replay builds.
  Preserve shadow draws, LOD history and the installed player.
  The [72-view replay](../docs/web/visibility.md#matched-replay-results) saved 26.5% of camera triangles with exact RGBA and unchanged shadow counts.
  The recording has missing content.
- Browser occlusion rollout, Codex, 2026-12-15.
  Test the camera depth hierarchy and transparent fragment specialization against the ordinary renderer without a baked mesh bank.
  Plan to install the verified renderer with the existing simulation and restore the backup on repeated suite failure.
  The player interface, wire format and server remain unchanged.
  Installed draw `ddb5e0489d51432f` with simulation `ec8598fde45d37c5` in this checkout.
  All 27 shared checks passed in `../out/banana/occlusion-suite.log`.
  Port 4173 served a separate checkout at verification time.
  See [the matched replay and GPU probes](../docs/web/visibility.md#player-settings) for image equality, frame timings and missing content.
- Native Metal comparison, Codex, 2026-12-15.
  Replay the web packets offscreen on Metal and compare real pass timestamps with WebGPU.
  Test transparent material specialization in private builds before publishing any player change.
  Keep the simulation and wire format unchanged.
  Installed renderer `d492d16598f87357` with simulation `ec8598fde45d37c5` unchanged in this checkout.
  All 27 checks passed in `../out/banana/materials-suite.log`.
  Port 4173 was running from a different checkout.
  The [native replay](../docs/web/visibility.md#native-metal-replay) compares backend timings and pixels.
  The [web shader comparison](../docs/web/visibility.md#transparent-material-selection) matched all 72 images on the incomplete recording.
- 2026-12-15 13:49 ART · Codex · Test the web shader paths at full resolution, expose the rendering device's adapter to the opt-in benchmark and add a full-resolution gameplay option.
  Coordinating small changes to play.js and perf.js and a possible draw-only installation here.
  Simulation, packets and other checkouts stay unchanged.
- 2026-12-15 13:56 ART · Codex · Add an optional launch scale to tab.mjs for the full-resolution benchmark.
  Emulating 2x after navigation left Chrome's physical content box at 640 x 406.
- 2026-12-15 14:00 ART · Codex · Extend checks/loading/bench.mjs with WALK=native for camera motion at full render scale and adaptive mesh detail.
  Installed renderer `2d16ab7b5ed2bde7` and glue `fb7cb0b721ab0de2` with simulation `ec8598fde45d37c5` unchanged.
  All 27 checks passed in `../out/banana/browser-native-suite.log`.
  Port 4173 was serving another checkout.
  All 72 recorded views matched both controls in [browser shader testing](../docs/web/visibility.md#full-resolution-browser-shaders).
  The [full-resolution benchmark](../docs/web/benchmark.md) reported 160 of 160 measured frames at 1280 x 812 in the 2x display test.
  Concurrent builds preclude using that run for timing.
  Windows Direct3D 12 performance remains unverified.
- 2026-12-15 14:45 ART · Codex · Validate GPU depth filtering, projected mesh detail, transparent foliage and distance shading on the browser walk.
  Plan a draw-only installation here and append renderer diagnostics to View.stats, leaving simulation and packets unchanged.
- 2026-12-15 15:11 ART · Codex · Installed `draw_bg.wasm` at `0e8c6aa1d3ba2844` with glue `fb7cb0b721ab0de2` and unchanged simulation `ec8598fde45d37c5`.
  The intermediate renderer `3776b88e29675a53` darkened distant mapped surfaces and was replaced before the suite.
  All 27 shared checks passed in `../out/banana/detail-suite.log`.
  The [interactive detail walk](../docs/web/visibility.md#interactive-detail-in-large-worlds) uses an incomplete asset set.
  Port 4173 still points at a different checkout.
- 2026-12-15 15:17 ART · Codex · Installed the adaptive resolution update `baa9647b4a773a80` with unchanged glue `fb7cb0b721ab0de2` and simulation `ec8598fde45d37c5`.
  All 27 checks passed in `../out/banana/recovery-suite.log`.
  [Clearview gameplay](../docs/web/visibility.md#clearview-walk-on-apple-m4-pro) averaged 56.94 FPS at full resolution and 58.79 FPS with [adaptive resolution](../docs/web/visibility.md#adaptive-resolution-recovery).
  These runs had 103 failed requests and visible differences on distant surfaces.
  Windows performance remains unverified.
- 2026-12-15 15:37 ART · Codex · Compare the renderer on the running 4173 player with the tested LOD and material build on main.
  Plan a draw-only installation in the serving checkout after a successful walk, with the existing simulation and UI unchanged.
  The live player redirects ordinary play to a profile.
  Move interactive activation into play.js so profiles and imported worlds also use LOD and shaders.
  The compatibility change on 4173 will keep the existing profile redirect, add-on and editor sources intact.
- 2026-12-15 15:47 ART · Codex · Installed renderer `baa9647b4a773a80` with `draw.js` at `fb7cb0b721ab0de2` and the play.js startup fix in the checkout serving 4173.
  Simulation `ec8598fde45d37c5` is unchanged.
  The server returned matching bytes for all four files.
  All 27 browser checks passed in that checkout (`../out/banana/lod-suite.log`).
  Its rollback is the seven generated files and play.js in `graphics-before-lod/`.
  The first offline profile walk lacked 1,332 of 3,069 asset jobs, so its timing is not representative of the full world.
- 2026-12-15 15:49 ART · Codex · Repeated the profile walk with the main replay cache and missing profile responses from the serving checkout.
  The offline run `lod-profile-pair` still lacked 101 of 3,225 asset jobs.
  On Apple M4 Pro in Chrome, the 1280 × 813 walk averaged 58.21 FPS at full scale with a 22.8 ms p95 submission gap.
  The last frame had 3,215 mesh proxies, 12,982 instances using the distant shader and 706 camera occlusion rejections.
- 2026-12-15 19:53 ART · Codex · Investigating failed asset jobs in the standalone engine.
  Claiming the relay, replay diagnostics and content resolver on a topic branch with private simulation builds.
  The installed player reproduced 103 failed jobs out of 3,215 in Clearview and 50 out of 223 in the smaller world.
- 2026-12-15 21:19 ART · Codex · Extending the asset investigation to the load warning in web/play.js and the status in web/loading.js.
  Clearview showed 64 failed jobs at entry while the final counter reached 66.
  Updating the current total without changing the entry snapshot or reopening a dismissed warning.
- 2026-12-15 21:20 ART · Codex · Verified the [asset recovery and settled replays](../docs/web/content.md#december-15-recovery-check) in Chrome on macOS.
  Private simulation `3ab8e22a58faa9cc` with gameplay renderer `d2b0173dc6be163b` loaded all 223 small-world jobs and 3,149 of 3,215 Clearview jobs.
  The remaining 55 refused requests and 11 missing union geometries still count as failures.
  Both recordings matched all 72 native frames across fresh profiles with settled renderer `af25412612bb9355`.
  No shared build was replaced.
- 2026-12-17 Codex / BA-17 and BA-20.
  Assigned spatial query and service dispatch fixes separately.
  The API inventory reads the game identity member table and the same method resolution as the runtime.
  Probe comparisons use private build outputs.
- 2026-12-17 Codex / BE-102.
  TweenService damping and regression tests.
  BE-002, BE-100 and BE-101 have separate owners for pathfinding, collision groups and Instance methods.
  Simulation verification uses private outputs.
- 2026-12-17 Codex / BE-103.
  LogService history, structured messages and output isolation in rook-lua.
- 2026-12-17 Codex / BE-208.
  Logger identity and ancestor propagation in the BE-103 logging modules.
- 2026-12-17 Codex / BE-001.
  Differential cases for damping and structured output.
  Studio captures remain separate.
- 2026-12-17 Codex / BE-407.
  Verify BasePart pair filtering across WorldRoots after BE-100.
- 2026-12-17 Codex / BE-002.
  Verify navigation in WASM and correct the waypoint event index type.
- 2026-12-17 Codex / BE-227.
  Storage pagination snapshots, runtime cleanup and isolated integration probes.
- 2026-12-18 Codex / BE-001 integration.
  BE-101 owns Instance and styling, BE-107 owns Humanoid, BE-002 owns navigation.
  The integration owner verifies all three against synthetic server and client fixtures in private builds.
- 2026-12-18 Codex / BE-117.
  TextService shares the GUI font resolver and line layout.
  Verify local font metadata, bounds and failure paths with server and client scripts.
- 2026-12-18 Codex / BE-110.
  Terrain channel reads and writes in rook-lua use the shared terrain grid and invalidation path.
- 2026-12-21 Codex / BE-009.
  The paced walk check now retains errors from every frame in `web/play.js`.
  Two browser runs caught a mid-walk server error despite clean final frames.
- 2026-12-22 Fable / BA-122.
  The renderer draws work that waits for approval as a blueprint, in its own pass after the particles.
  `check.mjs` on the new renderer: walk, jump and fall fail on the BlockingUtility error in CorePackages, and `load` misses its speed on a busy machine.
  Three alternating `load` runs gave 88 to 90 percent for both renderers with the same simulation and cache.
- Engine parity, 2026-12-22: simulation `89c4ab012d189e43` installed.
  All 23 correct-tier checks pass with `ROBLOX_PACKAGES` set; without it the player has no controls and 11 fail on either build.
  The timed tier was not run, because the machine was busy.
  `checks/loading/partial.mjs` still fails on "placement during streaming", as it did on 6f0dc6a.
- Engine parity, 2026-12-23: simulation `5757e2e7c104a7c3` installed with the renderer unchanged.
  All 23 correct-tier checks pass.
  Against every stored Studio capture, differing rows went from 9875 to 8979.
  Timed tier: `sound`, `look` and `perf` pass.
  `load` straddles its 90 percent limit on every build: 88 to 90 for this one, 88 to 91 for the one it replaced and 89 to 90 for the base built on the same machine, alternating.
- Sun shadows, 2026-12-23: renderer `65a338da8829da3c` and simulation `4016528e2a115b6c` installed, built from 75615f3.
  Three cascades reach 600 studs, chosen by `LightingStyle` and `PrioritizeLightingQuality`.
  Compared by eye with new sharp Studio captures of one map from four cameras: shadow position, reach and edges match.
  All 23 correct-tier checks pass, and no stored Studio capture got worse.
  GPU frame at 1920x993 on the Mac, alternating builds on a map of 2304 parts: 8.8 to 9.3 ms, against 6.8 to 8.7 ms for the build it replaced, both at 60 frames a second and full resolution.
  Sampling the filter in a loop or behind branches cost 11 to 19 ms there, but almost nothing on an RTX 2060, so time shadow filters on the Mac.
  `load` gave 87 to 90 percent for this build and 88 to 89 for the one it replaced.
- Avatars, 2026-12-23: simulation `be6cf8836958dfa1` installed with the renderer unchanged, built from 8795ad3.
- Soft sun shadows, 2026-12-23: renderer `0d627fc489cb9abc`, built from ff3e4e6, and simulation `7d092914c542fc48`, built from 926f8c7, installed.
  The previous files are in `graphics-before-softsun`.
  Against Studio captures of the station map, the difference at 16:20 fell from 7.40 to 2.63 levels, and at 14:00 it rose from 3.74 to 4.08.
  Rotated casters, shadows on walls and other sun directions have no Studio capture yet.
  Against every stored Studio capture, differing rows went from 8936 to 8015 and none got worse.
  All 23 correct-tier checks pass, and `sound`, `look` and `perf` pass in the timed tier.
  GPU frame at 1920x993 on the Mac, alternating builds: 8.7 to 10.9 ms for both, at 60 frames a second and full resolution.
  `load` gave 89, 89 and 90 percent for this build and 88, 89 and 90 for the one it replaced, alternating.
- Vehicles, sensors and meshes, 2026-12-23: simulation `b32d95eec195f4c9` installed with the renderer unchanged, built from the tree of b5d9878.
  The previous files are in `graphics-before-vehicles`.
  Against every stored Studio capture, differing rows went from 8628 to 8217 and none got worse.
  All 23 correct-tier checks and all 4 timed ones pass, with `load` at 90 percent.
- Second lamp, sounds and vehicles, 2026-12-23: renderer `b3bf5107942b66fa` and simulation `0e6d176b0114d4dc` installed together, built from the tree of 2bbc1ca.
  The lighting data between them has a new field, so neither works with an older partner.
  The previous files are in `graphics-before-secondlamp`.
  In `Soft`, faces turned from the sun are lit by Studio's second lamp, and both ColorShifts tint their lights.
  With the sun at 16:20 and no shadows, the station's difference from Studio fell in all four views (15.9 to 11.6, 14.1 to 13.8, 19.6 to 14.1 and 20.8 to 12.1 levels, measured with the lamp at 0.36 of the sun).
  With shadows it changed by under 0.4 levels each way.
  Against the stored Studio captures the previous build was measured on, 20 traces improved and one got worse: `occupied_seats`, 62 to 66 rows, which an old bug hid.
  All 23 correct-tier checks pass, and `sound`, `look` and `perf` pass in the timed tier, with a frame at 5.6 to 5.8 ms for this lamp's build and for the one it replaced, alternating.
  `load` gave 85, 86, 85 and 89 percent for this build and 85, 86, 86 and 87 for the one it replaced, alternating on a busy Mac, all under its 90 percent limit.
- Seats, sandboxed scripts, sound effects and server-owned vehicles, 2026-12-23: simulation `325b31f1e673f9f8` installed with the renderer unchanged, built from the tree of 85f0ce5.
  The previous files, simulation `667e013c6d7cef6d` from another session, are in `graphics-before-sandbox`.
  Against every stored Studio capture, 6 traces improved and none got worse, measured before the last chorus and compressor changes.
  Those two were replayed on the sound captures only: `effect_shapes` went from 35 to 25 differing rows and no sound trace got worse.
  An older single measurement of the explosion sound is now within 31 percent for the compressor, where it was within 18.
  All 23 correct-tier checks pass on this build, and `sound` and `perf` pass in the timed tier.
  `look` passes at 6.5 ms and `load` fails at 88 percent under its 90 percent limit, both measured on the build before the last two sound changes.
  A VehicleSeat still does not turn the legacy hinges joined to it, which Studio does.
- Default sky and Ground, 2026-12-23: renderer `2ccc4a2fcfcb90fa` and simulation `b15e9f8b47e7229a` installed together, built from the tree of ab2d366.
  The lighting data between them has a new field, so neither works with an older partner.
  The previous files are in `graphics-before-sky`.
  On the four arena views at 14:00 the mean difference from Studio fell from 6.69 to 4.45 levels in `Soft` and from 6.87 to 4.61 in `Realistic`.
  The sky's colors are a table fitted to Studio pictures between 7 and 17.5, and fade to the old sky outside those hours.
  Ground's darker map is a fitted factor whose cause is not known.
  Legacy materials still repeat at one size, where Studio repeats Concrete and Slate 4 times larger far away than close up.
  Tests of the changed crates and all 23 correct-tier checks pass, and `sound`, `look` and `perf` pass in the timed tier, with a frame at 6.6 ms.
  `load` gave 89 percent, under its 90 percent limit.
- Seat driven hinges and distance textures, 2026-12-23: renderer `77febc155215d33b` and simulation `84a5d7cd5abce308` installed together, built from the tree of 6cd1039.
  The previous files are in `graphics-before-seat-drive`.
  Concrete, Slate and CorrodedMetal colors blend to a second, larger scale with distance.
  Studio pictures confirm the scales of Concrete and Slate, and CorrodedMetal's is inferred.
  The mean difference from Studio on the arena views stays at 4.46 levels in `Soft` and 4.61 in `Realistic`.
  A VehicleSeat drives the `Rotate` joints of its assembly: library bike 5602872985 moved 0 studs before and 242 after in the same run, and its speed has not been compared with Studio.
  Bike 187733249 still loses its front wheel, because a hinge between turned faces is refused where Studio makes it.
  Tests of the changed crates and all 23 correct-tier checks pass, and `sound`, `look` and `perf` pass in the timed tier, with a frame at 5.9 ms.
  `load` gave 88 percent, under its 90 percent limit.
- Rusted roofs and turned hinges, 2026-12-23: renderer `a65160431c6c0bf8` and simulation `d89932d6a1fe8653` installed together, built from the tree of 5246660.
  The previous files are in `graphics-before-roofs`.
  CorrodedMetal's color map is darkened by a fitted factor whose cause is not known, like Ground's.
  Its far scale now fades in over 125 studs, fitted to Studio pictures at five heights, and Granite has a far scale fitted to one picture.
  The mean difference from Studio on the arena views fell from 4.46 to 4.35 levels in `Soft` and from 4.61 to 4.49 in `Realistic`.
  Hinge and motor surfaces join at any turn about the face normal, as Studio does, so library bike 187733249 keeps its front wheel and drives.
  Tests of the changed crates, all 23 correct-tier checks and all 4 timed checks pass, with a frame at 6.1 ms and `load` at its 90 percent limit.
- Gamma 2 color maps, 2026-12-23: renderer `9fdb30df9747e8db` and simulation `59f4d409b843db0b` installed together, built from the tree of 5340388.
  The previous files are in `graphics-before-gamma`.
  Built-in color maps keep gamma 2 values, average and filter them as stored, and the shader squares the sample, as Studio's shader pack does.
  This replaces the fitted factors of Ground and CorrodedMetal.
  The mean difference from Studio is 2.25 levels over 46 material pictures, against 7.27 with no correction, and 3.81 over 16 terrain pictures, against 8.89 in the previous build.
  On the arena views it fell from 4.35 to 4.09 levels in `Soft` and from 4.49 to 4.14 in `Realistic`.
  Grass is about 8 levels darker than Studio, cause unknown, and CrackedLava lacks its emissive map.
  MaterialVariant and SurfaceAppearance maps are still read as sRGB, and the 2022 set is not compared with Studio.
  Tests of the changed crates and all 23 correct-tier checks pass, and `sound`, `look` and `perf` pass in the timed tier, with a frame at 5.7 ms.
  `load` gave 88 percent, under its 90 percent limit.
- Load stall, 2026-12-23: simulation `954f19839b4889b9` installed with the unchanged renderer `9fdb30df9747e8db`, built from the tree of ecf7adc.
  The previous files are in `graphics-before-load`.
  A restyle rescans the audio Wires only when a write touches them, instead of on every write.
  Over three alternating pairs on the Mac, the game ran at 96 to 100 percent speed while loading, against 87 to 91 percent before, and the longest step fell from about 280 ms to about 100 ms.
  It also works a cylinder's contacts out again once it has turned, reports no hinges on a destroyed VehicleSeat and hops 4-stud steps in paths.
  Tests of the changed crates, all 23 correct-tier checks and all 4 timed checks pass.
- Tone curve and terrain color, 2026-12-24: renderer `e779debb73433ac8` and simulation `f48d1cc8f12d5d5e` installed together, built from the tree of 01d4316.
  The previous files are in `graphics-before-tone`.
  The default tone curve has the form that Studio's composition shaders take, fitted to white in Studio within 0.42 levels.
  Terrain color maps round their chroma to 5 bits, which is an inference from pictures: Concrete comes out about 4 levels too green and Rock misses by 3 to 4.
  CrackedLava glows by its emissive mask.
  The mean difference from Studio fell from 4.09 to 3.64 levels on the arena in `Soft`, from 4.14 to 3.45 in `Realistic`, from 2.25 to 1.74 over 46 materials and from 3.81 to 3.07 over 16 terrain pictures.
  Terrain Grass is about a quarter too dark, and uploaded maps are drawn lighter than in Studio, which converts them.
  A parked car stays still on a large floor, where it drifted up to 2 studs per second.
  Tests of the changed crates, all 23 correct-tier checks and all 4 timed checks pass.
  The server timing test `a_flood_of_messages_costs_a_bounded_time` failed once at 506 ms against its 500 ms limit while other builds ran, then passed ten of ten runs at 193 to 338 ms.
- Animation loading and seats, 2026-12-24: simulation `7ad1e58132d1bc1f` installed with the unchanged renderer `e779debb73433ac8`, built from the engine tree of 973bd8e.
  The previous files are in `graphics-before-poses`.
  A loaded animation's temporary model is discarded without journal entries.
  Over three alternating pairs on the Mac, the longest step while loading fell from 108 to 115 ms down to 59 to 70 ms, and the game ran at 100 percent speed instead of 96.
  Signals of a script resumed during content delivery fire once instead of twice.
  Bodies are no longer held to 400 studs per second, and a rigid aligner still is.
  `Seat:Sit` seats a Humanoid on a disabled seat.
  Tests of the changed crates, all 23 correct-tier checks and all 4 timed checks pass.
- Service, sound and mesh fixes, 2026-12-24: simulation `5889d064920dbfbe` and renderer `1680fcb1bada99ba` installed together, both built from 564f946.
  The previous files are in `graphics-before-services`.
  The simulation carries every engine commit since 99ae0c7.
  Tests of nine crates, clippy, docs, all 23 correct-tier checks and all 4 timed checks pass, and two bikes drive.
  Playback and loop regions of a Sound have no Studio capture yet.
- Spawn fall, test source and waveform fixes, 2026-12-24: simulation `631c9f5a4eb57b70` and renderer `0715fb273e1176df` installed together, both built from 725ec84.
  The previous files are in `graphics-before-spawnfall`.
  Against Studio captures of avatar states, physics, services, meshes and sounds, no row got worse: limb collision states differ in 7 rows instead of 9 on each side, and waveforms in 2 instead of 5.
  Tests of nine crates, clippy, docs, all 23 correct-tier checks and all 4 timed checks pass, and two bikes drive.
- Loop region and approval fixes, 2026-12-24: simulation `cf25bc325cefd17a` installed with the renderer unchanged, built from 54fdf21.
  The previous files are in `graphics-before-loopwrap`.
  New Studio captures of Sound regions and InsertService approvals now match, except one client row where the end of a sound is seen one frame apart.
  Tests of ten crates, clippy, docs, all 23 correct-tier checks and all 4 timed checks pass, and two bikes drive.
- Fluid drag and saved CFrame fixes, 2026-12-24: simulation `2fdb21446d7aa12e` installed with the renderer unchanged, built from the engine tree of 710113c.
  The previous files are in `graphics-before-fluid`.
  Fluid drag now pushes each surface triangle: the captured fluid sensors differ from Studio in 14 rows instead of 33 on each side, and the fluid matrix in 7 instead of 9.
  CFrame attributes near an axis are saved exactly.
  Tests of the changed crates and lint pass, no captured fluid row got worse, and a furnished house opens and draws right.
- Custom sort fix, 2026-12-24: simulation `8c1d21f6782011d3` installed with the renderer unchanged, built from f5f77fc.
  The previous files are in `graphics-before-sort`.
  A layout keeps its last custom order when its sort function raises, as the Studio capture `studio-queue-5/input` shows.
  The short check passes and a furnished house opens and draws right.
- Realistic lamps, sky light, sun and haze, 2026-12-24: simulation `7dbb7cceadbe8f73` and renderer `d09a1f00e1ca12f9` installed together, built from 2b354e9.
  The previous files are in `graphics-before-light`.
  With `LightingStyle` Realistic, lamps that cast no shadows light each pixel with a highlight and leave faces turned away dark.
  Mean error against Studio's pictures of the lamp house, out of 255: porch 3.45 instead of 14.32, inside 3.68 instead of 19.56, above 2.90 instead of 4.22, shadow 2.42 instead of 5.00.
  The lamp formula is fitted to those pictures, and spot and surface lights have none yet.
  Lamps that cast shadows still use the voxels, and a wide panel inside the plain house is lighter than Studio's.
  The starter world now has the sun, sky, haze, bloom and Realistic style of that house.
- Studio parity fixes, 2026-12-24: simulation `d87761b4b61438e2` and renderer `ceb9a80d102cb06a` installed together, built from the engine tree of 8b73f6d.
  The previous files are in `graphics-before-parity`.
  Unanchored parts float in Terrain water, a spinning ball curves, EditableImage mixes pixels with Studio's arithmetic, clients build R15 rigs, and paths, scrolling under a UIScale, virtual clicks, waveforms and AudioPlayer AutoPlay follow Studio.
  No ticket got worse over 93 saved Studio sets.
  Tests of the changed crates, the timing tests, lint and the correct-tier browser checks pass, and a furnished house opens and draws right.
- Sky light in a house, far ground and more Studio parity, 2026-12-24: simulation `c4b0f535aee6ed67` and renderer `55215a8a6c914911` installed together, built from the engine tree of 03eda6d.
  The previous files are in `graphics-before-sky`.
  Posts and door jambs no longer stop the sky's light, and a wall seen through one window takes less of it; the quarter weight is fitted to the house pictures.
  The sky's reflection fades with depth, as Studio's part shaders do.
  Mean error against Studio's pictures, out of 255: plain house inside 4.88 instead of 9.60, its porch 2.42 instead of 3.00, far ground 1.13 instead of 1.70.
  Beams are still darker than Studio's, the near ground is about 4 levels darker in far views, and the light under the middle of a roof 60 studs up fell to 0.06 where Studio measures 0.14.
  A client keeps its copy of an instance that leaves its view, a key's InputObject has the mouse position, and a ScreenGui lists its objects by their visibility at the last layout.
  No ticket got worse over 98 saved Studio sets.
- Winches and ground controllers as in Studio, 2026-12-24: simulation `bd443c50cc50bc9a` installed, built from the engine tree of 726d9d4.
  The renderer stays `55215a8a6c914911`, and the previous files are in `graphics-before-winch`.
  A winch slows down near its target by its responsiveness, and a GroundController lifts, holds, grips and balances its root as measured.
  Studio's adaptive stepping still makes its winch and its catch of a fast fall differ, and a root rising faster than 10 studs a second is left free.
  No ticket got worse over 98 saved Studio sets, and the house picture is identical.
- Text density, 2026-12-24: `play.js` sends the display's own pixel ratio, so a player area with a fraction of a CSS pixel no longer changes the width of text.
  The simulation and renderer stay the same, and the previous `play.js` is in `graphics-before-winch`.
- SpotLight and SurfaceLight, 2026-12-24: simulation `d2d63667d70b99a8` and renderer `ee22dd1a23199652` installed together, built from the engine tree of 505dc6d.
  The previous files are in `graphics-before-spots`.
  Both parts carry the shape of a lamp's face, so they must change together.
  With `LightingStyle` Realistic, a spot's cone and a surface light's face follow curves fitted to Studio's pictures, and a lamp with a long Range is no longer cut off near 110 studs.
  Mean error against Studio's pictures from above, out of 255: spot 60 1.05 instead of 2.05, spot 120 1.64 instead of 10.24, surface 90 2.01 instead of 9.71, surface 180 3.79 instead of 26.40.
  Lamps that cast shadows still use the voxels, with an error of 50, and Studio's SmoothPlastic floor is brighter near a PointLight.
- Overlapping parts, 2026-12-24: simulation `016ae39454327600` installed, built from the engine tree of 5af7407.
  The renderer stays `ee22dd1a23199652`, and the previous files are in `graphics-before-overlap`.
  A body that a script makes, unanchors or moves into another one is separated on the first step to 0.05 studs, as Studio does.
  Two free parts of unequal mass share the move differently from Studio, and stacks of 20 or more parts keep some overlap.
  No ticket got worse over 102 saved Studio sets, and the house picture is identical.
- Pairs that keep their overlap, 2026-12-24: simulation `adbf943c3ffc7c4d` installed, built from the engine tree of 2f8d445.
  The renderer stays `ee22dd1a23199652`, and the previous files are in `graphics-before-eased`.
  A pair being separated keeps its own depth and stops where Studio stops, two overlapping characters part, and the parts keep their spin.
  The move is shared by mass to the power -0.3, and a sleeping partner stays where it is.
  Over 105 saved Studio sets three rows got worse, in BE-004 and the resting overlap, by rounding far from the origin, and the house picture is identical.
- Shadows of Realistic lamps, 2026-12-24: renderer `25db28b00bea727d` installed, built from the engine tree of 6a60d49.
  The simulation stays `adbf943c3ffc7c4d`, and the previous files are in `graphics-before-lamp-shadows`.
  With `LightingStyle` Realistic, the 8 lamps with `Shadows` on nearest the camera cast shadows with a hard edge, as Studio's PointLight does.
  Mean error against Studio's two pictures of a PointLight beside a post, out of 255: 4.7 instead of 50.2 and 2.0 instead of 32.5.
  A shadowed SpotLight or SurfaceLight has no Studio picture yet, and the limit of 8 is Rook's own choice.
  The house with 8 such lamps stays at 59 frames a second or more, and a house without them draws the identical picture.
  With 8 casters turning, the house ran at 60 frames a second in two runs, and a room of 4,900 parts at 60 in four runs and 53 in one.
- Loading many parts, 2026-12-24: simulation `b9fe9341d2c47974` and renderer `e3925cdd132fd895` installed, built from the engine tree of 071987e.
  The previous files are in `graphics-before-join-load`.
  A place that joins its parts on load no longer reads every earlier joint again for each new one: 10,000 parts close together start in 2.3 seconds instead of 31, and 20,000 in 2.7.
  A SurfaceGui or BillboardGui takes the light of a lamp added after it.
  No ticket got worse over 111 saved Studio sets, and the house picture is identical.
- Remote events in order, 2026-12-24: simulation `06ff04d420025a28` installed, built from the engine tree of eaa2d1b4.
  The renderer stays `e3925cdd132fd895`, and the previous files are in `graphics-before-remote-order`.
  A remote event reaches a client between the instance changes around it, as Studio does.
  No ticket got worse over 112 saved Studio sets, and the house picture is identical.
- Clearview start, 2026-12-24: simulation `c180f22a1a6bfcef` installed, built from the engine tree of 91e12922.
  Freeing a client copy scanned every reference in the place; references are now kept by holder and by target, and audio Wires are found by class.
  Clearview over 240 steps, two alternating runs each: 24.3 and 26.6 fps with a worst frame of 159 ms, against 8.0 fps and 3.7 s for `06ff04d420025a28`.
  Porch picture identical; `check.mjs --tier correct` 23 of 23; 7 Studio sets, 0 worse.
- Studio batch 10, 2026-12-24: simulation `ad43ca22472aa441` installed, built from the engine tree of 6a0a5642.
  The renderer stays `e3925cdd132fd895`, and the previous files are in `graphics-before-batch10`.
  A sliding part no longer catches on the seam between two level floors, and animation tracks, services, characters and platform calls answer as Studio does in more cases.
  A change a script makes in `CharacterAdded` is announced once.
  No ticket got worse over 114 saved Studio sets, the porch picture is identical and `check.mjs --tier correct` passes 23 of 23.
- Studio batch 11, 2026-12-24: simulation `2c9ee39a9ff5354f` installed, built from the engine tree of e7f78be0.
  The renderer stays `e3925cdd132fd895`, and the previous files are in `graphics-before-batch11`.
  Events queued for a remote arrive inside `Connect`, remote tables are copied as Studio copies them and a cyclic one is refused, and chat, asset, editable and service calls answer as Studio does in more cases.
  No ticket got worse over 117 saved Studio sets, the porch picture is identical and `check.mjs --tier correct` passes 23 of 23.
- Studio batch 12, 2026-12-24: simulation `bdfa365a0428fe44` installed, built from the engine tree of b82397d7.
  The renderer stays `e3925cdd132fd895`, and the previous files are in `graphics-before-batch12`.
  A moving and spinning cylinder is pushed and slowed by air as in Studio, a layout's custom sort asks its function in Studio's order, a server lays out its GUI only when a script reads it, and `ScriptContext.Error`, `ItemChanged`, `TagAdded` and `TagRemoved` fire.
  No ticket got worse over 120 saved Studio sets, the porch picture is identical and `check.mjs --tier correct` passes 23 of 23.
- Night sky and soft lamp shadows, 2026-12-24: simulation `881c2015cdd14758` and renderer `a7832348762ed485` installed, built from the engine tree of 861e9e33.
  The previous files are in `graphics-before-batch13`.
  The default sky takes Studio's two colors for each hour and draws the moon and the stars; the night views differ from Studio's by 1 to 2 levels out of 255 on average.
  With `LightingStyle` Realistic, up to 32 lamps cast shadows, with soft edges.
  Mean error on three Glasswake views at 17:40, per color channel: 6, 7, 7 instead of 8, 9, 9; 10, 10, 9 instead of 12, 13, 11; 5, 6, 6 instead of 11, 13, 10.
  A camera that a script holds still is drawn where the script put it.
  Glasswake with its lamps on runs at 60 fps, and Clearview over 240 steps, three alternating runs each, at 23.5 fps on average against 24.7, inside the spread between runs.
  No ticket got worse over 125 saved Studio sets, and `check.mjs --tier correct` passes 23 of 23.
- Light by the hour and Studio batch 13, 2026-12-24: simulation `04566bcdcac0b76d` and renderer `17c63c12a31572e2` installed, built from the engine tree of 016a864f.
  The previous files are in `graphics-before-batch14`.
  The sun's and the moon's light follow Studio's table of colors by the hour, whatever the latitude; at 17:40 it is nearly white and a fifth of what Rook drew.
  With `LightingStyle` Realistic, the ground stops the light that comes from below the horizon.
  An AnimationConstraint holds its parts, DataStore budgets start and refill as in Studio, a path end moves off a refused material, and GUI, text, localization and catalog calls answer as Studio does in more cases.
  No ticket got worse over 132 saved Studio sets, `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at 24.2 fps in two runs, as before.
- Studio batch 14, 2026-12-24: simulation `92086138400ed2df` installed, built from the engine tree of 253261ce.
  The renderer stays `17c63c12a31572e2`, and the previous files are in `graphics-before-batch15`.
  Bound calls check their arguments in the order and with the messages of Studio, and terrain, navigation, input and script calls answer as Studio does in more cases.
  Over 152 saved Studio sets one ticket looks worse, `scripts` BE-297, whose capture is spoiled; its clean capture `pointer-clean` has no differing row.
  `check.mjs --tier correct` passes 23 of 23, Glasswake runs at 60 fps, and Clearview at 25.5 fps in two runs against 22.9 before, inside the spread between runs.
- Studs in relief, 2026-12-24: simulation `85834e7498812be0` and renderer `eef1476027981cbb` installed, built from the engine tree of aeec4d05.
  The previous files are in `graphics-before-studs`.
  Studs, inlets, the weld lattice and Universal take their relief from the normal strip of the install, so lamps and the sun light their edges as in Studio.
  Over four blocks with one pattern each, the mean error against Studio fell from 14, 10, 11 to 5, 5, 6 of 255 behind them and from 7, 5, 5 to 2, 2, 2 up close.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at 23.2 fps in two runs against 21.2 before, inside the spread between runs.
- Older places' lighting and Studio batch 15, 2026-12-24: simulation `8f9e53c61b947351` installed, built from the engine tree of d7588ea1.
  The renderer stays `eef1476027981cbb`, and the previous files are in `graphics-before-batch16`.
  A place saved before `LightingStyle` changes its Lighting once on opening, as Studio does: style, quality, `Brightness`, exposure, and the Retro tone curve with a Bloom where Studio adds them.
  Over three views of Glasswake saved the old way, the mean error against Studio fell from 19, 18, 17 to 7, 10, 8 of 255, from 25, 27, 23 to 13, 18, 15 and from 21, 20, 19 to 10, 12, 10; places with the new properties draw as before.
  Over 162 saved Studio sets two look worse: `buoyancy` by one row, the price of the terrain contact skin, and the sound levels of `media-animation`, by 0.01 in a replay in real time on a loaded machine.
  400 parts falling on terrain take 2.2 s of processor for 20 s of play against 2.1 s before.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at 20.9 fps in two runs against 21.6 before, inside the spread between runs.
- Lamps past thin parts in Soft, 2026-12-24: renderer `861a673154bf0f14` installed, built from the engine tree of the commit before this record.
  The simulation stays `8f9e53c61b947351`, and the previous files are in `graphics-before-lamp-blockers`.
  A light voxel stops the share of the light that its parts stop in Studio, for lamps with `Shadows` and for the sun, instead of all or nothing.
  Over six scenes with one part each, the mean error against Studio fell from 11 to 39 of 255 down to 6 to 7; over the three old views of Glasswake it fell from 7, 10, 8 to 6, 8, 7, from 13, 18, 15 to 8, 10, 10 and from 10, 12, 10 to 5, 6, 6.
  The five views in Realistic and twelve views of the house keep their error, within 1.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at 24.2 fps in two runs against 22.8 before, inside the spread between runs.
- Studio batch 16, 2026-12-24: simulation `b4a6c701ac28d800` installed, built from the engine tree of 9eff0e47.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch17`.
  A generated R15 Humanoid gets its six body scale values, a path stays on a clear walk instead of a cheap link, a custom sort is called for a child added and destroyed in the same step, and virtual mouse, touch and held actions answer as Studio does in more cases.
  No ticket got worse over 165 saved Studio sets, `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at 23.4 fps in two runs against 23.1 before, inside the spread between runs.
- Studio batch 17, 2026-12-25: simulation `409e2ddfa1e9d0af` installed, built from the engine tree of 319cf0df.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch18`.
  A color becomes the BrickColor that Studio picks, a sound whose file is already loaded reads loaded in the write of `SoundId`, a CustomEventReceiver keeps its last value, a lookup by name goes past a hidden service, and animation and tween calls check their arguments as Studio does in more cases.
  No ticket got worse over 176 saved Studio sets, `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 59 to 60 fps, and Clearview at 22.8 fps in two runs against 22.6 before, inside the spread between runs.
- Studio batch 18, 2026-12-25: simulation `942dc70c23bb75a3` installed, built from the engine tree of e2f32782.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch19`.
  A closed mesh with flat faces collides on its own surface, an R15 body and what it wears rescale when a script writes a scale, a jump rises as high as in Studio, a chain of deferred work stops after 80 links, and a module that failed does not run again.
  Over 198 saved Studio sets one looks worse, `fall/jump-repeat` BE-029: the default jump now peaks at 7.307 studs as in Studio instead of 7.532, but R6 at a gravity of 60 peaks at 15.088 where Studio reads 15.265, which Rook gave before.
  A method call on an instance costs up to 48 ns more, near the noise of the measure.
  `check.mjs --tier correct` passes 23 of 23, Glasswake runs at 60 fps, the porch at 60 fps in five alternating pairs of runs on a loaded machine, and Clearview at a median of 22.1 fps in five runs against 22.4 before, inside the spread between runs.
- Studio batch 19, 2026-12-25: simulation `cae97357f5678303` installed, built from the engine tree of bb3c12d5.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch20`.
  CFrame products, inverses and object space round as in Studio, a model turned many times in place stays there, HandleAdornments, Handles and ArcHandles under PlayerGui fire their mouse events, and a value that is no number is stored as 0 in a number property.
  No ticket got worse over 207 saved Studio sets but the sound levels of `media-animation`, by one row; the same levels move by 0.01 between runs of one build.
  `PivotTo` on a model of 200 parts costs about 12 % more, some 0.1 microseconds a part, in a debug build.
  `check.mjs --tier correct` passes 23 of 23, Glasswake runs at 59 fps, the porch at 58 and 59 fps against 60 before on a loaded machine, and Clearview at a median of 23.9 fps in three runs against 23.4 before, inside the spread between runs.
- Studio batches 20 and 21, 2026-12-25: simulation `317092122941ba22` installed, built from the engine tree of 5aaf783b.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch21`.
  A part that lands rests as deep as in Studio, a steering VehicleSeat holds its inner wheels, a rocket carries its weight before it pushes, a Humanoid that stands up can sit elsewhere at once, a GUI object under a virtual cursor gets its hover events, and remotes, services and `LoadAnimation` answer wrong calls as Studio does in more cases.
  No ticket got worse over 215 saved Studio sets: `adornment-late` BE-408 counts one more row only because its capture holds two Studio sessions that disagree on a `MouseEnter`, and the replay compares with the first; `virtual-hover` goes from 50 different rows to 0.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at a median of 24.3 fps in four runs against 24.6 before, inside the spread between runs.
- Studio batch 22, 2026-12-25: simulation `93a270e4e1d4a883` installed, built from the engine tree of db9926ea.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch22`.
  An open bowl made by a script keeps its hollow under Default fidelity, a GUI object taken out of its GUI keeps its last place, a heavy character gains speed as in Studio, a keyframe pose is packed as in Studio, and a path that starts on a link entry has no Custom waypoint.
  No ticket got worse over 223 saved Studio sets.
  `CreateMeshPartAsync` on an open convex surface now takes 240 to 640 ms under Default fidelity against 1 to 20 ms before, about what an open wavy surface took already; a place that is loaded does not go through it.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at a median of 23.4 fps in three runs against 22.9 before, inside the spread between runs.
- Studio batch 23, 2026-12-25: simulation `cf0333805698e4ee` installed, built from the engine tree of 720f36c5.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch23`.
  `Humanoid.Touched` fires and reports the floor a humanoid stands on, a rig built with AnimationConstraint animates and solves as a Motor6D one, an IKControl works anywhere under its rig, and the pivot of a model without a PrimaryPart follows the rules of Studio.
  No ticket got worse over 244 saved Studio sets.
  The branch searched every read model pivot on each change of the world, some 28 ms a frame with 2000 models and 2000 changes; 720f36c5 searches them only when an instance changes parent, and the same scene costs what it did before.
  `check.mjs --tier correct` passes 23 of 23, Glasswake and the porch run at 60 fps, and Clearview at a median of 23.7 fps in three runs against 23.6 before, inside the spread between runs.
- Studio batch 24, 2026-12-25: simulation `7f50c0deafa0e8c4` installed, built from the engine tree of 6e3b675b.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch24`.
  A Humanoid changes state and fires its events at the end of the frame as in Studio, floats by the buoyancy of its parts, and spawns at the center of a small SpawnLocation; a bouncing part leaves the floor at its rebound speed in the same step, two sunk parts split by mass, a written `Transform` waits for the next physics step, a path is occluded by what shares the cell of a waypoint, and the meshes of a wrap cage load through the content loader.
  Over 274 saved Studio sets seven tickets count more different rows.
  `ik-weight2` BE-107 goes from 41 to 50, because the joint did not move before and its weight curve is still missing.
  `sweep-rules3` BE-409 goes from 1 to 3 on a threshold of 0.5, `sweep-rules2-motion` BE-402 from 0 to 1 on which body part touches first, and `terrain-navigation_wedge` BE-026 from 3 to 4 on a box of 3.99 studs over a hole of 4.
  `sweep-rules-characters` BE-402 goes from 7 to 8 on a row that Studio itself does not repeat, `physics-overlap-load` BE-407 from 137 to 138 by chance, and `physics-rest` BE-004 from 551 to 553, whose cause is still open.
  `check.mjs --tier correct` passes 23 of 23, and Clearview runs at a median of 23.7 fps in three runs against 23.5 before, inside the spread between runs.
  The porch runs at 60 fps, and so does Glasswake in four of five runs; the fifth gave 51 fps, with a mean simulation step of 1.7 ms against 1.4 to 1.5 in the others.
- Studio batch 25, 2026-12-25: simulation `67383023c48899aa` installed, built from the engine tree of 157f29b8.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch25`.
  Rock, Slate, CrackedLava, Basalt and Ice terrain shift their vertices by the size measured in Studio, a fallen R6 ends on the floor instead of under it, and an IKControl follows its weight.
  CFrame, Vector3 and part angles round as in Studio, and the less common members of the datatypes exist, `utf8.graphemes` and `coroutine.finally` among them.
  Over 306 saved Studio sets one ticket counts one more different row: `fall_support-after` BE-402 goes from 11 to 12, because the fallen R6 changes to Running where Studio has Freefall.
  The mesh cuts of BE-024 stay out: with them, boxes at rest on a hollowed `PreciseConvexDecomposition` mesh sank.
  When the camera moves, the files still loading are ranked 8,192 waiting parts a frame; Clearview ranked 334,134 at once, some 45 ms each time.
  Its first 240 steps run at a median of 34.5 fps in three runs against 23.9 with the same engine without that change.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
- Studio batch 26, 2026-12-25: simulation `0f6b73fe00ff6984` installed, built from the engine tree of 3c363b36.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch26`.
  A box rests on a flat face with more than four corners instead of sinking through it, a part that lands without rebound stays as deep as in Studio, and a player spawns at its RespawnLocation.
  Paths start and end inside a refused patch as in Studio, a Translator formats its text as Studio does, and a ScreenGui that was never on a screen is laid out at 800 by 600.
  Over 337 saved Studio sets 47 lines count fewer different rows and two count more.
  `precise-probe` BE-024 goes from 98 to 104 of 276 on how composite shapes made overlapping part, and `behavior-runtime` BE-409 from 4 to 5 because `ServiceAdded` also fires for BadgeService on a client.
  At 60 studs a second a box sliding over such a face hops 0.3 to 0.7 studs in Studio and none in Rook.
  `check.mjs --tier correct` passes 23 of 23; the first 240 steps of Clearview run at a median of 34.9 fps in three runs against 35.2 before, inside the spread between runs, and Glasswake and the porch run at 60 fps.
- Studio batch 27, 2026-12-25: simulation `d9d55bc50eea4f0e` installed, built from the engine tree of dee12f9e before one type got its name.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch27`.
  Deaths and broken necks, player states, wrapped clothes, terrain paths and floating parts come closer to Studio.
  Over 345 saved Studio sets one ticket counts one more different row: the `path` probe of `buoyancy` goes from 108 to 109 of 118.
  In a played game the server goes on while an avatar and what it wears download; one step waited about 500 ms for them before.
  An animation is read into its clip on a decode worker, where the main thread spent 35 to 74 ms on each of three of them, and a model a script loads is put back 2 ms a frame.
  The first 240 steps of Clearview run at a median of 41.2 fps in three runs against 33.8 in two before, with a 95th percentile frame of 47 ms against 82.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
- Studio batch 28, 2026-12-25: simulation `e2cc103eeb84110a` installed, built from the engine tree of 903a0280.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch28`.
  Boxes stay on a hollowed mesh cut precisely, where two sank and two fell through; a mesh above 48 pieces keeps the old cut.
  Motored wheels roll at the depth of Studio, the mouse wheel turns a UIPageLayout page, `JumpRequest` and `SecondaryActivated` fire as in Studio, and the services Studio starts with answer `FindService`.
  Over 353 saved Studio sets twelve lines count fewer different rows and none counts more.
  60 anchored bowls of 192 triangles cost about 1.5 ms more a step natively, measured on a loaded machine; creating one falls from 650 ms to 13 ms.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 45.0 fps in three runs against 48.2 before, inside the spread between runs, 44 to 52.
- Studio batch 29, 2026-12-25: simulation `70c8cea167803cb6` installed, built from the engine tree of 8f27b9f3.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch29`.
  A WorldModel answers its queries wherever it is, `Mouse.Idle` fires each frame, the mouse wheel fires once for each unit scrolled, and `HealthChanged` fires when `MaxHealth` changes.
  Data stores, memory stores and messaging refuse with the texts of Studio, and a data store keeps one version an hour for each key.
  The textures a `WrapTarget` makes are closer to those of Studio, and are made only when a script asks for them.
  Over 357 saved Studio sets six count fewer different rows and none counts more, leaving out one audio set that varies between runs.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at 42.2 and 41.9 fps against 38.6 and 43.9 before.
- Studio batch 30, 2026-12-25: simulation `5da8d8003d416407` installed, built from the engine tree of e9ca0144.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch30`.
  `game:IsLoaded()` is false on a server, `Teams:RebalanceTeams` moves nobody and a look at its own position gives NaN, all as in Studio.
  `GetTouchingParts` lists Terrain only while the part reaches its surface.
  The engine makes the one finger gestures, but this page sends it no touch events, so only simulated input reaches them.
  Over 364 saved Studio sets thirteen count fewer different rows and none counts more, leaving out the audio set that varies between runs.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 44.6 fps in five runs against 43.3 before, inside the spread between runs, 41 to 53.
- Studio batch 31, 2026-12-25: simulation `d2914277b0d88592` installed, built from the engine tree of 89ae4748.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch31`.
  A `WrapDeformer` carries its offsets by distance to the cage, and `IsGamepadButtonDown` is true inside the `InputChanged` that reaches 1.
  Queue read ids, data store listings, page ends and request budgets follow Studio.
  Over 367 saved Studio sets none counts more different rows; the only count that fell is of the audio set that varies between runs.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 44.5 fps in three runs against 43.1 before.
- Studio batch 32, 2026-12-25: simulation `45eefcb5a5582c25` installed, built from the engine tree of 96ca07cf.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch32`.
  Every client hears `CharacterAdded` and `CharacterRemoving` of the other players, and a leaver's character goes before `PlayerRemoving`.
  A rope, rod or spring that loses an end reads distance 0, and the textures a `WrapTarget` makes are closer to those of Studio.
  The engine takes real fingers through `InputEvent::Touch`; this page still sends it no touch and no gamepad event.
  Over 381 saved Studio sets eight count fewer different rows and none counts more, leaving out the audio set that varies between runs.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 45.1 fps in three runs against 43.7 before.
- Studio batch 33, 2026-12-25: simulation `7f967a72a25ad255` installed, built from the engine tree of 0a0599b9.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch33`.
  A client reports the state of its own Humanoid to the server, a non-kinematic `AnimationConstraint` keeps to its force and torque limits, and the physics bytes of a union survive binary and XML files.
  Over 385 saved Studio sets nine lines count fewer different rows and one counts more, leaving out the audio set that varies between runs.
  `limb-frames` BE-106 goes from 75 to 88 because the replaced character now falls as in Studio and also fires `CanCollide` signals that Studio does not; its lines equal to Studio go from 19 to 31 of 94.
  60 free chains of 15 parts on non-kinematic `AnimationConstraint` joints cost 23 to 25 ms a frame against 2.4 on kinematic ones.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 44.0 fps in six runs against 44.4 before, inside the spread between runs.
- Studio batch 34, 2026-12-25: simulation `27bc5c96de4e00cb` installed, built from the engine tree of 10efad20.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch34`.
  An R6 character grips a Tool only while its Torso holds `Right Shoulder`, a Tool that loses its Handle fires `Unequipped`, and a part that falls out of the world takes the Model, Tool or Accessory it leaves without parts.
  The server simulates a loose Tool inside a character, the body of a dead player keeps releasing its joints, and the server keeps those of an NPC a player owns.
  A touch screen with no gamepad prefers touch, and a core binding cancels the game action it covers; this page still sends no touch and no gamepad event.
  Over 386 saved Studio sets eight count fewer different rows and none counts more, leaving out the audio set that varies between runs and four `rt-` sets whose Studio capture was replaced between the two runs; the engine prints the same in those four.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps; the porch gave 48 once and 60 in three repeats.
  The first 240 steps of Clearview run at a median of 41.6 fps in three runs against 42.5 before, inside the spread between runs.
- Studio batch 35, 2026-12-26: simulation `a0bed9dbdae4b984` installed, built from the engine tree of 7e519449.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch35`.
  XML saves each text in one piece, so Studio opens a script with carriage returns or `]]>` whole, and files saved with split text load whole.
  A client fires `Players.PlayerAdded` for a player who joins, a server Humanoid with Jumping disabled still leaves the floor, and Physics fires `Ragdoll`.
  Releases away from a button and the pages of a UIPageLayout follow Studio.
  Over 409 saved Studio sets eight count fewer different rows and none counts more, leaving out the audio set that varies between runs; three sets that need several clients or a person were not played.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps; this page hosts one client, so a joining player is covered by the engine test only.
  The first 240 steps of Clearview run at a median of 43.4 fps against 44.0 before, in five alternating pairs.
- Studio batch 36, 2026-12-26: simulation `c8b5cc9e5e3e8a74` installed, built from the engine tree of c8a52c8d.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch36`.
  A game script's `GetTagged` leaves out what CoreGui holds, and a character that stands up from a seat reads the floor by the time `StateChanged` tells of it.
  A test holds that a saved edit reopens, reaches the client and leaves nothing of one round in the next.
  Over 412 saved Studio sets three count fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients see `Players.PlayerAdded` of each other as in batch 35.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps; the porch gave 53 once and 60 in three repeats.
  The first 240 steps of Clearview run at a median of 43.2 fps against 43.3 before, in four alternating pairs.
- Studio batch 37, 2026-12-26: simulation `d7b4b31c460d7982` installed, built from the engine tree of 139b37a8.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch37`.
  Players regenerate health with the packages' `Health` script, the server reads `Seated` as soon as it seats a client's character, and `CharacterAppearanceLoaded` fires before the character is parented.
  The limb collisions a Humanoid sets fire no `Changed` signal, the legacy `Player` save and load calls keep nothing, and the friend and age calls refuse offline.
  `DrawImageProjected` faces and fades by corner normals, and `GetDeformedCFrame` moves a point by Studio's spline; it solves the whole system on each call, about 11 ms for 400 cage points on the loaded build machine.
  Over 415 saved Studio sets six count fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  With two native clients the other player sees a character sit and leave, and a dead player's `Health` reads 1 for a moment each second, as Studio's does.
  A mesh the server makes with GeometryService does not reach clients: they look its number up among their own (BE-187).
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 43.8 fps against 44.0 before, in four alternating pairs.
- Studio batch 38, 2026-12-26: simulation `6b39e2daa5c15707` installed, built from the engine tree of d20b2340.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch38`.
  A `Dialog` within reach shows Roblox's bubble over its part, drawn by Roblox's own dialog script; a page photograph shows it and batch 37 drew nothing, while pressing it is covered by the engine tests only.
  Roblox's menu script opens and closes the menu with `GuiService:SetMenuIsOpen`, and a part that joins an anchored assembly stops.
  The solid modeling geometry moves out of rook-lua into `rook-csg` with no change of behavior.
  Over 416 saved Studio sets one counts one row fewer and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 37.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 42.3 fps against 42.7 before, in four alternating pairs.
- Studio batch 39, 2026-12-26: simulation `64f953b4b8fdfbd2` installed, built from the engine tree of bb202197.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch39`.
  An attribute can hold an Instance or an InstanceHandle: it is remapped on clone, reaches clients and resolves when its target arrives, and a file that cannot store one is saved without it and reports it.
  Opening a Studio file that holds such an attribute still drops every attribute of that instance (BE-409).
  A `RocketPropulsion` turns as Studio's does in a place saved with `PhysicsSteppingMethod` Fixed.
  Over 416 saved Studio sets three count fewer different rows and none counts more, leaving out the audio set that varies between runs; attribute references go from 157 different rows to none.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 42.3 fps against 43.3 before, in four alternating pairs that range from 39 to 45.
- Studio batch 40, 2026-12-26: simulation `e8826a73e3f9c864` installed, built from the engine tree of 9ddda675; fb1dd3c1 after it only leaves the native screenshot module out of builds without a window.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch40`.
  Opening a Studio file that holds an instance reference attribute keeps the other attributes of that instance; a binary file also reads and writes the reference, and an XML file loses only the reference, which the callers do not show yet (BE-409).
  A destroyed `EditableImage` keeps one pixel of the client's memory until it is collected, and an `EditableMesh` takes 10,480,000 bytes, as measured in Studio (BE-114).
  `CaptureService:TakeScreenshotCaptureAsync` takes the native window's frame; this page still answers `NoDeviceSupport` (BE-152).
  Over 419 saved Studio sets two count fewer different rows and none counts more, leaving out the audio set that varies between runs.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and the porch runs at 60 fps; Glasswake gave 47 to 50 once on both builds, and 58 to 60 when repeated.
  The first 240 steps of Clearview run at a median of 44.1 fps against 43.0 before, in four alternating pairs on a quiet machine; a first round on a loaded one gave 37.1 against 38.7.
- Studio batch 41, 2026-12-26: simulation `4c0ccbbc62ecd107` installed, built from the engine tree of 84d38ece.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch41`.
  A mesh the server makes with GeometryService reaches each client as its own copy and is drawn; the engine tests cover it, not a page photograph.
  The server keeps every such mesh after its parts are destroyed, and `MeshSize` of a `FragmentAsync` result still differs from Studio (BE-187).
  The time a terrain edit takes effect, the death of characters and NPCs, and the signals of a new character's head follow the new Studio captures more closely (BE-004, BE-029, BE-106).
  `xtask roundtrip` fails when a property was not read, and names it (BE-011).
  Over 420 saved Studio sets eight count fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and the porch runs at 60 fps; Glasswake gave 41 once on this build, and 54 to 60 on both builds when repeated.
  The first 240 steps of Clearview run at a median of 41.6 fps against 40.8 before, in four alternating pairs on a loaded machine, with one stalled run on the previous build.
- Studio batch 42, 2026-12-26: simulation `e694375bb3c17445` installed, built from the engine tree of fc0ee995.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch42`.
  A floor that a script edits after the physics step changes `FloorMaterial` in the same frame; a root's own `CFrame` write still changes it at the end of the frame, not inside the write (BE-036).
  A `WrapDeformer` keeps its solved cage weights while its cages stay the same, so only the first `GetDeformedCFrameAsync` solves them (BE-301).
  Over 420 saved Studio sets four count fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 43.7 fps against 41.9 before, in four alternating pairs on a loaded machine.
- Studio batch 43, 2026-12-26: simulation `bb1b8a0bd8eb093c` installed, built from the engine tree of a2708377; the commits after it change one test and the notes on rigs.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch43`.
  `BuildRigFromAttachments` with `AvatarJointUpgrade` Enabled builds an R15 rig's animation constraints, ball sockets and no-collision constraints, and a `BallSocketConstraint` holds through one nested attachment; Default and Disabled still get `Motor6D`s (BE-568).
  A `Dragger` keeps its last placement when the ray hits nothing and is level or rising (BE-175).
  A client that calls `StudioTestService:AddPlayers` or `EndTest` gets Studio's texts (BE-260).
  Over 420 saved Studio sets one counts fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  In seven rig sets kept apart, the Enabled build goes from 123 different rows to 13, all in the last digits.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 40.7 fps against 39.8 before, in four alternating pairs on a loaded machine.
- Studio batch 44, 2026-12-26: simulation `f3f5bb10da487fb7` installed, built from the engine tree of 2f2a9a8f.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch44`.
  A `Dragger` drops a group at the origin as Studio does (BE-175).
  `TakeDamage` can bring `Health` below zero on a `Humanoid` that has not lived through a step yet (BE-029).
  Text in a `.rbxlx` that Studio wrote as one reference per byte opens with its accents, and blank text saved by the engine survives reopening; `&#10;`, repeated `&#32;` and some high code points are still lost (BE-011).
  Opening a synthetic 33 MB `.rbxlx` with 60,000 parts takes 5 to 7 s before and after, and peaks at 160 MB against 133 MB.
  Over 420 saved Studio sets one counts fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 42.5 fps against 43.7 before, in four alternating pairs on a loaded machine.
- Studio batch 45, 2026-12-26: simulation `25f2c3670fc1af17` installed, built from the engine tree of 6c4fc53c.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch45`.
  A `Jump` written mid-air to a `Humanoid` the server simulates no longer jumps again on landing; a client's character is unmeasured and keeps it, and swimming still differs (BE-026).
  A `Position` `IKControl` over a straight chain of three joints folds it along its line, and keeps the fold when it is disabled, unparented or bound again (BE-107, partial).
  Against captures of the same straight chain, joints more than 0.02 studs off go from 2014 to 1016 of 2140 rows with live `C0` and `C1` edits, and from 275 to 96 of 522 with an animation.
  Two cases are worse than batch 44: after a live `C1` edit 21 rows go from about 8 studs off to between 13 and 14.5 and alternate between two poses, and for the four frames measured after a translating animation stops the tip alternates one step out of phase, where batch 44 had two of the four positions.
  Over 420 saved Studio sets two count fewer different rows and none counts more, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps, with one lower run on each build on a loaded machine.
  The first 240 steps of Clearview run at a median of 42.2 fps against 42.0 before, in six runs and four on a loaded machine.
- Studio batch 46, 2026-12-26: simulation `8d3d2d90b339ddbe` installed, built from the engine tree of 125b1322.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch46`.
  `PathfindingService` finds walking routes over smooth terrain, where batch 45 always answered `NoPath`; terrain routes do not jump yet (BE-002).
  In the browser the first terrain search takes 16 frames, about 270 ms, one after an edit takes 4, and one 80 studs long takes 5, with no frame over 35 ms.
  Twenty agents asking at once wait up to 1.5 to 1.8 s for the last route.
  Over 420 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23, and Glasswake and the porch run at 60 fps.
  The first 240 steps of Clearview run at a median of 41.9 fps against 43.7 before, in three valid runs of each build, and both use the same 32.6 s of processor time natively.
- Studio batch 47, 2026-12-26: simulation `51897e9d3330c6d1` installed, built from the engine tree of eaae5411.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch47`.
  Spaces, tabs and line ends that a `.rbxlx` writes as character references open as Studio reads them and survive saving; a `&#32;` before a CDATA section and some high code points still differ (BE-011).
  Over 420 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23.
  Glasswake and the porch run at 60 fps, with lower runs on both builds on a loaded machine.
  The first 240 steps of Clearview run at a median of 41.9 fps against 38.5 before, in four alternating pairs on a loaded machine.
- Studio batch 49, 2026-12-26: simulation `7c0d0e0dafc6e8dd` installed, built from the engine tree of 71b3484e.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch49`.
  A swimming Humanoid that the server simulates loses a jump first written between `Stepped` and the physics step, as in Studio (BE-026).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 23 of 23.
  Glasswake and the porch run at 60 fps, with one lower run of the previous build on a loaded machine.
  The first 240 steps of Clearview run at 44.2 and 52.5 fps against a median of 44.9 before, over two valid runs and four.
- Studio batch 50, 2026-12-26: simulation `06886cbdd5167c0e` installed, built from the engine tree of 47ba89e4.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch50`, `play.js`, `worker.js` and `runtime-files.mjs` among them.
  The page sends the player's fingers and gamepads to the game: in Chrome a finger on Roblox's thumbstick and a stand-in for a pad walk the character, and the pad's A button jumps (BE-039, BE-116).
  No phone and no real pad was tried.
  Without a `badges` endpoint, `UserHasBadgeAsync` raises an error for a positive id outside the session (BE-010).
  A loaded file's reference to a generated mesh is emptied instead of taking another mesh of this session (BE-572).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  Glasswake and the porch run at 60 fps on both builds.
  The first 240 steps of Clearview run at a median of 45.5 fps against 46.6 before, in four alternating pairs.
- Studio batch 51, 2026-12-26: simulation `7a9b721d1cdd3d30` installed, built from the engine tree of d0a42cd6.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch51`.
  A straight `IKControl` chain folds as Studio does while a track poses it straight, with the segment lengths it was bound with (BE-107).
  A dragged group snaps across X and Z from the rounded hit, and a level or rising ray leaves it where it is (BE-175).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  Glasswake and the porch run at 60 fps on both builds, but for one Glasswake run of the new build at 52.4 that did not repeat.
  The first 240 steps of Clearview run at a median of 39.9 fps against 38.7 before, in four alternating pairs on a busy Mac.
- Studio batch 52, 2026-12-26: simulation `b3bf89f338e09bd5` installed, built from the engine tree of 8a8bf4c5.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch52`.
  The server drops a pose for a mechanism its sender can no longer see any part of (BE-574); what Studio does with such a late pose is not measured.
  A single dragged part whose falling ray hits nothing goes to the world origin and rests on what is under it (BE-175).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  Glasswake and the porch run at about 60 fps on both builds, but for one porch run of the previous build at 57.1.
  The first 240 steps of Clearview ran at a median of 38.5 fps against 43.9 before in four pairs on a loaded Mac, and at 45.6 against 45.5 in eight more.
- Studio batch 53, 2026-12-26: simulation `b1f270f4e326ee57` installed, built from the engine tree of 99684f0d.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch53`.
  A client puts a part a server script placed there at once, and carries what stands on it at the velocity the server sent (BE-030).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  Glasswake and the porch run at 60 fps on both builds.
  The first 240 steps of Clearview run at a median of 44.9 fps against 46.0 before, in four alternating pairs.
- Studio batch 54, 2026-12-26: simulation `279e7965f13c1900` installed, built from the engine tree of 92425bad.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch54`.
  A path search takes a terrain mesh another search finished instead of building it again (BE-002).
  In Chrome, with 20 agents asking at once on terrain, the slowest answer takes 67 to 69 frames cold against 93 to 97 before, 1 against 24 to 26 when asked again, and 31 to 34 against 76 to 78 after an edit, in three alternating runs with the same paths.
  A dragged part is not lifted over parts in a `WorldModel`, and the first falling miss of a drag settles which parts it can rest on (BE-175).
  Tests hold that older saves with split XML text keep loading (BE-011).
  Over 421 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  Glasswake and the porch run at about 60 fps on both builds, but for one porch run of the new build at 58.2.
  The first 240 steps of Clearview run at a median of 44.8 fps against 46.2 before in four alternating pairs, and a build of the path change alone at 45.4 against 45.5.
- Studio batch 55, 2026-12-26: simulation `6db30647c9418926` installed, built from the engine tree of 1cb994ee.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch55`.
  A client handed an assembly starts from the velocities the server has for it (BE-004).
  Over 422 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 44.9 fps against 45.9 before in four alternating pairs.
  Glasswake and the porch each had runs at 55 to 57 fps on a loaded Mac, Glasswake on both builds; eight more alternating pairs of the porch run at about 60 fps on both.
- Studio batch 56, 2026-12-26: simulation `44688e82393df535` installed, built from the engine tree of bfc82ca8.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch56`.
  A dead NPC that returns from `ServerStorage` fires `Died` again on both sides, and a client that joins late hears of the deaths before it (BE-029).
  A bent `IKControl` `Position` chain of three joints is solved in ten passes a step, with its second joint turning along their way (BE-107).
  Over 422 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  `be029-npcdeath` goes from 49 to 37 different rows of 136, `ik-bend` from 24 to 19 of 40 and `ik-weight` from 87 to 83 of 180.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 46.4 fps against 45.5 before in four alternating pairs.
  In twelve rounds of the porch the new build stays above 58.9 fps, while the previous build and a copy of it each have runs at 54 fps on a loaded Mac.
- Studio batch 57, 2026-12-26: simulation `dd7195aedefe588c` installed, built from the engine tree of e06499a1.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch57`.
  `UnionAsync`, `SubtractAsync` and `IntersectAsync` take a generated `MeshPart` by its faces, within a limit of 20,000 triangles and 4,000,000 clipped polygons a call (BE-187).
  In Chrome the longest accepted call at that limit holds the page for 0.46 s and the longest refused one for 0.21 s, over three runs.
  A search over changed terrain builds the ground raster once: twenty paths asked at once are ready 4 to 5 frames after a wall moves, against 22 to 29 before (BE-002).
  Over 422 saved Studio sets none counts more different rows, leaving out the audio set that varies between runs; four sets that need several clients or a person were not played.
  `be187-materials` goes from 11 to 2 different rows of 56.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 45.4 fps against 45.1 before in four alternating pairs.
- Studio batch 58, 2026-12-26: simulation `3a1786f471e86a90` installed, built from the engine tree of af4d2921, whose code is that of 6b0ccacf.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch58`.
  A `SerializationService` buffer carries the geometry of its generated meshes, and one past the geometry limit is refused instead of losing meshes (BE-572).
  In Chrome, three parts read in a fresh page from the same bytes are drawn, and the previous build draws none of them; in one run of each, the picture is the same file as the one of the page that wrote them.
  Making a generated mesh frees, a few at a time, those no instance has any more (BE-571).
  A drag whose ray falls past everything keeps or drops its parts as Studio does in more cases: twelve probes go from 168 to 118 different rows with none newly different (BE-175).
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as batch 38.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 45.7 fps against 44.0 before in four alternating pairs.
- Studio batch 59, 2026-12-26: simulation `b470287d3ca75e61` installed, built from the engine tree of 636dfdf0.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch59`.
  A ceiling above the pointer takes a dragged part from below once the drag has moved it, as in Studio (BE-175).
  Fifteen saved dragger captures were replayed: the thirteen with differences go from 226 to 193 different rows, five of them improve and none has a newly different row.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 44.4 fps against 42.9 before in four alternating pairs on a loaded Mac, which is within the noise.
- Studio batch 60, 2026-12-26: simulation `bce57549ae266d19` installed, built from the engine tree of 7ec3f3b6, whose code is that of 84198e42.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch60`.
  A bent three joint chain of an `IKControl` of type `Transform` is solved in ten passes a step at any weight above 0, as in Studio: `ik-weight` goes from 83 to 74 different rows of 180 (BE-107).
  A path around costly material takes straight segments where they stay 0.5 studs clear of it; that margin is Rook's own (BE-002).
  In a Chrome test of a zigzag between 80 walls, the path goes from 246 to 171 waypoints and its computation from about 15.5 to 18.6 ms; with 40 walls the time is the same.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 45.3 fps against 45.5 before in four alternating pairs, which is within the noise.
- Studio batch 61, 2026-12-26: simulation `7c21334865774f2f` installed, built from the engine tree of 8f1c7aeb, whose code is that of 40585f04.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch61`.
  The owner of a part receives the linear velocity a server script writes, and an owner report sent before it no longer undoes it (BE-004).
  In the four cases of the saved `be004-owned-write` capture the owner sees the velocities Studio shows.
  In two of them Studio's server goes back to the old velocity for some steps and Rook's does not, so all 316 rows of that capture still count as different.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24.
  The first 240 steps of Clearview run at a median of 44.2 fps against 45.2 before in ten alternating pairs on a loaded Mac.
  Natively, two simulated seconds of Clearview with its loading take 18.4 s of processor time in both versions, over four pairs run side by side.
- Studio batch 62, 2026-12-26: simulation `7b9c2cbefea9e082` installed, built from the engine tree of e4c5579e.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch62`.
  A dragged part keeps its overlaps, supports and history closer to Studio (BE-175): 16 saved dragger captures and the refused-drop one count 361 different rows before and 77 after, none of them newly different.
  An arriving character shows the states Studio shows except for one anchored `FallingDown` row pair that is still missing for late joiners (BE-029).
  A client frees its copies of objects the server hides once no script holds them (BE-572).
  In a native joined world that hides 80 models of 1500 parts, processor time falls from 32.4 to 11.7 s.
  Peak memory there does not fall, 226 MB before and 232 after, because a client script saw each model and Luau had not yet collected its references.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at 59 to 60 fps before and after in five alternating pairs.
- Studio batch 63, 2026-12-26: simulation `9ff0e185c0745426` installed, built from the engine tree of 487a70bf, whose code is that of e6e63a4a.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch63`.
  Dragging over tilted faces, after a miss and with two equally near faces follows Studio more closely (BE-175): in the saved captures with differences the drop goes from 34 different rows to 0, the slope from 12 to 0 and the tilt from 32 to 10, and no row is newly different.
  Half-step positions still differ.
  A path with no `AgentRadius` keeps 1 stud off a part refused for its material and turns at its corners (BE-002).
  Its two probes, `be002-rotated` and `be002-radius`, still differ from Studio in all 76 rows.
  With the same explicit radius a search costs as much as before over 25, 100 and 400 refused patches.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at 58 to 60 fps against 59 to 60 before in five alternating pairs.
- Studio batch 64, 2026-12-26: simulation `73a430a9637d2b45` installed, built from the engine tree of 42954cdb, whose code is that of 6b068be5.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch64`.
  Luau's collector runs a little each step while more than 1,024 destroyed instances pile up behind script handles, so a client frees the copies of hidden models even in a game that makes little garbage (BE-572).
  In a native joined world that hides 80 models of 1500 parts, peak memory falls from 236 to 91 MB in one run each, with the same processor time.
  In Chrome, a world that hides 220 such models ends with a 389 MB heap against 663 in batch 62, one run each.
  Clearview takes the same processor time as before within noise over four pairs.
  A handle a script drops later still waits for Luau's own pace.
  After one of two clients leaves, some copies stay unfreed; those clients shared one native process and were not separate programs.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at 60 fps before and after in five alternating pairs.
- Studio batch 65, 2026-12-26: simulation `e6b501c1b96a1b1c` installed, built from the engine tree of 20a8aaa3, whose code is that of c4542a09 without its test cases.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch65`.
  A path no longer crosses a part refused for its material because an unrelated taller part stands elsewhere (BE-002).
  The 12 routes of the saved `be002-rotated` capture that crossed it now go around it, but Studio starts or ends some of them at the near edge, so its 36 rows still differ.
  A single dragged part exactly half a step off a grid line takes the lower one, as in Studio (BE-175): the saved `be175-half` capture goes from 24 different rows to 12, none newly different.
  Calls to hosted Roblox services stay refused offline in 17 checked calls run without a network (BE-010).
  A search costs as much as before over 25, 100 and 400 refused patches.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at about 60 fps in five alternating pairs, with one run of the previous version at 53.
- Studio batch 66, 2026-12-26: simulation `1a09bb28af46f9ef` installed, built from the engine tree of ce2ff07a.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch66`.
  An ObjectValue that returns to a client points again at the copy the client had of its target (BE-572).
  In the author's paired captures the ObjectValue rows that differ from Studio go from 18 to 5 of 165.
  Loading a character after its retired body was destroyed and collected no longer reads the freed instance (BE-106).
  That crash was intermittent and came from a debug-only assertion; six repeats of the `short-parent` capture run without it, and their 6 rows still differ from Studio.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients give the same replication and seat traces as before; both shared one native process.
  Memory after 80 cycles of hidden models is 92 MB against 90 MB, within the noise of the measure.
  `check.mjs --tier correct` passes 24 of 24.
  The test place runs at about 60 fps in nine alternating pairs, except one run of this version at 43.8 that did not repeat in the six that followed.
- Studio batch 67, 2026-12-26: simulation `9930864eb03de897` installed, built from the engine tree of 616b7e8a, whose code is that of 7690490e without a test case.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch67`.
  `UnionAsync` takes cylinders, as Studio's 24-sided prism, alone or with other parts (BE-024).
  In the saved cylinder captures 16 of 72 rows differ from Studio, against 48 before.
  Twelve of those left are rays at PreciseConvexDecomposition, where Rook uses the Default hull.
  `SubtractAsync` and `IntersectAsync` still refuse cylinders, and all three refuse balls.
  In the page three unions of 2, 3 and 13 parts took 2.4, 4.6 and 9.3 ms, measured once.
  A client frees a generated mesh when Luau collects the last handle to a part that has it; the test that expected it sooner had failed since batch 62 (BE-187).
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients, which share one process, give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at about 60 fps in five alternating pairs, with one run of the previous version at 56.
- Studio batch 68, 2026-12-26: simulation `93f033518922ac43` installed, built from the engine tree of ca5818bb.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch68`.
  A destroyed EditableImage keeps 4 bytes of the client's memory budget after it is collected, as in Studio (BE-114).
  The 104 rows of its 25 saved sets now all match, where 12 differed before; whether Studio returns those bytes after 120 s is not measured.
  A copy the server destroys after it returned to a client's sight keeps the children the client's own scripts gave it (BE-572).
  Its saved captures go from 172 to 162 different rows of 541: `visible-destroy` from 7 to 0 of 8 and `hidden-descendant` from 5 to 2 of 92, while `return-bounded` stays at 160 of 368.
  Refused speech calls leave their objects unchanged, and speech without a connection stays a recorded limit (BE-142).
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients, which share one process, give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at 56 to 60 fps in five alternating pairs, the previous version at 58 to 60.
- Studio batch 69, 2026-12-26: simulation `98a68ee217d22b0b` installed, built from the engine tree of 2c6e4a4e.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch69`.
  At PreciseConvexDecomposition a cylinder union collides on the corners of its mesh, as in Studio (BE-024); `Default` is unchanged.
  In the saved cylinder captures 15 of 72 rows differ from Studio, against 16 before.
  Studio's rays also find slightly turned faces at most sizes, which Rook does not reproduce.
  Over 422 saved Studio sets none counts more different rows; four sets that need several clients or a person were not played.
  Two native clients, which share one process, give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at about 60 fps in five alternating pairs, with one run of the previous version at 47 on a busy Mac.
- Studio batch 70, 2026-12-26: simulation `d48507a6966371e4` installed, built from the engine tree of 5bcca30f.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch70`.
  A TextBox left without input takes focus again on the next virtual key, as in Studio (BE-116).
  In five saved Studio captures of that behavior 1 of 929 rows differs, against 203 before; a sixth probe has no saved capture and was not compared.
  The empty content map of a filled terrain converts between XML and binary places (BE-011).
  The guides record two accepted differences from Studio: offline speech (BE-142) and consecutive CDATA sections read in full (BE-011).
  Over 422 saved Studio sets one looked worse, the audio probe `effect_shapes` (26 to 28 rows); it is noise: five alternating repeats give 25 to 29 on both versions.
  Four sets that need several clients or a person were not played.
  Two native clients, which share one process, give the same replication and seat traces as before.
  `check.mjs --tier correct` passes 24 of 24, and the test place runs at about 60 fps in five alternating pairs.
- Studio batch 71, 2026-12-26: simulation `c9fc136b96baf2b9` installed.
  The renderer stays `861a673154bf0f14`, and the previous files are in `graphics-before-batch71`.
  A replicated assembly that a script puts at a new pose while it moves stays there until its next update plays, instead of dipping 0.14 to 0.17 studs behind it (BE-030).
  It is held 9 to 11 frames; Studio holds it 12 or 13.
  A placement on every frame still stalls more than in Studio, and its rider still slides less.
  The saved Studio sets of the ticket and of its area show none worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24, and nine of ten alternating runs of the test place hold 60 fps, with one of the new version at 48.5 on a busy Mac.
- Studio batch 72, 2026-12-27: simulation `5de1bc8a88af6e98` and renderer `33debc4c6278f175` installed, with the previous files in `graphics-before-batch72`.
  A loaded wheel axle keeps its spin axis level (BE-577), straight Beams space their segments evenly and start their texture at Attachment0 (BE-578), and UnionAsync takes a ball as Studio's 432-triangle sphere (BE-024).
  Virtual keys and the Escape that ends a TextBox reach the legacy Mouse and UserInputService in Studio's order, but for two priority `Cancel` callbacks (BE-116).
  A platform a script places moves on under the character until the next update, and a script writing the pose physics just left counts as a placement; the backward correction still differs from Studio (BE-030).
  `xtask roundtrip` names binary text that is not UTF-8, whose bytes are still replaced (BE-011).
  Immersive mode gives the simulation the keyboard and pointer; F8 or a three-finger touch leaves it.
  The 72 saved Studio sets of these areas show none worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24, and six alternating runs of the test place hold 60 fps with either version.
- Studio batch 73, 2026-12-27: simulation `493556164df31272` installed, with the previous files in `graphics-before-batch73`; the renderer stays `33debc4c6278f175`.
  UnionAsync cuts a ball only where the two surfaces cross; Default collision still differs from Studio, and two blocks 100 studs apart with one rotated still overflow the stack, as in batch 72 (BE-024).
  Paths jump terrain gaps when walking finds no route, and kept jump links no longer hold their navigation mesh in memory (BE-002).
  Against Studio on terrain slopes, 16 of 27 jumping paths match, up from 6, and walking stays at 20 of 27; no path succeeds where Studio finds none.
  The combined slope walk still times out.
  A binary file with a `Color3uint8` property the reflection database does not know opens and keeps its colors (BE-011).
  The 31 saved Studio sets of these areas show none worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24, and the new version holds 60 fps in three runs of the test place.
- Studio batch 74, 2026-12-27: simulation `c97b4f6d78b4e1fd` installed, with the previous files in `graphics-before-batch74`; the renderer stays `33debc4c6278f175`.
  UnionAsync, SubtractAsync and IntersectAsync no longer overflow the stack on turned blocks far from the main part; of 184 crossing cases that crashed, 10 are right and 174 return a wrong volume (BE-024).
  A script writing the CFrame a part already has places nothing, as in Studio, and a part a script detaches, writes and welds back in one update leaves its assembly playing on (BE-030).
  Binary text that is not UTF-8 keeps its bytes through `Loaded::save` and `xtask roundtrip`, and XML export warns; a running world still loses them (BE-011).
  The 49 relay and 39 scoped Studio sets show none worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24, and the new version holds 60 fps in three runs of the test place.
- Studio batch 75, 2026-12-27: simulation `0adeedef5c6ac735` installed, with the previous files in `graphics-before-batch75`; the renderer stays `33debc4c6278f175`.
  Characters, animation, cameras, tools, prompts and teleport move from `rook-lua` to the new crate `rook-lua-characters`, with no intended change of behavior (BE-573).
  A changed line in that area recompiles the library in 3.0 s instead of 10.8 s, and with its tests in 3.8 s instead of 11.7 s (medians on the Ubuntu runner).
  The compressed simulation grows from 8.36 to 8.54 MB.
  The whole Studio collection, 412 sets, played on this build before publishing and shows none worse.
  `check.mjs --tier correct` passes 24 of 24, and the new version holds 60 fps in three runs of the test place.
- Studio batch 77, 2026-12-27: simulation `551e98283000ff4a` and renderer `2a3201c2263bd4c3` installed, with the previous files in `graphics-before-batch77`; the renderer changes only because it links the file format and DOM crates.
  There was no separate install of batch 76, whose changes are here.
  A copy that returns to a player's sight has its children in Studio's order, the client's own first; the saved captures differ in 1610 of 2463 rows instead of 1861 (BE-572, partial).
  A constraint between parts with the same network owner keeps the setting, a conflicting one resets only what is still tied, and an AlignPosition passes no explicit setting (BE-568).
  A turned block crossing a long one keeps its whole surface in unions, differences and intersections (BE-024, partial).
  Text that is not UTF-8 keeps its bytes through an opened place, Clone and SerializationService, and XML keeps U+FFFE and U+FFFF and replaces NUL with a warning (BE-011, partial).
  Chat and policy questions about absent players, and a client's about other players, raise errors, from the Creator Hub and not measured in Studio (BE-010).
  A User crosses remotes whole, and a boolean log history request is refused as in Studio (BE-527).
  A client conformance case can pin Studio's `UiNavigationKeyBindEnabled` (BE-116, test tool only).
  The 104 relay and 67 scoped Studio sets show none worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24, and the new version holds 60 fps in three runs of the test place.
  In sixty alternated runs the batch 75 and batch 76 simulations each fell under 58 fps in 4 of 30, so the dips are the machine's.
- Studio batch 78, 2026-12-27: simulation `ad511e443c0634e9` installed with the unchanged renderer `2a3201c2263bd4c3`, and the previous files in `graphics-before-batch78`.
  Layered clothing follows Studio's spline over one cage position per UV; the saved rows of `wrap-recentre` differ in 30 of 264 instead of 78 (BE-301, partial).
  A union splits only where its parts share no area, and a sliver face stays with the solid it touches, which fixes the three SplitApart calls of 1,200 random ones that failed (BE-024, partial).
  A copy hidden from a player is heard leaving before replication takes it (BE-572, partial).
  An AlignPosition with no force, or a soft one with two attachments, no longer joins parts for automatic ownership (BE-568).
  Binding an action cancels the one on top of that input whatever the priorities, and `stackOrder` follows priority (BE-116).
  One row of `cas-touch` is worse and accepted: `stackOrder` is 8 where Studio gives 9, because Rook binds `EmotesMenuToggleAction` after a player's script starts; the earlier 9 matched by chance.
  The 83 relay and 35 scoped Studio sets show no other row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 24 of 24.
- Studio batch 79, 2026-12-27: simulation `302d3d7905d172da` installed with renderer `d74cbd5658f0c9bb`, and the previous files in `graphics-before-batch79`.
  An Atmosphere's `Decay` shapes its glare and `StartDistance` keeps near surfaces clear of the haze; past that distance Studio's haze comes in more gently than Rook's (BE-027, partial).
  Chat lookups answer from the session's permissions and raise a lookup unavailable error without them; the browser's player may chat, and `check.mjs talk` holds that (BE-010).
  Class and property names load back from XML (BE-011).
  ReplicatedFirst starts before the other client scripts and the CoreScripts after them, and core names stay unregistered until the CoreScripts register theirs; the saved rows of `cas-order` differ in 0 of 34 instead of 7 (BE-116).
  The one row of `cas-touch` accepted in batch 78, `stackOrder` 8 where Studio gives 9, still differs.
  The 88 relay and 41 scoped Studio sets show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 80, 2026-12-27: simulation `dd3439a84c44da3f` installed with renderer `d74cbd5658f0c9bb`, and the previous files in `graphics-before-batch80`.
  Without Roblox's rig file a character gets Rook's own R15 stand-in instead of a silent R6 body; a place that asks for R6 still gets R6 (BE-568, partial).
  A change to `rook-lua` now runs the tests of `rook-lua-characters` too, and the full replay leaves accepted rows out of its verdict.
  `clip_length_and_roots` leaves the relay comparison: it counts the default animations loaded by that moment, which follows the machine's load and varied from 11 to 23 on the same published version.
  The 16 relay and 31 scoped Studio sets show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 81, 2026-12-27: simulation `00b391e65ac48d1a` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch81`.
  The occlusion grid is built only from the blocks the camera can see: 5.40 to 1.17 ms in Clearview, median of 5 alternating native runs, with the same grid cell for cell over 400 frames.
  A part looks for a Humanoid beside it only when it can be a body part: 2.52 to 0.38 ms a scene update while textures load, in a synthetic scene of 30,000 parts.
  No gain over the whole frame shows above the noise, and the simulation step is no cheaper (BE-041).
  Three diagnostic input probes, two of them with a touch screen, equal Studio in 228 of 228 rows once the emotes binding is there; the startup order, a place without characters and R6 stay open (BE-116).
  The two-client check accepts any of the spawn's four corners, which the published version also drew at random, and the avatar picture check sets its own shadow values.
  The 55 relay and 43 scoped Studio sets show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 82, 2026-12-27: simulation `1dd89fa1f7aa620a` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch82`.
  An R6 character, which a place has to ask for, gets the `Animate` script of Roblox's packages; its limbs move once its clips download, and stay still without a network.
  The spawn probe of BE-116 differs from Studio in 0 of 37 rows instead of 2; how an R6 rig moves under that script is not compared with Studio, and the startup order stays open.
  The 17 relay sets and 193 Studio sets of characters, movement and input show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 83, 2026-12-27: simulation `4046e3b9e500f82a` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch83`.
  A Humanoid that comes to rest fires `Running` with exactly 0, so an R6 `Animate` goes back to idle after a walk; before, a tiny speed could keep the walk playing.
  A landing fires that 0 once, as in Studio.
  A `MoveTo` of 0.4 studs still fires `Running` where Studio fires none, and now ends with one more 0: `fall_states` differs in 59 of 164 rows instead of 58.
  The 51 relay sets and 115 Studio sets of characters, movement and input show no other row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 84, 2026-12-27: simulation `46130f95689321a7` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch84`.
  A `MoveTo` to a point under 1 stud away no longer moves the character or fires `Running`, as in Studio; made in `PreSimulation`, it used to set off for one step.
  `fall_states` differs in 55 of 164 rows instead of 59.
  The 51 relay sets and 109 Studio sets of characters, movement and input show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 85, 2026-12-27: simulation `8ff6a9f2150ab6fb` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch85`.
  How far below its legs a Humanoid feels the floor now follows its `HipHeight` instead of a fixed 2.5 studs, and `FloorMaterial` reads Air from the moment a jump loses the floor until it lands.
  The distance is a line through Studio's cutoffs at 1, 2 and 4 studs of legs; other lengths are not measured.
  `fall_states` differs in 51 of 164 rows instead of 55.
  The 51 relay sets and 110 Studio sets of characters, movement and input show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 86, 2026-12-27: simulation `ee03f1d11689d258` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch86`.
  A Humanoid that walks off a drop its legs cannot catch loses the floor and goes to Freefall after 0.1 s, as in Studio; at `HipHeight` 2 that starts between 2.1 and 2.2 studs.
  `drop-range` differs in 1 of 48 rows instead of 15, and `walk-drops` in 0 of 24 instead of 1.
  The 51 relay sets and 113 Studio sets of characters, movement and input show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 87, 2026-12-27: simulation `77e24489bee6949e` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch87`.
  A script that writes the root's `CFrame` reads `FloorMaterial` for the new place at once, as in Studio.
  `fall_states` differs in 47 rows instead of 51, and the fall sets show 6 better and no worse.
  The hosting tests hold a client's script time and memory, the waiting bytes and the separation of two sessions in one process.
  The 51 relay sets and the Studio sets of characters, movement and input show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 88, 2026-12-27: simulation `a18e6bbddc9ff970` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch88`.
  Parts, physics, terrain, meshes, navigation, lighting and audio for scripts are the crate `rook-lua-space`.
  A place with classes Rook does not know plays without them, as in Studio, and keeps them in the document and on save.
  `ReplaceBodyPartR15` on an upgraded R15 rig joins the new part with the upgraded joints.
  A malformed answer about a badge, pass or asset raises an error and grants nothing.
  `browser.wasm` goes from 25,534,335 to 26,101,683 bytes, and from 8,607,126 to 8,746,846 compressed.
  The 327 relay sets and the Studio sets of the touched areas show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 89, 2026-12-27: simulation `66f30515f73e1bb0` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch89`.
  GUI, input, text chat, styles, localization and user settings for scripts are the crate `rook-lua-interface`.
  The handoff refuses unformatted code and an outdated `Cargo.lock`.
  `browser.wasm` goes from 26,101,683 to 26,809,711 bytes, and from 8,746,846 to 8,906,859 compressed.
  The 893 relay sets and the Studio sets of the touched areas show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 90, 2026-12-27: simulation `4e9e515fa18cce9b` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch90`.
  Chat, data stores, web requests, content, serialization, network and test services for scripts are the crate `rook-lua-services`.
  `browser.wasm` goes from 26,809,711 to 27,993,991 bytes, and from 8,906,859 to 9,099,545 compressed.
  The 910 relay sets and the Studio sets of the touched areas show no row worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 91, 2026-12-27: simulation `b0b5da7ecc1331bc` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch91`.
  Every player spawns as R15, and a script that asks for an R6 player gets an error.
  `PivotTo` reads the floor under the character at once.
  `browser.wasm` goes from 27,993,991 to 27,995,577 bytes, and from 9,099,545 to 9,104,031 compressed.
  Ten more rows, in three sets, differ from Studio because they ask for an R6 player, and no other row is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 92, 2026-12-27: simulation `30ed80e242183768` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch92`.
  A character feels the floor under the middle of its root before its corners, so it climbs a step instead of floating at the edge.
  `IKControl` drives the upgraded joints of spawned and generated R15 bodies.
  `TouchDrag` and `TouchSwipe` fire for one finger, and a chat key that Studio refuses still fires its signals.
  A union of two aligned blocks of one color draws as one block.
  `browser.wasm` goes from 27,995,577 to 28,004,799 bytes.
  Of 91 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 93, 2026-12-27: simulation `62a58fa0c06f97b7` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch93`.
  A union of unturned blocks draws over its true corners, as one closed mesh.
  A group dropped over other parts rises to the top of what it overlaps.
  A server script that writes `Player.Character` runs the character lifecycle.
  In play a reference attribute to an instance that was left out reads nil, and the saved place keeps it.
  A mouse button pressed while another is held reaches the game, and a swipe that leaves its button stays processed.
  The client that owns an NPC reads it as `Dead` as soon as it dies.
  A script can start a local Studio test session.
  `browser.wasm` goes from 28,004,799 to 28,081,295 bytes.
  Of 112 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 94, 2026-12-27: simulation `913a0a34fd3dc15c` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch94`.
  Layered clothing takes the texture coordinate of a cage seam in Studio's order.
  The default sky is tinted under an Atmosphere.
  A path climbs steep terrain by jumping where nothing else reaches: 17 of 48 new lanes against 9 before and 43 in Studio, with other waypoint counts.
  A Rotation IKControl solves a straight chain of three in one pass.
  A cancelled mouse press or touch is released without a click.
  An R15 body with the joint upgrade enabled holds its accessories with a rigid constraint.
  Meshes made by the server and by the client no longer share a number.
  `browser.wasm` goes from 28,081,295 to 28,127,039 bytes.
  Of 77 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 95, 2026-12-27: simulation `b83ae789096357b5` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch95`.
  Layered clothing is projected onto the same faces and seams of a cage as in Studio.
  A curved open sheet collides as four hulls: 123 of 315 new rays differ from Studio against 154 before, and none that agreed changed.
  An instance of an unknown class stays readable while a Content object holds it, and such an object stays on the server.
  Opening a file warns about the values a later save would lose.
  `browser.wasm` goes from 28,127,039 to 28,121,987 bytes.
  Of 26 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 96, 2026-12-27: simulation `210a20e9b7b3bc52` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch96`.
  Writing nil to a number property warns with the stack, and `LogService.MessageOut` hears it.
  An NPC the server owns keeps its refused jump until it can take it.
  A dialog's choices sit 46 pixels above the bottom of the screen, so a click reaches them at the three window sizes tried.
  An upgraded R15 body built outside the game holds its accessories once it enters.
  A ModuleScript of an unknown class stays readable while a Content object holds it.
  `browser.wasm` goes from 28,121,987 to 28,124,844 bytes.
  Of 40 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 97, 2026-12-28: simulation `deaf6c5f103fd62a` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch97`.
  Pathfinding walks wedge ramps up to 46 degrees, and a jumping agent climbs them up to 78 degrees.
  The ramp search stops early when the start and the finish cannot meet, 4 ms instead of 724 ms in the slowest case measured.
  A Script of an unknown class that something still holds runs once it gets a parent.
  Unread XML values stay with their instance through cloning and saving to XML, and saving to binary warns that it leaves them out.
  `browser.wasm` goes from 28,124,844 to 28,187,637 bytes.
  Of 56 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 98, 2026-12-28: simulation `81023ed27304236c` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch98`.
  A wall inserted on a path computed at least 0.3 seconds earlier fires `Blocked`.
  Studio varies between 0.25 and 0.4 seconds.
  A group dragged over adjoining slabs rests on the highest one under it.
  An Instance name is cut at its first NUL, so a Script named that way runs.
  `xtask roundtrip` reports the values that binary output leaves out.
  `browser.wasm` goes from 28,187,637 to 28,192,441 bytes.
  Of 39 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 99, 2026-12-28: simulation `68dcf37ef49934d8` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch99`.
  Code that removes, destroys or disables its own script carries on after it yields, and what the script had pending ends.
  The threads, delays and connections that code makes later work.
  `AvatarCreationService:GetValidationRules` returns the table Studio 0.751 gives.
  `browser.wasm` goes from 28,192,441 to 28,246,113 bytes.
  Of 54 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 100, 2026-12-28: simulation `6908eafa92f380a5` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch100`.
  A stopped script's `BindToRenderStep` functions no longer run, and invoking its `OnInvoke`, `OnServerInvoke` or `OnClientInvoke` fails with the error Studio gives.
  Those that code carrying on after the stop sets work.
  A placed assembly holds for 0.185 s before its replicated movement goes on.
  `browser.wasm` goes from 28,246,113 to 28,255,408 bytes.
  Of 42 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 101, 2026-12-28: simulation `cea085f5ed8eb4f5` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch101`.
  With `Immediate` signals each connection runs at most 6 nested calls, and a chain through different events goes as far as 128 calls, as in Studio.
  Before, any chain ended after 10.
  Handlers that branch without end stop at the script timeout.
  `browser.wasm` goes from 28,255,408 to 28,250,557 bytes.
  Of 65 sets compared with Studio none is worse; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 102, 2026-12-28: simulation `e40e389d0dc44cf7` installed with renderer `c5627ab01d465ba0`, and the previous files in `graphics-before-batch102`.
  Assemblies are weighed with their joints at rest, so an R15 character that sits on the floor stays level and stands up again.
  The server reads the `FloorMaterial` of player characters and clients read it for NPCs, one step later than Studio after a spawn.
  A dragged group no longer lands on a floor made in the same frame, destroyed operands are cut like the others, and a missing mesh fails.
  A `WeldConstraint` between anchored parts reads inactive.
  `browser.wasm` goes from 28,250,557 to 28,258,044 bytes.
  Of 161 sets compared with Studio one counts four more rows, `limb-frames`, because its floor now changes from `Air` to the `Plastic` that Studio reads; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 103, 2026-12-28: simulation `3f193e94cc4f7ffa` installed with renderer `ed9ed95071033a28`, and the previous files in `graphics-before-batch103`.
  Atmosphere, haze and the sky without a tone curve follow the laws measured in Studio, and lamp cones, dark levels, the night sky and particles match its pictures.
  Meshes made by `GeometryService` collide with their openings, paths cross grass patches, thin steps and steep terrain as in Studio, and an IK chain far from the origin no longer bends.
  Clients read the state of an NPC, a translation falls back to the related region, and a stopped script no longer answers its `OnInvoke`.
  A load of ten times rests 0.015 studs into the part below instead of 0.060.
  `browser.wasm` goes from 28,258,044 to 28,307,618 bytes.
  Of 107 sets compared with Studio three count more rows, `physics-moved` 57 to 62, `physics-overlap` 34 to 35 and `physics-overlap-load` 126 to 127, because the stiffer contact leaves 0.01 to 0.02 studs a second between parts that overlap; the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 104, 2026-12-28: simulation `dd1f9ef3a82ea5aa` installed with renderer `ed9ed95071033a28`, and the previous files in `graphics-before-batch104`.
  A part that lands while sliding keeps level and slows by its friction, instead of spinning.
  A server reads the states and the end of the jump of an NPC its player simulates, a jump off a seat goes through `Jumping`, and an early death ends as in Studio.
  A rocket steps at its assembly's rate and turns by the measured law, and a walk that starts beside an obstacle counts the cell ahead of it.
  `browser.wasm` goes from 28,307,618 to 28,322,256 bytes.
  Of 182 sets compared with Studio none counts more rows, and the whole collection plays after publishing.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 105, 2026-12-28: simulation `40678ebd26bd6848` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch105`.
  Touch pan, pinch, tap, long press and swipe follow the times and distances measured in Studio, two fingers share one gesture of each kind, and `TouchRotate` fires.
  A server ignores the Humanoid states and jumps it has disabled when a client reports them.
  `Running` fires again past 5% of change and counts under 0.5 studs a second as rest.
  A standing root rests exactly at standing height, `Ragdoll` lasts one frame, the hold of a placed assembly ends in one step, and a `MoveTo` to a point already reached finishes when it is called.
  A light rocket keeps its nose near level, and projected clothing no longer paints pixels outside its triangles.
  `browser.wasm` goes from 28,322,256 to 28,346,513 bytes.
  186 sets of the changed areas against Studio: 15 count fewer rows, among them `be625-rest` (156 to 0), `be645-refused` (42 to 0), `wrap-local-place` (26 to 0) and `twofinger643` (852 to 247).
  One counts more, `joints-touched` (65 to 67 of 118): the legs of an R6 rig with `HipHeight` 0 graze the floor while it walks.
  The whole collection of batch 104 played after it was published: of 472 sets, two count more rows.
  They are `edgerest103` (33 to 39 of 48) and `wide-faces` (36 to 39 of 102), blocks balanced on the edge of a mesh that Studio drops after striking one point.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 106, 2026-12-28: simulation `635bb0224f1e3ec8` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch106`.
  A walking Humanoid turns by a torque, so a wall it clips turns it and it slides off instead of catching.
  A part of elasticity 0 lands flat without turning.
  A closed mesh built at run time collides as pieces halved six deep, up to 60 hulls, which stay closer to Studio's solid; a small mesh is cut in a twentieth of the time, and 60 piled bowls cost 31 ms a frame instead of 14.
  `browser.wasm` goes from 28,346,513 to 28,356,924 bytes.
  129 sets of the changed areas against Studio: six count fewer rows, among them `lfill105` (56 to 26 of 77) and `meshes-decomposition` (115 to 102 of 400).
  One counts more, `physics-overlap-load` (127 to 128 of 174): a block of 100 times the mass now stays on the light one where it fell through it, so its tilt of 0.9 degrees counts.
  The whole collection of batch 105 played after it was published: of 485 sets, only `joints-touched` counts more rows, as its own record says.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 107, 2026-12-28: simulation `ac956eb9532fa0d0` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch107`.
  An animation a server script plays now moves its rig on the clients, those already there and those who join later, and a player's own character tracks reach the server and the other clients.
  In the page, the hand of an NPC a server script animates swings 2.06 studs where it stayed still.
  An R15 NPC's death turns off its sockets, weighs its root 10 and disables the joints it keeps, as in Studio.
  `browser.wasm` goes from 28,356,924 to 28,382,748 bytes.
  143 sets of the changed areas against Studio: none counts more rows, and `npc-tracks` goes from 6 to 3 of 9, `npc-tracks-reg` from 63 to 38 of 74 and `npc-tracks-rep` from 66 to 52 of 66.
  A first build of this batch pushed every player sideways, because the server sent each one its own limbs back; the page and three movement sets caught it before it was published.
  The whole collection of batch 106 played after it was published: of 490 sets, none counts more rows than its record accepts.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 108, 2026-12-28: simulation `eed688c8ed9364cb` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch108`.
  A KeyframeSequence or CurveAnimation registered at run time loads on the other side, so an animation a script builds, without an uploaded asset, plays on the clients and the server.
  In the page, the hand of an NPC that plays such a clip swings 1.7 studs where its track had length 0.
  The server takes from a player only clips made of keyframes, poses, markers, curves and folders, with a bound on their size, depth and count.
  An unlooped track fires `DidLoop` once when it ends, as in Studio.
  `browser.wasm` goes from 28,382,748 to 28,414,140 bytes.
  146 sets of the changed areas against Studio: none counts more rows, and `npc-tracks-reg` goes from 50 to 7 of 88, `npc-tracks-rep` from 52 to 13 of 66 and `media-animation` from 5 to 3 of 162.
  The whole collection of batch 107 played after it was published: 494 sets, none worse.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 109, 2026-12-28: simulation `506426be67134c44` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch109`.
  A joint holds a load on its arm up to its torque limit, as Studio does, instead of giving way below it.
  The page and the native build now use one Rapier with the engine's own changes, kept as patch files in `web/vendor/rapier3d`.
  `browser.wasm` goes from 28,414,140 to 28,417,053 bytes.
  65 sets of the changed areas against Studio: `be631-friction` goes from 48 to 22 of 56, `physics` and `fixed-physics` from 296 to 294 and `vehicle-turn103` from 60 to 59.
  Three sets count more rows for reasons named with the batch: `joints-touched`, `physics-overlap-load` and one row of `physics-player`.
  The whole collection of batch 108 played after it was published: 494 sets, none worse.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 110, 2026-12-28: simulation `8cfe067e3c96868d` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch110`.
  A place with `StreamingEnabled` sends each client the parts around its character and takes far ones back, by the same 64-stud cubes as Studio.
  A place without it still sends everything, and terrain is never streamed.
  `browser.wasm` goes from 28,417,053 to 28,480,474 bytes.
  Rows different from Studio: streaming around grid points at targets of 256, 200 and 96 studs goes from 32, 20 and 20 to 0, and leaving and returning from 56 to 21.
  44 sets of the changed areas against Studio before the batch: none worse.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 111, 2026-12-28: simulation `8153d929dc0ffddf` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch111`.
  A loose part near a player is simulated by that player's client, as in Studio, when the client holds it.
  The reach starts at 24 studs when the player joins, grows 5 percent a second and stops at 1000.
  `browser.wasm` goes from 28,480,474 to 28,517,949 bytes.
  68 sets of the changed areas against Studio: the first distance set goes from 24 to 3 of 37 and `physics-awake` from 4 to 0 of 26.
  One set counts one more row: Studio keeps a spinning cube of 24 studs on the server at 72 studs, and the engine gives it to the player.
  When the owner of a loose part leaves, the nearest remaining player takes it, as Studio does with two clients.
  The whole collection of batch 110 played after it was published: 513 sets, none worse.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 112, 2026-12-29: simulation `d619df1a9a05c359` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch112`.
  A character held upright leans under a load, a torque or a wall with the strength measured in Studio, where it used to stay at 0 degrees.
  A player's reach over loose parts is a box along the world's axes, so height counts.
  The server reports the collision summaries of parts a client simulates, which batch 111 had lost.
  `browser.wasm` goes from 28,517,949 to 28,521,531 bytes.
  137 sets of the changed areas against Studio: `be646-lean` goes from 4 to 0 of 6, `be633-height` from 9 to 1 of 10, `be633-reach` from 8 to 2 of 13, and `physics` and `fixed-physics` return from 3 to 1 of 1924.
  Two sets count one more row.
  A single-part character under a centered crate leans 5 degrees where Studio stays at 0, and a character falling past a ledge it overlaps by 0.02 studs is pushed 0.08 studs off it.
  The whole collection of batch 111 played after it was published: 515 sets, 2 worse, both the collision summaries this batch repairs.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 113, 2026-12-29: simulation `dfa3125509ff42fe` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch113`.
  A character that stood still for a few seconds and then sits or gets `PlatformStand` drops to the floor again, which batch 112 had broken.
  A wrapped coroutine that registered a finalizer raises Studio's error when it ends.
  The native window lays its GUI out in logical pixels, checked with a click on a button at scale 1.5 and 2.
  `browser.wasm` goes from 28,521,531 to 28,523,243 bytes.
  The whole collection of batch 112 played after it was published: 519 sets, 2 worse.
  `be641-unseat` is the fault this batch repairs and returns from 13 to 9 of 29.
  `be624-right` counts 945 different values where it had 944: a character getting up is as far from Studio in tilt and place as before, and its spin meanwhile is further, 4.2 radians a second against 1.4.
  The sets a batch plays before it is published now follow from the files it changes.
  `check.mjs --tier correct` passes 25 of 25.
- Studio batch 115, 2026-12-29: simulation `23593380d4339f1a` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch115`.
  It carries batch 114, which was not published: two sets counted more differences than before.
  A `VehicleSeat` drives by how fast its car goes and brakes its wheels as Studio's does, so a car with a torque of 2 turns when it steers, where it stood still.
  Friction acts at each contact point against its own slip: a car driven on one side breaks away and circles.
  An NPC near a player is simulated by that player, ends its walks and tells its speed on both sides, and a character sits only when it first touches a seat.
  A part under a load 100 times its weight no longer sinks into the floor, and a part freed from its socket inside a wall comes to rest.
  A part that swings on a socket or a hinge loses the speed it loses in Studio.
  A character stays upright under a crate centered on its head and spins less when it gets up.
  Path waypoints over smooth terrain take the heights of Studio's mesh, and a `PathfindingLink` and a costed patch are left at Studio's costs.
  `browser.wasm` goes from 28,523,243 to 28,624,676 bytes.
  The whole collection of batch 113 played after it was published: 535 sets, 0 worse.
  The rows that count more differences are in the accepted list, each with its reason.
  `check.mjs --tier correct` passes 25 of 25.

- Studio batch 116, 2026-12-29: simulation `f97cc34fff99e33d` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch116`.
  A mesh built while the game runs is cut into the collision hulls Studio makes under `Default`: the inside of a bowl, a torus and the inner corner of an L stop a ray where Studio stops it.
  A bowl of 192 triangles is cut in 3.4 ms where it took 16.2 ms.
  A part that swings on a rod, a rope or a long arm loses the speed it loses in Studio, but for lines of 8 studs and more, which lose a little more.
  `browser.wasm` goes from 28,624,676 to 28,630,948 bytes.
  The rows that count more differences are in the accepted list, each with its reason.
  `check.mjs --tier correct` passes 25 of 25.

- Studio batch 117, 2026-12-29: simulation `013e1c6258e56f48` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch117`.
  A light part gives way slowly under a heavy one, as in Studio, and a heavy part dropped onto it is held without being thrown back.
  Towers settle further than before and less than Studio's.
  A part set down exactly on a mesh face with many corners stays there.
  A part a script moves off its joint, or whose anchored holder a script moves, comes back without speed as in Studio, so a lift or a crane moved every frame carries what hangs on it without lag.
  1,000 stacked cubes kept awake take about 6% more processor time.
  `browser.wasm` goes from 28,630,948 to 28,650,927 bytes.
  The rows that count more differences are in the accepted list, each with its reason.
  `check.mjs --tier correct` passes 25 of 25.

- Studio batch 118, 2026-12-29: simulation `4b6ed3db69a3c6fc` installed with renderer `9c1815e85f1bf631`, and the previous files in `graphics-before-batch118`.
  A car whose sides turn at different speeds keeps the slower side's speed when it is long enough for the width of its wheels, as in Studio, and breaks away when it is not.
  All its wheels sink to the depth of the one that slips most.
  `browser.wasm` goes from 28,650,927 to 28,659,270 bytes.
  `check.mjs --tier correct` passes 25 of 25.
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
