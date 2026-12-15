# Banana editor and BananaEngine player

BananaEngine is an [add-on](addon.mjs) to the [web player](../web) on port 4173.
The editor and Quest Board share the same server and the web player loads one set of runtime files.

## Start

Follow the [web build guide](../docs/web/setup.md) if the installed simulation or renderer is missing.
From this directory run

```sh
sh prepare.sh
WORLD='/absolute/path/to/a place.rbxl' sh start-city.sh
```

Open [the player](http://127.0.0.1:4173/?play).
Without WORLD the scripts look for the private map at `../fixtures/clearview.rbxl`.
For an empty scene use `WORLD=../web/baseplate.rbxlx`.
The city tests require the original map.
Worlds, relay caches and generated binaries stay local.
The server builds the Rust inspector on startup.
The first build may download dependencies.

`sh prepare.sh` checks that the web build exists and verifies the compressed simulation in place.
After building the inspector, you can also launch from `web/` with `PORT=4173 ADDON=../player node --env-file-if-exists=../.env run.mjs play --serve`.
Omit ADDON to run the web lab alone.
Use an absolute path for WORLD when starting the web server directly.

The browser needs WebGPU.
See [test inputs](../docs/contributing/testing.md#web-test-inputs) for Chrome paths and private fixtures.
The relay looks in the local Rook content packages directory or ROBLOX_PACKAGES.
Asset availability affects appearance and the idle test.

See [editor controls and the quest board](../docs/editor/clearview.md) for placement, builders and review.

## Startup

The simulation loads alongside WebGPU initialization.
The server bundles frequently read package files at startup and serves other files on demand.
Restart the local server if you change installed packages.

Normal play shows a full-window loading screen until the first interactive frame.
Only an explicit opening benchmark requests the compressed first-frame Rook render packet.
Custom player names and alternate place IDs skip the preview.

Use `sh bake-opening.sh` to generate a local opening for a changed BananaEngine build, then `sh test-opening.sh` to measure preview and playable times separately.
The interactive server never accepts replacement preview packets.
The cache key includes the world, simulation, worker, renderer and startup scripts.

## Tests

Run `npm test` after verifying the web build.
Run `cargo test --locked --manifest-path model-inspect/Cargo.toml` for the inspector.
With the server running, use `node --test tests/model-server.test.mjs` to check the installed scripts and import endpoints.

The following tests start the shared web server with the editor add-on on a temporary port.

| Command | Coverage |
| --- | --- |
| `node tests/idle.mjs` | Maximum limb movement during the sparse idle clip |
| `node tests/board-recovery.mjs` | Invalid saved data, recovery warning and usable editor |
| `node tests/tickets.mjs` | Live review, local persistence, ticket actions and responsive layouts |
| `node tests/crew.mjs` | Assignment, review, test, edit and the shared prompt style |
| `node tests/composer.mjs` | Centering on load, resizing, drag, keyboard reset and immersive mode |
| `node tests/placement.mjs` | Full-screen loader, picking and batch construction with Point and Many |
| `node tests/planner.mjs` | Character bindings, states and effects |
| `node tests/viewport.mjs` | Worker cards, display resolution and placement rays at double canvas resolution before and after resize |
| `node tests/ai.mjs` | Local model sessions, activity and two builds |
| `sh life-test.sh` | Death sound and respawn |
| `sh items-test.sh` | Pickup, activation and asset import |
| `bash models-test.sh` | XML, binary and simulated ID import |

See [graphics](../docs/web-graphics.md) and [model imports](../docs/editor/studio-models.md) for details.
