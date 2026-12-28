# Banana Engine

Run Roblox place files in a browser and test their behavior from the command line.
Banana Engine runs client and server Luau through [Rook](https://github.com/AsyncFinn/rook).
The Rust simulation runs as WebAssembly in a web worker while WebGPU renders the scene.

[![A ferry approaching the lighthouse in the Harbor example](docs/media/harbor.jpg)](docs/media/banana-engine.mp4)

[Watch the 20-second demo](docs/media/banana-engine.mp4) | [Open the place source](examples/harbor.rbxlx) | [Read the Luau check](examples/ferry.luau)

In Harbor, a server script builds the islands and moves the ferry around the lighthouse.
You can walk down the pier in the browser or run the same place under Node to check that the ferry moves on both the server and the client.
The demo uses a scripted camera and frames captured from Banana's WebGPU renderer.

## Run Harbor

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
WORLD="$PWD/examples/harbor.rbxlx" npm start
```

Open [the local player](http://127.0.0.1:4173/?play) in a WebGPU-capable browser.
To load another place, set `WORLD` to the absolute path of a trusted `.rbxl` or `.rbxlx` file.
Running `npm start` by itself opens the included baseplate.

The full player reads [client packages](web/server/packages.mjs) from `ROBLOX_PACKAGES` or `~/Library/Application Support/Rook/content/packages`.
This repository does not include those assets.
For the built-in controls and camera without Roblox core scripts, open [the local player in nocore mode](http://127.0.0.1:4173/?play&nocore).
Harbor can load with a content warning when client packages or remote assets such as avatar items are unavailable.

## Test the ferry without a browser

Only the simulation build (`npm run build:sim`) is required for this example.
The [probe](docs/probe.md#runtime-protocol) runs one local simulation in a separate Node process.
It reads the place from standard input and runs the two Luau files on the server and client respectively.
Here both sides use the same check.

```sh
node engine/probe.mjs banana-probe-v1 examples/ferry.luau examples/ferry.luau < examples/harbor.rbxlx
```

```text
banana-probe-v1 behavior=passed steps=180 server=passed client=passed
```

Each side samples the ferry's position twice, half a second apart.
If either side sees two studs of movement or less, the process exits with a failure.
The probe runs without rendering or core scripts.
It only checks the behavior specified in the supplied Luau.

## Inside the engine

| Component | What it does |
| --- | --- |
| [Simulation](web/browser.rs) | Runs [Rook](engine/rook/) in a worker, advances physics and sends scene changes to the renderer. |
| [Renderer](web/draw/) | Turns camera, geometry, lighting and material updates into WebGPU frames. |
| [Editor](player/README.md) | Handles selection, inspection and review of proposed changes. |
| [Headless runner](engine/probe.mjs) | Runs checks against a place from Node and reports the result to the caller. |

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

Banana Engine's original code and Harbor example are licensed under [Apache 2.0](LICENSE).
The simulation builds on the work of the [Rook contributors](engine/rook/NOTICE).
The vendored sources retain their licenses for [Rook](engine/rook/LICENSE), [meshoptimizer](web/vendor/meshoptimizer/LICENSE.md) and [Rapier](web/vendor/rapier3d/LICENSE-APACHE).

Roblox is a trademark of Roblox Corporation.
Roblox Corporation does not sponsor or endorse Banana Engine.
