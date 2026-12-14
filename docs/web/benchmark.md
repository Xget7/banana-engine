# Test gameplay on another GPU

Start the local player with `sh player/start-city.sh` from the repository root.
Open [the gameplay benchmark](http://127.0.0.1:4173/?play&benchmark) on the test machine.
On a managed test deployment, append `&benchmark` to its existing `?play` URL.
Keep private world files, capture packets and developer servers off the public internet.

1. Use the same world, browser version, window size, zoom and power mode for each pair.
   Leave the camera at spawn for a stationary run.
   Record a moving run separately if the problem occurs during movement.
2. After initial loading settles, the meter warms up for two seconds and measures fifteen seconds of gameplay.
   Hiding the tab or changing the canvas size restarts the sample.
3. Select **Save report** and review the JSON before sharing it.
   The player downloads the file locally and suppresses periodic performance posts in this mode.
   Ordinary game requests continue.
   The report excludes the page URL, player details, raw adapter description and world content.
4. Include the build label, OS, browser version, GPU model and whether you moved when sending a report.
   The browser's initial WebGPU adapter query can return an empty vendor or architecture, and a laptop can have multiple adapters.
   Keep fallback adapters separate.
   Repeat both builds in reverse order.

Use an Intel integrated GPU, an AMD integrated or discrete GPU, an NVIDIA discrete GPU and Apple silicon as separate test groups.
On Windows, use the same authorized test URL in a WebGPU-capable build of Chrome or Edge.
Run each browser separately and record which GPU the browser actually used if the machine has both integrated and discrete graphics.
Keep each browser and GPU pairing in its own group.
The shell commands below are for the build machine.
Testers with an existing test URL only need the browser.
Compare frame gaps and simulation rate within each machine.
FPS counts submitted frames.
The final GPU timer and resolution are snapshots.
Check the canvas, scene size, render scale, LOD, sample count and asset failures before interpreting differences.
The `sharp` flag records the requested quality mode.
The `mapless` value identifies a control build (0), experimental shader build (1) or older unlabelled build (null).
A field report can identify slow cases.
Only the [fixed replay comparison](../web-render-loop.md) checks identical camera motion and pixels.

For a local A/B run, build into empty directories and start one build at a time.
The live player keeps its existing renderer when `DRAW` is unset.

```sh
bash web/graphics-check.sh ../out/banana/control
MAPLESS=1 bash web/graphics-check.sh ../out/banana/candidate
DRAW="$PWD/out/banana/control" sh player/start-city.sh
# Stop the first player before starting the second on the same port.
DRAW="$PWD/out/banana/candidate" sh player/start-city.sh
```
