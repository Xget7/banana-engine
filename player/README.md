# Clearview player

The editor on port 4174 uses [Rook](../engine/rook) and the browser build in [web](../web). The web lab on port 4173 runs independently.

## Start

Build the web simulation and renderer first with `bash web/build.sh` and `bash web/draw.sh` from the repo root. From this directory run

```sh
sh prepare.sh
WORLD='/absolute/path/to/a place.rbxl' sh start-city.sh
```

Open [the player](http://127.0.0.1:4174/?play). Without WORLD the scripts look for the private map at `../fixtures/clearview.rbxl`. For an empty scene use `WORLD=../web/baseplate.rbxlx`. The city tests require the original map. Worlds, relay caches and generated binaries stay local. The server builds the Rust inspector on startup. The first build may download dependencies.

Repeat `sh prepare.sh` with the player stopped whenever the web build changes. It verifies the compressed simulation and copies the five runtime files from web. Set WEB_DIR to test a different complete build.

The browser needs WebGPU. The automated browser tests expect Google Chrome on macOS. The relay looks in the local Rook content packages directory or ROBLOX_PACKAGES. Asset availability affects appearance and the idle test.

## Editor

Point selects one site and Many selects two. The local parser handles street lights, benches, trees and paths. Hover a worker to review a plan, test parts, edit or reject it. Accepted changes last for the session. F8 hides the editor.

The AI button uses [local Apple inference and Convex](../docs/tickets/CITY-002.md) when configured. Leave it off to use the parser offline. Restart the player after first configuring the proxy.

## Tests

Run `npm test` after preparing the files. Run `cargo test --locked --manifest-path model-inspect/Cargo.toml` for the inspector. With the server running, use `node --test model-server.test.mjs` to check the installed scripts and import endpoints.

The following tests use isolated servers.

| Command | Coverage |
| --- | --- |
| `node check-idle.mjs` | Maximum limb movement during the sparse idle clip |
| `node check-crew.mjs` | Assignment, review, test, edit and native buttons |
| `node check-composer.mjs` | Drag, restore, immersive mode |
| `node check-placement.mjs` | Point and Many |
| `node check-ai.mjs` | Local model sessions, activity and two builds |
| `sh life-test.sh` | Death sound and respawn |
| `sh items-test.sh` | Pickup, activation and asset import |
| `bash models-test.sh` | XML, binary and simulated ID import |

See [graphics](../docs/web-graphics.md) and [model imports](../docs/studio-models.md) for details.
