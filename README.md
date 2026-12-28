# Banana Engine

Simulate Roblox physics in your browser.
Banana Engine opens `.rbxl` and `.rbxlx` places, runs server and client Luau, and renders the world with WebGPU.
[Rook](https://github.com/AsyncFinn/rook), a Rust simulation compiled to WebAssembly, runs in a web worker.

[![Super Heavy between the catch arms at Boca Chica in Banana Engine](docs/media/catch.jpg)](docs/media/catch.mp4)

[Watch the one-minute flight](docs/media/catch.mp4) | [Run the world](#run-the-world) | [Inspect the flight](examples/catch.rbxlx)

## Can the tower catch Super Heavy?

At Boca Chica, 33 engines lift the stack off the pad.
Starship lights its six engines while the stages are still joined.
The weld releases, the ship keeps climbing and Super Heavy turns back toward the coast.

The booster lights 13 engines to brake, then three carry it through the final approach.
All three shut down just above the tower arms.
Gravity closes the last gap.
Two steel fittings land on the rails, the carriage gives under the load, and the crowd reacts once both supports hold.

**The catch can fail.**
Press **F** to start short on methane or **M** to miss the tower.
The [flight test](examples/catch.test.mjs) goes further and removes the supports one at a time.
Losing one clears the catch signal.
Losing both drops the booster.

The [server script](examples/catch.rbxlx) tracks methane, liquid oxygen and stage mass, applies impulses for thrust and drag, and steers by changing angular velocity.
The cameras and [WebGPU effects](examples/starbase/film.js) follow the same simulation.
Banana captured each frame at 3840 × 2160 with 4× MSAA.
The 1080p film stretches 39.5 seconds of simulation to a minute by slowing the launch, separation, landing burn and catch.

In two 40-second runs at native 1920 × 1080, the player averaged 59.4 fps after loading.
Both ran in headless Chrome 159 on Ubuntu with a Ryzen 5 2600 and a 6 GB RTX 2060.
With other builds competing for CPU time, one run on the same machine averaged 10.3 fps.

This is a game simulation.
Distances and times are compressed, guidance follows a scripted approach and the arms close on a timer.
The collision shapes simplify the hardware.
The model cannot predict real flight performance.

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

Open [Starbase](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on) in a WebGPU-capable browser.

| Key | Flight experiment |
| --- | --- |
| **R** | Launch both stages and follow Super Heavy back to the tower. |
| **F** | Start with less methane and watch the landing burn cut out early. |
| **X** | Lose four engines during the landing burn and brake longer on the remaining nine. |
| **M** | Aim 18 studs beyond the catch point. |
| **C** | Switch between the flight cameras and a walking view with **WASD**. |

The launcher waits for assets to load before liftoff.
It serves the [local meshes, textures and audio](examples/starbase/packages/) alongside the place.
The [cinema setting](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema) takes more samples through the vapor.
The [raw view](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&raw) skips the exhaust, vapor and color grade.
The player uses a fallback avatar when the standard character packages are absent.

With [Chrome configured](web/chrome.mjs), the flight test runs the physics in a worker and the [exhaust test](examples/raptors.test.mjs) counts the lit nozzles in WebGPU frames.

```sh
node --test examples/catch.test.mjs examples/raptors.test.mjs
```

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
Elevation comes from [USGS 3DEP](https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer) and the Earth backdrop uses NASA EOSDIS GIBS imagery.
The facility layout, terrain heights and descent are approximations.
The simulation builds on the work of the [Rook contributors](engine/rook/NOTICE).
The vendored sources retain their licenses for [Rook](engine/rook/LICENSE), [meshoptimizer](web/vendor/meshoptimizer/LICENSE.md) and [Rapier](web/vendor/rapier3d/LICENSE-APACHE).

Roblox is a trademark of Roblox Corporation.
Roblox Corporation does not sponsor or endorse Banana Engine.
