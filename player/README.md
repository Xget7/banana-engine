# Banana editor and Clearview player

Clearview is an [add-on](addon.mjs) to the [web player](../web) on port 4173.
The editor and Quest Board share the same server and the web player loads one set of runtime files.

## Start

Build the web simulation and renderer first with `bash web/build.sh` and `bash web/draw.sh` from the repo root.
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
The automated browser tests expect Google Chrome on macOS.
The relay looks in the local Rook content packages directory or ROBLOX_PACKAGES.
Asset availability affects appearance and the idle test.

## Editor

The build prompt starts centered above the hotbar on every load.
Drag the Banana grip or focus it and press the arrow keys to move it.
Double-click the grip or press Home while it has focus to recenter.
See [DESIGN.md](../DESIGN.md) for layout and typography.

Point selects one site and Many selects two.
The local parser handles street lights, benches, trees and paths.
When a build is ready, look for a miniature above its owner.
Click the miniature, hover over the character or select the assigned row in **Workers**.
Test, accept, edit and reject using the controls above the character.
Press Esc to dismiss the plan.
The speaker beside **Local** toggles interface sounds and leaves the game audio alone.
Accepted changes last for the session.
F8 hides the editor.

The AI button uses [local Apple inference and Convex](../docs/tickets/CITY-002.md) when configured.
Leave it off to use the parser offline.
Restart the player after first configuring the proxy.

## Quest board

Open the [quest board](http://127.0.0.1:4173/tickets) to plan without loading the game.
Choose **Quests** beside Clearview in the editor to include live builds.
The Clearview menu hides sample quests.
The search button opens filters and list view.
Press / to search.

Give a quest a name and pick a bench, tree, lights or path under **Build in the world**.
**Open in editor** carries the quest into the game.
**Build now** starts the work.
Pip and Bubbles are builders.
Choosing anyone else lets a free builder take the job.
Choose Pixel as helper to put the review above the architect.
Pixel and Bubbles are the display names for Alma and Reef.

Open the linked worker in **Workers** to read the quest and follow live steps in the editor.
Pause or resume work there.
The review moves into the scene when the last step finishes.
Click the miniature or **Review** above the owner to test, edit or accept the build.
Select the title to reveal the notes, construction steps and **Reject build**.
If its owner is out of view, turn toward the character to see the pinned plan.
The in-game board follows the same job.
In **Try it**, test the parts, accept the build or reject it.
Acceptance moves a linked quest to **Done!** and rejection returns it to **Ideas**.
Plans, notes and outcomes stay in this browser for the current origin.
Live progress and world changes last for the game session.
The player batches four simulation steps per draw while the board is open.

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
| `node tests/placement.mjs` | Point and Many |
| `node tests/viewport.mjs` | Worker cards, display resolution and placement rays at double canvas resolution before and after resize |
| `node tests/ai.mjs` | Local model sessions, activity and two builds |
| `sh life-test.sh` | Death sound and respawn |
| `sh items-test.sh` | Pickup, activation and asset import |
| `bash models-test.sh` | XML, binary and simulated ID import |

Use `sh bake-opening.sh` and then `sh test-opening.sh` for the optional first-frame preview.
Regular play uses the animated loader and skips the preview download.

See [graphics](../docs/web-graphics.md) and [model imports](../docs/studio-models.md) for details.
