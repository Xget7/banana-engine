# Banana Engine

Simulate Roblox physics in your browser.
Banana Engine opens `.rbxl` and `.rbxlx` places, runs server and client Luau, and renders the world with WebGPU.
[Rook](https://github.com/AsyncFinn/rook), a Rust simulation compiled to WebAssembly, runs in a web worker.

[![Super Heavy between the catch arms at Boca Chica in Banana Engine](docs/media/catch.jpg)](https://github.com/Xget7/banana-engine/releases/tag/starbase-v)

[Watch Starbase V in Full HD](https://github.com/Xget7/banana-engine/releases/tag/starbase-v) | [Run the world](#run-the-world) | [Inspect the place](examples/catch.rbxlx)

## Can the tower catch Super Heavy?

At Boca Chica, 33 engines lift Starship and Super Heavy off the pad.
Starship lights six engines while the stages are still joined.
The weld releases.
Starship keeps climbing.
Short bursts of gas help turn Super Heavy back toward the coast.

In the standard flight, thirteen engines brake the booster.
Three stay lit and pivot to steer the final approach.
The tower arms swing in as the booster moves between them.
When the engines cut out, gravity closes the last gap.
Two steel fittings land on the rails and the carriage dips under the load.
Both rails have to hold before the crew celebrates.

**Try to break the catch.**
Press **F** to start short on methane or **M** to miss the tower.
The [flight test](examples/catch.test.mjs) also removes the supports one at a time.
Losing one clears the catch signal.
Losing both drops the booster.

### Inside the flight

The [server script](examples/catch.rbxlx) tracks methane, liquid oxygen and the mass of each stage.
It applies impulses for thrust, drag and steering.
During the unpowered return, short bursts of gas from six vents make small corrections to the booster's attitude.
The client uses the same flight state to drive the cameras, [exhaust and vapor](examples/starbase/film.js), and sound.

The [combustion shader](examples/starbase/combustion.js) reads the recent propellant flow and estimated temperature of each engine bank.
Each [exhaust jet](examples/starbase/exhaust.js) starts at a moving nozzle, expands and mixes with its neighbors.
When a valve closes, the last gas travels away from the nozzle while the metal cools.
[Heat stains](examples/starbase/steel.js) follow the steel as the booster turns.
Eight R15 operators in the control room react when both arms take the load.

### Film and live replay

The original 114-second film opens over the production site and follows State Highway 4 to the tower.
For each of the 3,420 frames, Banana Engine rendered eight slightly offset views of the same instant at 3840 × 2160 with 4× MSAA.
The recorder averaged them in linear light on the GPU.
For the slowest shots, the engine rendered an extra view halfway between consecutive physics steps.

The real-time player renders one view per frame.
The standard flight takes about 49 seconds.
The live cinematic replay spans 3 minutes and 8 seconds, including a 10-second camera pass from the factory to the launch pad.
A telephoto shot from the coast follows [reentry](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema&chapters&onboardAudio&scene=entry) and widens to reveal the tower as Super Heavy straightens.
Scattered clouds drift between the observer and the booster until it drops below them.
Distance softens the rumble and high frequencies of the engines while radio calls stay clear.
A glow builds around the skirt, then fades as the booster slows.
The metal retains some heat when the engines restart.
The [landing sequence](examples/starbase/CREDITS.md#starship-and-super-heavy) recreates a burn that steps down from twelve engines to five and finally two.
The **Tres Raptor** chapter shows the three-engine approach.

In the replay, [WebGPU shaders](examples/starbase/rays.js) trace reflected and shadow rays against the vehicle, the moving arms and the launch site.
During the flyover, the factory casts shadows across the yard.
Ambient occlusion darkens the joints between girders and the foot of each hangar where nearby surfaces block the sky.
The [material pass](examples/starbase/steel.js) uses depth to reconstruct this light at the canvas resolution from one sample per 2 × 2 pixels.
The ray tracer runs in shaders and needs no hardware ray tracing API.

The world uses one stud per meter and gravity of 9.81 studs per second squared.
Flight distances and times are compressed.
Guidance follows a scripted approach and the collision shapes simplify the hardware.
This game model cannot predict real flight performance.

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
The [live replay](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema&chapters&onboardAudio) opens over the high bays.
The chapter menu jumps to individual scenes, including the 33 engines at liftoff, hot staging and the side view of the catch.
In replay mode, **Space** pauses the flight and **R** restarts the selected chapter.
The [replay without ray tracing](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema&chapters&onboardAudio&raytrace=0) keeps the same cameras and effects.
The [raw view](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&raw) skips the exhaust, vapor, heat stains and color grade.
The player uses a fallback avatar when the standard character packages are absent.

With [Chrome configured](web/chrome.mjs), the flight test runs the physics in a worker.
The [replay test](examples/replay.test.mjs) checks the ground camera framing, engine steering, cutoff and capture across scene changes.
The [exhaust test](examples/raptors.test.mjs) checks plume motion, ignition through clouds, nozzle counts, entry heating and heat stains.
The [ray tracing test](examples/rays.test.mjs) checks which triangles the GPU hits and whether they are close enough to block the light.

```sh
node --test examples/catch.test.mjs examples/replay.test.mjs examples/raptors.test.mjs examples/rays.test.mjs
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
See the [known differences](docs/differences.md) and the ticket that tracks each one.
Use trusted places and scripts.
The local runner executes code and provides no security sandbox.

## Development

To fix a difference with Studio, alone or with a coding agent, follow the [contribution steps](CONTRIBUTING.md).
`npm run parity` shows what differs today against results recorded in Roblox Studio.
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
The [lagoon shader](examples/starbase/coast.js) adapts Infinite Ocean by KashTheKing under the [MIT license](examples/starbase/Infinite-Ocean-LICENSE.txt).
The [third-party notices](THIRD_PARTY_NOTICES.txt) list every package in the builds with its license.
The vendored sources retain their licenses for [Rook](engine/rook/LICENSE), [meshoptimizer](web/vendor/meshoptimizer/LICENSE.md) and [Rapier](web/vendor/rapier3d/LICENSE-APACHE).

Roblox is a trademark of Roblox Corporation.
Roblox Corporation does not sponsor or endorse Banana Engine.
