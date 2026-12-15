# Set up Banana Engine

Start with Node 24.12 or later, npm, Git, rustup, a C++ compiler, ShellCheck and uv.
The [Rust pin](../../rust-toolchain.toml) selects the compiler, rustfmt, Clippy and the renderer target.
On macOS use the Xcode command line tools.
Run the following commands at the repository root.

```sh
npm ci
npm run check
```

The source checks do not require a built player, live inference or private places.
To install the optional local Git hooks after reviewing them, run `npm run hooks`.

## Build the player

Install [the Emscripten SDK and Rust dependencies](../web/setup.md).
Use the version of wasm-bindgen pinned by [the renderer](../../web/draw/Cargo.toml).

```sh
cargo install wasm-bindgen-cli --locked --version 0.2.130
npm run build
npm start
```

This builds the simulation, renderer and editor model inspector.
The default root launch opens the included baseplate on [port 4173](http://127.0.0.1:4173/?play).
Choose another port with `PORT=4180 npm start`.
To select a private place, use `WORLD=/absolute/path/to/world.rbxl npm start`.
The direct player scripts retain their Clearview default for existing test setups.

See [verification](testing.md) for the input requirements of each additional suite.
The [editor guide](../../player/README.md) covers optional inference through a trusted local module.
