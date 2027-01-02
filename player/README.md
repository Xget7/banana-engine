# Banana editor and BananaEngine player

BananaEngine is an [add-on](addon.mjs) to the [web player](../web) on port 4173.
The editor and To-do board share the same server and the web player loads one set of runtime files.

## Start

Follow the [web build guide](../docs/web/setup.md) if the installed simulation or renderer is missing.
Run `npm ci` at the Engine root to install React, React DOM and esbuild.
The [server](server/editor.mjs) bundles the [editor](interview/ui.jsx) in memory on startup.
Restart the editor after changing its JavaScript or JSX.
From this directory run

```sh
sh prepare.sh
WORLD='/absolute/path/to/a place.rbxl' sh start-city.sh
```

Open [the player](http://127.0.0.1:4173/?play).
`start-city.sh` reads `PORT`, `WORLD`, `CITY_CONTROL`, `ROBLOX_PACKAGES` and the adapter's settings from the Engine root's ignored `.env` file.
A variable set on the command line takes priority.
Each checkout runs one editor.
Starting it again with a fixed `PORT` stops the previous process, even on another port.
Its process is recorded in `out/editor.json`.
Tests use `PORT=0` and leave it running.
`http://localhost:<PORT>` redirects to the same page on `127.0.0.1`.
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
The server reads client packages from `ROBLOX_PACKAGES` or the local Rook content packages directory.
`start-city.sh` names the missing package folders.
A folder that holds only fonts fails the avatar, sounds and core textures without a request in the browser's network log.
Asset availability affects appearance and the idle test.

## Visual previews

From the Engine root, `npm --prefix player run previews` writes eight silent WebM clips and eight WebP stills under `out/visuals/`.
The [motion capture](tests/preview-motion.mjs) uses the local WebGPU test browser, FFmpeg with libvpx-vp9 and cwebp.
It starts from the public baseplate and uses offline replay.
The client packages and relay cache must include the avatar rig, motion tracks and particle textures.
Set `SIM`, `ROBLOX_PACKAGES` and `RELAY_CACHE` to absolute paths when using separate builds or caches.
Keep generated files local.

The [media route](server/visuals.mjs) serves the known preview files.
The picker keeps the names searchable when a clip is missing.
A still replaces the clip if the browser cannot play it.
`CHECK_VISUALS=1 node player/tests/interview.mjs` checks playback and reduced motion with the complete set.

`node player/tests/preview-robots.mjs journey` films three specialists on their routes into `out/robots/`.
`playtest` films a robot playing its build on a small console.
`hello` films the first reply and `review` a finished job waiting for the creator.
`trouble`, `desk` and `later` film a failed task, the planning roles and the roles without a connected specialist.
`portraits` renders `player/robot-faces.webp`, the sidebar and chat faces, and also needs cwebp.

## Local session

Set `BANANA_ROBLOX_ID` in the Engine root’s ignored `.env` file to select a player on `/?play`.
An explicit `?play&user=…` takes priority.
The [profile route](server/profile.mjs) serves `out/avatars/<id>.png` only for the configured ID.
The sidebar shows **Creator** until the session reports a matching player, then the username and portrait or initial.

### Sign in with Roblox

The control adapter owns accounts, sessions and tokens.
Without a configured adapter, the editor opens without sign-in.
With one, a signed-out visitor gets the [start screen](start.html) and the editor and game stay unloaded.

A request sent after the session ends waits in this tab's `sessionStorage`, opens Roblox and returns to the field after sign-in.
The signed-in account replaces `BANANA_ROBLOX_ID`.
If the account can read assets, the [relay](../web/server/relay.mjs) asks for a refused asset with its token.
It never stores those answers.

### Saved work

Without a saved brief, the editor opens the game idea prompt.
The chat arrow shows the conversation in this tab until reload.
The [editor](interview/ui.jsx) saves the latest brief and unfinished live prompts in `sessionStorage`.
The tab keeps retryable prompts by account and place while storage permits.
Reloading never sends them automatically.
Reloading a saved brief opens the workspace, with the live composer when the adapter reports a `hud`.
The To-do board starts empty and works without an AI service.
Building requires a connected adapter.

## Optional AI control adapter

The editor uses two independent handlers on `POST /api/turn`.

| Request header | Editor behavior |
| --- | --- |
| `X-Banana-Interview: 1` | The first send or reopening a brief checks availability with `open`. Only `reply` sends the creator’s message. With no provider, the brief stays editable locally. |
| `X-Banana-Workflow: 1` | The sidebar requests `status` for released jobs. The editor can send `correct` for a task goal or `cancel` for a task or job. |

When `status` includes a valid `hud`, one composer sends every request as `omnibox`.
Without it, the editor keeps the interview.

| Workflow action | Sent when |
| --- | --- |
| `omnibox` | The creator sends a message, with `chip` set to `visuals`, `game-ui` or `null` and an optional scene path in `target`. Answering a `point` reply reuses its `id`. A chosen specialist adds its role as `specialist`, never with `replyTo`, `offer` or `model`. |
| `approve`, `cancel` | The creator approves or discards the preview |
| `undo` | The creator undoes the accepted build |

| `hud` field | Editor surface |
| --- | --- |
| `robots` | Each specialist with an open job, and every agent on the roster of the host, in the sidebar and in the world |
| `model` | Name and effort of the model in use, beside the send button |
| `omnibox` | Placeholder and the open question, as choices or a pick in the 3D view. A plan with nothing built offers `Build it`. Optional `specialists`, each with `role` and `label`, can be chosen as the recipient. |
| `todo` | Queued work and open decisions on the To-do board |

A roster agent in the `playtesting` state holds a small console.
Its `area`, a `center` and `size` in studs, keeps the robot around what it builds.
Without an area the robot uses the blueprint of its job, and walks the world only when neither exists.

The editor reads `status` every two seconds while a robot works.
A draft may carry `photos`, each with a local `url`, `width` and `height`, and the editor shows them over the building robot.
A unit may carry `at`, the time it was accepted in milliseconds, and the sidebar shows its age.

The adapter owns routing, model calls and credentials.
Worker controls require a separate coordinator connection.
The host chooses which jobs to release and retains approval authority.
An interview never starts a job.

To attach an external server adapter, set `CITY_CONTROL` to an absolute module path or a local `file:///` URL and restart the editor.
The module runs inside the Node server with the server's privileges.
Only the host should select this trusted file.

```sh
CITY_CONTROL=/absolute/path/to/adapter.mjs WORLD=../web/baseplate.rbxlx sh start-city.sh
```

The [loader](server/control.mjs) requires the named export `version` equal to `banana-control-v1` and a function `handle(req, res, path, origin)`.
An optional `openPhotos(photograph)` receives the function that photographs pending work once, when the editor loads the adapter.
It passes the original Node request and response objects and the server's exact origin.
The adapter owns request validation, response bodies, stream cleanup on disconnect and optional `shutdown()` on editor exit.
The host validates the request method, Host, Fetch Metadata and Origin headers before dispatch.

| Browser request | Adapter path | Expected response |
| --- | --- | --- |
| `POST /api/turn` | `api/turn` | Adapter-defined response or rejection |
| `GET /api/hud` | `api/hud` | Server-sent events using `text/event-stream` |
| `GET /api/photos/...` | `api/photos/...` | A photo the adapter took, only with `openPhotos` |
| `GET /api/library/...` | `api/library/...` | The picture of a library model on offer |

The `turn`, `hud` and `library` routes return HTTP 503 when the adapter is absent or incompatible.
Photo addresses return HTTP 404 without `openPhotos`.
An invalid configuration also logs a warning without exposing the module's initialization error.
Cross-origin requests to an enabled adapter return HTTP 403.

### Test waiting work

The page event `banana-test` with detail `{job}` opens a second, disposable copy of the game over the editor.
The page answers with `banana-test-state` and detail `{job, state}`, where `state` is `loading`, `playing`, `failed` or `closed`.
The close button, Escape and a `banana-work` event without that job among `reviews` end the copy.
The editor's own game clock stops and it receives no keys while a copy is open.

The copy is served at `/test/<job>/` with no editor panels, robots, blueprint, sync or save, and reads Roblox content only.
It plays the server's place plus one model from the optional `testWorld(req, job, origin)` adapter method.
The method returns `{ model }`, the XML model text of up to 32 MiB holding all accepted work and the waiting job, or nothing when it cannot.
It runs on a same-origin request, and the adapter checks who asks.
Scripts in the model run.
The model is inserted as accepted work is, and changes made in the session alone are not in the copy.
A copy is a second full game in the same browser tab, so it needs about as much memory again.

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

Run `npm run test:unit` for local quest, feedback, profile and control adapter checks with no renderer, simulation build, private world or AI service.
Run `npm test` to additionally test single-player startup and point selection against `web/browser.js` and `web/browser.wasm.gz` using a synthetic world.
Run `cargo test --locked --manifest-path model-inspect/Cargo.toml` for the inspector.
With the server running, use `node --test tests/model-server.test.mjs` to check the installed scripts and import endpoints.

Browser tests start the shared web server with the editor add-on on a temporary port.
Set `RELAY_REPLAY=1` to use cached assets only.

| Command | Coverage |
| --- | --- |
| `node tests/idle.mjs` | Maximum limb movement during the sparse idle clip |
| `node tests/board-recovery.mjs` | Invalid saved data, recovery warning and usable editor |
| `node tests/tickets.mjs` | Empty board, created tasks, local persistence, ticket actions and responsive layouts |
| `node tests/composer.mjs` | Centering on load, resizing, drag, keyboard reset and immersive mode |
| `node tests/sign-in.mjs` | Start screen, refused sign-in, identity, kept draft, hidden session and sign-out. `CITY_CONTROL` selects a real adapter with synthetic Roblox replies |
| `node tests/interview.mjs` | First send, conversation, Visuals, reduced motion, local save, retry, cancellation and reload |
| `node tests/omnibox.mjs` | Mocked host: chips, picked object, working robots and their routes, reviews held by robots, queue, questions, approval, undo, failure, stop and widths |
| `node tests/decisions.mjs` | Design decisions: kept draft, undo, required choices and the task they create |
| `node tests/immersive.mjs` | Game audio, full screen, game inputs and return to editor |
| `node tests/test-world.mjs` | Test copies: own workers, paused creator world, isolated keys, one copy at a time and private adapter errors |
| `node tests/roster.mjs` | Mocked host: nobody on screen while a request is routed, the asker by its own name, parallel agents, unknown roles and stale rosters |
| `node tests/camera.mjs` | Free camera, freeze state, input isolation and simulated task locations |
| `node tests/workspace.mjs` | Sidebar, drawer, toolbar drag, freeze, export, simulated coordinator updates, task correction, cancellation and offline recovery |
| `node tests/placement.mjs` | Full-screen loader and picking with Point and Many |
| `node tests/point.mjs` | Live beam, wall rejection, misses and picking an elevated surface |
| `node tests/city.mjs respawn` | Native Respawn confirmation, cancellation, camera and movement |
| `node tests/planner.mjs --clearview` | Headless comparison with the original map, startup errors and player count |
| `node tests/viewport.mjs` | Profile matching and fallback and placement rays at double canvas resolution before and after resize |
| `sh life-test.sh` | Death sound and respawn |
| `sh items-test.sh` | Pickup, activation and asset import |
| `bash models-test.sh` | XML, binary and simulated ID import |

See [graphics](../docs/web-graphics.md) for details.
