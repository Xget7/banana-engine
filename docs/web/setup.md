# Build and serve the web lab

Read the [ownership and publishing agreement](../../web/GRAPHICS.md) first.
Use the [Rust and wasm-bindgen toolchain](../contributing/setup.md#build-the-player) for the renderer.
The tab needs the Emscripten SDK, Node and Google Chrome.
The build scripts look for the SDK in `.tools/emsdk`, or wherever `EMSDK` points.

```sh
git clone https://github.com/emscripten-core/emsdk .tools/emsdk
.tools/emsdk/emsdk install 7.0.5 && .tools/emsdk/emsdk activate 7.0.5
```

The build scripts run Cargo offline.
Install the simulation target and fetch both locked dependency sets from the repository root before the first build.

```sh
rustup target add wasm32-unknown-emscripten
cargo fetch --locked --manifest-path web/host/Cargo.toml --target wasm32-unknown-emscripten --target host-tuple
cargo fetch --locked --manifest-path web/draw/Cargo.toml --target wasm32-unknown-unknown --target host-tuple
```

For Linux Chrome paths and local assets, see [test inputs](../contributing/testing.md#web-test-inputs).

## Build locally

On a fresh checkout, run the following from the repository root.
These commands replace the shared files on an existing installation.
Follow the publishing agreement for backups and rollback before replacing any live build.

```sh
web/draw.sh
web/build.sh
```

For a private build, use fresh directories and set `SIM` and `DRAW` on the server process.

```sh
bash web/graphics-check.sh ../out/local-draw
bash web/build.sh out/local-sim
(cd web && SIM="$PWD/../out/local-sim" DRAW="$PWD/../out/local-draw" PORT=4180 node run.mjs play --serve)
```

## Start the installed build

Run from the repository root with port 4173 free.
Open [the player](http://127.0.0.1:4173/?play) to play the starter world, `web/baseplate.rbxlx`.
Set `WORLD` to an absolute path for a different place.

```sh
(cd web && PORT=4173 node --env-file-if-exists=../.env run.mjs play --serve)
```

The server listens on 127.0.0.1 only.
See [BananaEngine setup](../../player/README.md) for the editor.

An add-on brings a game's own tools, such as an editor or a world's spawn, to the same server and page.
`ADDON` names the directory containing `addon.mjs`.
Relative paths start in the server working directory.
[`web/server/addon.mjs`](../../web/server/addon.mjs) says what an add-on may bring, and `web/addon-check/` is the one the suite plays.

```sh
cd web && PORT=4173 ADDON=./addon-check node --env-file-if-exists=../.env run.mjs play --serve
```
