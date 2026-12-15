# Browser visibility tests

Run from the repository root with a local [recording](../../../docs/web/bananaengine-geometry.md#distance-trial).
The runner uses the existing Bash, Rust and Node tools on the build host.
The generated player runs in a WebGPU browser.

```bash
bash web/render-lab/visibility/run.sh all
```

The command prints a build label and stores its files under `out/render-lab`.
Use the printed label to reopen a player or report.
To run individual steps, choose a fresh label and use it throughout.

```bash
runner=web/render-lab/visibility/run.sh
bash "$runner" build trial-01
bash "$runner" images trial-01
bash "$runner" speed trial-01
bash "$runner" report trial-01
bash "$runner" diff trial-01
bash web/render-lab/visibility/live.sh trial-01
bash "$runner" play trial-01
```

Use `play-distance` for the 1.5-pixel trial.
The default port is 4180.
The optional third argument to `run.sh` names another recording.
A fourth argument sets a fresh report name so you can repeat a measurement on the same build.
For example, `bash "$runner" speed trial-01 bananaengine-raw repeat-02` writes `repeat-02-speed.json`.
The `diff` step compares pixels for the original and both radius cutoffs at frames 0, 35 and 71.
The live script exercises the installed simulation at spawn with the adaptive private player.
Pass `distance` as its second argument for the 1.5-pixel variant.
The reporting script also accepts individual replay files.

```bash
node web/render-lab/visibility/report.mjs out/render-lab/trial-01-images.json
```

Check for a competing browser before interpreting any timings.
Replay throughput excludes simulation and display pacing.
The GPU column reports the final timing window.

## Gameplay trial

Use fresh labels for the proxy control and the faster diffuse player.
Both reuse the recording's prepared geometry and the installed simulation.
The fast build also raises the projected radius cutoff from 1.5 to 2 pixels.
See the [tradeoffs and measurements](../../../docs/web/bananaengine-geometry.md#distant-proxies-and-gameplay-lighting).

```bash
lab=web/render-lab/visibility
bash "$lab/run.sh" proxy control-01
bash "$lab/run.sh" fast game-01
bash "$lab/live.sh" game-01
bash "$lab/live.sh" game-01 player walk
node "$lab/report.mjs" out/load-lab/clearview-game-01-player-*.json
bash "$lab/run.sh" play game-01
```

The walk uses the normal adaptive player in a focused tab with alternating forward and backward input.
It checks camera movement, stable content, scale samples and 4× MSAA.
Use the existing fixed-detail walk for full-resolution acceptance.
Each live command prints a report path.
The draw preparation and recording percentiles cover the final 120 frames.
The gameplay frame rate covers the entire steady window.

For the 72-view comparison and intact GPU timings, use the replay builds from the same commands.

```bash
bench=web/render-lab/bench.mjs
IMAGES=1 node "$bench" bananaengine-raw views-01 control-01-img game-01-img
PASS_PROBE=intact node "$bench" bananaengine-raw passes-01 game-01-img
node web/render-lab/visibility/report.mjs out/render-lab/{views-01,passes-01}.json
```
