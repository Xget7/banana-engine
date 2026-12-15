# Test gameplay on another GPU

Start the local player with `sh player/start-city.sh` from the repository root.
Open [the gameplay benchmark](http://127.0.0.1:4173/?play&benchmark) on the test machine.
On a managed test deployment, append `&benchmark` to its existing `?play` URL.
Keep private world files, capture packets and developer servers off the public internet.

Use [full-resolution gameplay](http://127.0.0.1:4173/?play&nativeResolution&benchmark) to test the cost of drawing the scene at the canvas's physical dimensions on every frame, including at Windows display scales above 125%.
This mode requests a high-performance adapter, keeps the usual mesh detail governor and can increase power consumption.
The browser and operating system choose the GPU.
Ordinary gameplay still adapts render resolution.
In worlds over 10,000 entries, both modes also use [screen-space mesh and material detail](visibility.md#interactive-detail-in-large-worlds).
This includes sessions with a player profile or an imported place ID.
To compare authored geometry and full materials at the same physical resolution, use [the sharp control](http://127.0.0.1:4173/?play&sharp&nativeResolution&benchmark).
This disables the radius cutoff, mesh proxies and distant shader while keeping camera occlusion and the existing authored mesh LOD governor.

1. Use the same world, browser version, window size, zoom and power mode for each pair.
   If the player redirects to a profile, append the options to the redirected address to keep the same avatar.
   Leave the camera at spawn for a stationary run.
   Record a moving run separately if the problem occurs during movement.
2. After initial loading settles, the meter warms up for two seconds and measures fifteen seconds of gameplay.
   Hiding the tab, changing the canvas size or loading another asset batch restarts the sample.
3. Select **Save report** and review the JSON before sharing it.
   The player downloads the file locally and suppresses periodic performance posts in this mode.
   Ordinary game requests continue.
   The report excludes the page URL, player details, raw adapter description and world content.
4. Include the build label, OS, browser version, GPU model and whether you moved when sending a report.
   Prefer `adapterSource` of `device`, which identifies the adapter the renderer used.
   Older renderers report `startup`, a preliminary query that may select a different adapter on a laptop.
   Vendor and architecture may be empty.
   Keep fallback adapters separate.
   Repeat both builds in reverse order.

Use an Intel integrated GPU, an AMD integrated or discrete GPU, an NVIDIA discrete GPU and Apple silicon as separate test groups.
On Windows, use the same authorized test URL in a WebGPU-capable build of Chrome or Edge.
Run each browser separately and record which GPU the browser actually used if the machine has both integrated and discrete graphics.
Keep each browser and GPU pairing in its own group.
Only count a run as Direct3D 12 when the report shows `backend` of `d3d12` and `adapter.fallback` of `false`.
The backend can be `null` in a regular browser.
For dedicated local testing, [Chrome's WebGPU developer features](https://developer.chrome.com/docs/web-platform/webgpu/developer-features) expose the optional device backend.
Keep the same browser settings in both runs.
The WebGL ANGLE string alone cannot confirm the WebGPU backend.
The shell commands below are for the build machine.
Testers with an existing test URL only need the browser.
Compare frame gaps and simulation rate within each machine.
FPS counts submitted frames.
Divide `within60Hz` by `frames` to find the fraction of submission gaps at or below 16.67 ms.
Each gap is associated with its ending frame.
Check that `nativeFrames` equals `frames` for sustained full resolution.
An older renderer reports `null` when the per-frame check is unavailable.
The final GPU timer and resolution are snapshots.
Check the canvas, scene size, render scale, LOD, sample count and asset failures before interpreting differences.
The `sharp` flag records the requested quality mode.
The `mapless` value identifies a control build (0), experimental shader build (1) or older unlabelled build (null).
A field report can identify slow cases.
Only the [fixed replay comparison](../web-render-loop.md) checks identical camera motion and pixels.

With the offline Clearview inputs installed, run the high-DPI report test and moving route from the repository root.
The walking test requires camera movement, a stable asset set, 4x MSAA and full render scale across sampled frames.
Mesh detail may adapt.

```sh
NATIVE_RESOLUTION=1 node web/checks/loading/benchmark.mjs
WALK=native node web/checks/loading/bench.mjs clearview native-walk 1
```

For a local A/B run, build into empty directories and start one build at a time.
The live player keeps its existing renderer when `DRAW` is unset.

```sh
HIERARCHY=1 MESH_UV=1 MAPLESS=1 bash web/graphics-check.sh ../out/banana/control
bash web/graphics-check.sh ../out/banana/candidate
DRAW="$PWD/out/banana/control" sh player/start-city.sh
# Stop the first player before starting the second on the same port.
DRAW="$PWD/out/banana/candidate" sh player/start-city.sh
```
