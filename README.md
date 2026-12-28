# Banana Engine

Simulate Roblox physics and run client and server Luau in your browser.
Banana Engine loads place files and renders them with WebGPU.
Its Rust simulation runs [Rook](https://github.com/AsyncFinn/rook) as WebAssembly in a web worker.

[![Super Heavy returning to the catch tower at Boca Chica in Banana Engine](docs/media/catch.jpg)](docs/media/catch.mp4)

[Watch the flight](docs/media/catch.mp4) | [Open the world](examples/catch.rbxlx) | [Read the physics test](examples/catch.test.mjs)

## Can the tower catch Super Heavy?

Two stages lift off together from Boca Chica.
Six seconds into the flight, a Luau script releases the weld between them.
Starship keeps climbing as Super Heavy turns back toward the coast.
The booster has to spend its remaining propellant to slow down and meet two moving arms.

The engines shut down just before contact.
Gravity carries the booster the last few studs.
A crossbar welded to the booster lands on two steel supports.
Disable their collisions after the catch and the booster falls again.

The [place file](examples/catch.rbxlx) contains both the server and client scripts.
The server models drag, throttle response, separate methane and oxygen inventories and a changing effective mass.
It applies impulses along each stage’s axis and controls pitch through angular velocity.
The client follows those bodies with nine camera shots and drives the exhaust and sound from the simulation.
The simulation runs for 30 seconds.
The 36.3-second film shows the separation and the catch at half speed.
A [WebGPU add-on](examples/starbase/film.js) softens bright highlights and grades the image.

This is a scaled game experiment.
It uses compressed flight times, three engine groups, simplified collision shapes and scripted tower motion.
Its parameters are illustrative and do not predict real flight performance.

## Run the world

Start with Node.js 24.12 or newer, npm, Git, Python 3, rustup and a C++ compiler.
See the [setup guide](docs/contributing/setup.md) for system dependencies and the [web build guide](docs/web/setup.md) for an existing Emscripten installation.

```sh
git clone https://github.com/Xget7/banana-engine.git
cd banana-engine
npm ci
git clone https://github.com/emscripten-core/emsdk .tools/emsdk
.tools/emsdk/emsdk install 7.0.5
.tools/emsdk/emsdk activate 7.0.5
rustup target add wasm32-unknown-emscripten
cargo install wasm-bindgen-cli --locked --version 0.2.130
npm run fetch:build
npm run build
node examples/starbase/run.mjs
```

Open [the local player](http://127.0.0.1:4173/?play&nocore) in a WebGPU-capable browser.

| Key | Flight experiment |
| --- | --- |
| **R** | Launch both stages and follow Super Heavy back to the tower. |
| **F** | Start with less methane and watch the landing burn cut out early. |
| **X** | Lose one engine group during braking and let the other two compensate. |
| **M** | Aim 18 studs beyond the catch point. |
| **C** | Switch between the flight cameras and a walking view with **WASD**. |

The launcher waits for assets to load before liftoff.
It serves the [local meshes, textures and audio](examples/starbase/packages/) alongside the place.
The [ungraded view](http://127.0.0.1:4173/?play&nocore&raw) skips the film shader.
The player uses a fallback avatar when the standard character packages are absent.

With [Chrome configured](web/chrome.mjs), run the catch test in a browser worker.

```sh
node --test examples/catch.test.mjs
```

The test checks separation, fuel exhaustion, engine loss, a missed approach and a second catch.
It then removes support under the stationary booster and checks that it falls.

## Open another place

```sh
WORLD="/absolute/path/to/place.rbxlx" npm start
```

Open [the full player](http://127.0.0.1:4173/?play) or use [the built-in controls](http://127.0.0.1:4173/?play&nocore).
Set `WORLD` to the absolute path of a trusted `.rbxl` or `.rbxlx` file to run another place.
Running `npm start` by itself opens the included baseplate.

The full player reads [client packages](web/server/packages.mjs) from `ROBLOX_PACKAGES` or `~/Library/Application Support/Rook/content/packages`.
This repository does not include those assets.
Missing packages or remote avatar items can trigger a content warning.

## Inside the engine

| Component | What it does |
| --- | --- |
| [Simulation](web/browser.rs) | Runs [Rook](engine/rook/) in a worker, advances physics and sends scene changes to the renderer. |
| [Renderer](web/draw/) | Turns camera, geometry, lighting and material updates into WebGPU frames. |
| [Editor](player/README.md) | Handles selection, inspection and review of proposed changes. |
| [Headless runner](engine/probe.mjs) | Runs checks against a place from Node and reports the result to the caller. |

The [headless example](examples/harbor.md) checks movement on both the server and the client.
The engine runs independently of any AI service.
The [optional control adapter](player/README.md#optional-ai-control-adapter) connects the editor to an external agent.

Banana Engine is an independent project with partial Roblox compatibility.
Some services, physics behaviors and assets differ from Studio.
See [measured differences](docs/probe.md#studio-physics-measurements-on-2026-12-18) and [renderer limitations](web/GRAPHICS.md#known-gaps).
Use trusted places and scripts.
The local runner executes code and provides no security sandbox.

## Development

Run `npm run check` for source checks and `npm run test:probe` for the headless suite after building the simulation.
The [task index](docs/README.md), [architecture](docs/architecture.md) and [verification guide](docs/contributing/testing.md) cover the editor, rendering and runtime workflows.

## License and credits

Banana Engine's original code and example scripts are licensed under [Apache 2.0](LICENSE).
Both stages adapt [SpaceX Starship Block 3](https://sketchfab.com/3d-models/spacex-starship-block-3-6f6c6f88a3eb4b4d822fdca66733fbb2) by [Clarence365](https://sketchfab.com/clarence365) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See [Starbase credits](examples/starbase/CREDITS.md) for the model changes and imagery sources.
The Starbase terrain contains modified Copernicus Sentinel data 2026 from [Sentinel-2](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RPP_20260313_0_L2A).
The pad area uses USDA National Agriculture Imagery Program aerial imagery from October 14, 2024, via [Planetary Computer](https://planetarycomputer.microsoft.com/dataset/naip).
The facility layout, terrain heights and descent are approximations.
The simulation builds on the work of the [Rook contributors](engine/rook/NOTICE).
The vendored sources retain their licenses for [Rook](engine/rook/LICENSE), [meshoptimizer](web/vendor/meshoptimizer/LICENSE.md) and [Rapier](web/vendor/rapier3d/LICENSE-APACHE).

Roblox is a trademark of Roblox Corporation.
Roblox Corporation does not sponsor or endorse Banana Engine.
