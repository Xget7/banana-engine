# Harbor

[![A ferry approaching the lighthouse in the Harbor example](../docs/media/harbor.jpg)](../docs/media/banana-engine.mp4)

[Watch the 20-second demo](../docs/media/banana-engine.mp4) | [Open the place source](harbor.rbxlx) | [Read the Luau check](ferry.luau)

In Harbor, a server script builds the islands and moves the ferry around the lighthouse.
You can walk down the pier in the browser or run the same place under Node to check that the ferry moves on both the server and the client.
The demo uses a scripted camera and frames captured from Banana's WebGPU renderer.

```sh
WORLD="$PWD/examples/harbor.rbxlx" npm start
```

Open [the full player](http://127.0.0.1:4173/?play) or use [the built-in controls](http://127.0.0.1:4173/?play&nocore).
Set `WORLD` to the absolute path of a trusted `.rbxl` or `.rbxlx` file to run another place.
Running `npm start` by itself opens the included baseplate.

The full player reads [client packages](../web/server/packages.mjs) from `ROBLOX_PACKAGES` or `~/Library/Application Support/Rook/content/packages`.
This repository does not include those assets.
Missing packages or remote avatar items can trigger a content warning.

## Test the ferry without a browser

Only the simulation build (`npm run build:sim`) is required for this example.
The [probe](../docs/probe.md#runtime-protocol) runs one local simulation in a separate Node process.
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
