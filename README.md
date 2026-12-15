# Banana Engine

Banana Engine loads Roblox places, simulates client and server Luau in Rook, renders the scene with WebGPU and hosts the Banana editor.
The engine can also run a candidate world headlessly and report whether host-selected behavior checks passed.

## Start with the included baseplate

Follow the [setup guide](docs/contributing/setup.md) to install the pinned toolchains and fetch the Rust dependencies.
From the repository root, run

```sh
npm ci
npm run check
npm run build
npm start
```

Open [the editor](http://127.0.0.1:4173/?play) in a WebGPU-capable browser.
The root launcher defaults to the included baseplate.
To edit a local place, run `WORLD=/absolute/path/to/place.rbxl npm start`.
Keep private places and credentials outside Git.
The simulation, rendering and local commands work without a control adapter.

## Module interfaces

| Module | Input | Output |
| --- | --- | --- |
| [Rook](engine/rook/) and [simulation host](web/browser.rs) | Place data, Luau, user events and simulation steps | DataModel state, physics, logs and frame packets |
| [Web renderer](web/draw/) | Frame packets, meshes, textures and camera state | WebGPU frames and rendering statistics |
| [Editor](player/README.md) | Selection, commands, user review and optional control responses | Proposed changes and approved editor actions |
| [Behavior probe](docs/probe.md) | Candidate bytes on stdin, server probe and optional client probe | A versioned completion line or a failed process |

[Banana Harness](https://github.com/Xget7/banana-harness) owns inference, model routing, MCP, the edit DSL and offline revision checks.
To connect the two, supply an explicit [control adapter](player/README.md#optional-ai-control-adapter) to the editor or install a [verified probe bundle](docs/probe.md) on the harness host.
Neither repository needs a specific filesystem location relative to the other.

## Development

- [Task index](docs/README.md) for builds, module owners, checks and experiments.
- [Architecture](docs/architecture.md) for allowed dependencies and the source revision used at extraction.
- [Interface design](DESIGN.md) for editor changes.
- [Verification](docs/contributing/testing.md) for the engine, editor and headless probe suites.

Rook retains its [license](engine/rook/LICENSE) and [notices](engine/rook/NOTICE).
The vendored [meshoptimizer](web/vendor/meshoptimizer/LICENSE.md) and [Rapier](web/vendor/rapier3d/LICENSE-APACHE) license files remain with the sources.
