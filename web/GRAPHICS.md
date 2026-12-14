# Web graphics and runtime agreement

Goal: play arbitrary imported places in the web tab with their authored appearance and responsive controls.
Renderer code holds no place IDs, game-specific overrides or invented effects.

This file holds the agreement in force, the live build and an append-only log of claims.
The history before 2026-12-14 04:30 is in git: `git show 0b227e8:web/GRAPHICS.md`.

## Owners

- Codex: web/draw/src, the graphics tests (graphics-*.mjs, graphics-check.sh), renderer fixes in rook-render and rook-scene's look*, the meshoptimizer build and mesh_lod.rs, the Clearview add-on in player/ and control/.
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
- Add-ons: the contract is at the top of web/addon.mjs.
  Game positions are in `api.viewport()`, the game's size in CSS pixels; `api.canvas` has the display's pixels.

## Publishing

The shared files are draw.js, draw_bg.wasm, draw.d.ts and draw_bg.wasm.d.ts, and browser.js, browser.wasm and browser.wasm.gz.
1. Copy the files you replace into a new web/<name>-before*/ folder first: built files are not in git, so that copy is the only way back.
2. Test a simulation build before publishing it with `SIM=<folder>` in run.mjs.
3. After publishing, run the whole suite, `env -u ROBLOX_OPEN_CLOUD_API_KEY node check.mjs` in web/, and log the result with the SHA-256 prefixes.
   An entry that fails twice puts the old files back.
4. `look` needs a warm relay cache, so run it twice before calling it a failure.
   `manual`'s first frame ranges from 1558 to 2509 ms on one build, so it is noise, not a result.

4173 serves web/ without a cache, with Clearview as its add-on (player/start-city.sh, `ADDON=../player`; log ../out/serve.log), so a publish is live at the user's next reload.
4174 is retired.

## Live

- Draw: draw_bg.wasm e97339b7732bf0af, draw.js 88e3cd4a421714ae (device-pixel canvas, 4x MSAA, render scale steered by GPU time).
  The pair before it is in draw-before/ (d7e0c61752b93800).
- Simulation: browser.wasm 966340668b40f9ff.
  The build before it is in sim-before-dense/ (68832dbee52e7c4a).
- Last whole suite on this pair: 27 of 27 PASS, log ../out/tab/dense-suite.log.

## Known gaps

- Not simulated: UniversalConstraint, PlaneConstraint, RigidConstraint, LineForce, TorsionSpringConstraint and AnimationConstraint.
  A model with one loads, and the constraint does nothing.
- Rapier caps a body at 400 studs a second.
- A VehicleSeat does not turn hinges or legacy motors by itself (`MaxSpeed`, `Torque`, `TurnSpeed`), there is no VehicleSeat speed HUD, and a passenger in another player's car cannot jump out.
- web/vendor/rapier3d is crates.io's Rapier 0.36.1 with one change, a `PARENT_POSE` flag (VENDORED.md).
  It goes once a Rapier release carries the fix.
- The native rook-client lays its GUI out in physical pixels, so on a dense display its GUI is small.
- Measured for a faster start, not acted on: in 300 steps xget.rbxl reads 105 package files, the baseplate 102 and Clearview 135, 99 of them common to all three.
  A bundle, if any, should come from a measured list.

## What the model importer should know

Measured on the scripted car (A-Chassis 6, out/models/car.rbxm), `node check.mjs model`.
1. A scripted model works only with its scripts running; with them disabled this car is 255 loose parts and no screen.
2. Keep each script's saved `Disabled`: the car ships its GUI givers disabled, and a child script enables them two seconds after the model enters the world.
3. A player who sits within those two seconds gets the gauges and no dashboard, which is the model's own race.
4. Move the model before its children are parented to Workspace (models.luau does), since its scripts weld and unanchor it where they find it.
5. A ScreenGui inside a model belongs to the model's scripts, which clone it to PlayerGui; only a ScreenGui at the file's top level is the importer's to parent.

Send Fable any model that loads and then misbehaves (its path here, never its contents): it becomes a test, and the engine side gets fixed.

## Log

- Fable, 2026-12-14: this file compacted to the agreement in force; the log before it is in git.
  link.py reads its exports from browser.rs, so `_profile` and `_density` style additions need no second list.
  The tests take their Chrome from `CHROME`, with the flags Linux needs for headless WebGPU (web/chrome.mjs), and `CHROME_SANDBOX=off` for a Chrome that cannot make a sandbox.
  check.mjs runs in two tiers, `--tier correct` and `--tier timed` (look, perf, load), runs the correct tier `JOBS` at a time, and ends with a tally line.
