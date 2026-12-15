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

## Full resolution

Both players keep scene resolution and LOD scale at 1, including on a high-density canvas.
Both use distance-based mesh detail, small distant proxies, a 1.5-pixel projected radius cutoff and the original physically based lighting.
The `quality` build fades fine normal maps and narrows distant shadow filtering as each pixel covers more of the scene.
Zooming restores detail.
The `native` control keeps the original material and shadow filters.

```bash
lab=web/render-lab/visibility
bash "$lab/run.sh" native native-01
bash "$lab/run.sh" quality quality-01
bash "$lab/live.sh" native-01 player full
bash "$lab/live.sh" quality-01 player full
bash "$lab/run.sh" play quality-01
```

Use a settled original renderer as the first argument after the report name to include geometry changes in the comparison.
Use the native control first to isolate shading changes.
The screen report compares three frames and counts every changed pixel once, including changes to alpha.
Mean RGB error is the mean absolute difference per color channel from 0 to 255 across the entire frame.
Add `SAVE_SHOTS=1` to the screen command to keep verified PNGs next to the JSON report.
The image run checks every recorded view and repeats the control.

```bash
bench=web/render-lab/bench.mjs
SCREEN=1 node "$bench" bananaengine-raw screen-01 native-01-img quality-01-img
IMAGES=1 node "$bench" bananaengine-raw images-01 native-01-img quality-01-img
node web/render-lab/visibility/report.mjs out/render-lab/{screen-01,images-01}.json
```

## Temporal reconstruction and still cameras

Both private builds use the fast material and geometry settings.
The `temporal` build uses prior frames while moving.
The `edge-rest` build uses the [single-frame edge filter](../spatial/edge.patch) instead.
Each renders at half width and height in motion, then at canvas resolution after half a second with a stable camera.
The UI always renders at canvas resolution.
Translation, rotation and field of view are measured against the start of the pause so a slow pan resets it.
The `rest` benchmark checks the scene dimensions after releasing movement, moving again and stopping a second time.
The extra key presses happen after the timed walk.

```bash
lab=web/render-lab/visibility
bash "$lab/run.sh" spatial-control baseline-01
bash "$lab/run.sh" temporal temporal-01
bash "$lab/run.sh" edge-rest edge-01
bash "$lab/live.sh" temporal-01 player rest
bash "$lab/live.sh" edge-01 player rest
bash "$lab/run.sh" play temporal-01
```

The control creates a full-resolution replay and one with the original spatial filter at half scale.
The temporal replay holds the scene at half scale so a pause cannot hide the cost or change the comparison.
The first renderer in the command below supplies the full-resolution reference.
All later builds must draw the same geometry at 640 × 406 onto a 1280 × 812 canvas.
The normal full-resolution gate remains separate.

```bash
UPSCALE=1 SCREEN=1 SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw reconstruct-01 baseline-01-full baseline-01-img edge-01-img temporal-01-img
node web/render-lab/visibility/report.mjs out/render-lab/reconstruct-01.json
```

## Distant geometry at rest

The `temporal-detail` player restores native resolution at 0.5 seconds and tightens the small-object and proxy thresholds at 1 second.
The moving camera uses the same temporal filter as `temporal`.
The replay for this build holds the final still state at every checkpoint.
The `detail-reference` replay keeps frustum selection and the authored LODs but disables the size cutoff and proxy substitution.
Build it from the same label as the temporal detail player.
Use a new label for each experiment.

```bash
lab=web/render-lab/visibility
bash "$lab/run.sh" temporal-detail vista-01
bash "$lab/run.sh" detail-reference vista-01
bash "$lab/run.sh" spatial-control baseline-02
SCREEN=1 SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw horizon-01 vista-01-reference baseline-02-full vista-01-img
node "$lab/report.mjs" out/render-lab/horizon-01.json
bash "$lab/live.sh" vista-01 player detail
bash "$lab/live.sh" vista-01 player spawn
PORT=4184 bash "$lab/run.sh" play vista-01
```

The `detail` walk samples the refined view, movement, native resolution and the refined view again.
Compare geometry at the same camera position.
A count of proxies can rise when more small objects become visible.
The `spawn` sample measures sustained still performance separately.

## Visible mesh detail

Run `bash web/render-lab/visibility/run.sh lod-map pixels-01` with a fresh label.
Open `out/render-lab/pixels-01-map.html` next to its PNGs.
Regenerate the overlays and JSON from the saved shots with `node web/render-lab/visibility/map.mjs pixels-01`.

The private builds use the same baked mesh levels, settled lighting, camera packets, native resolution and 4× MSAA.
They select the finest level, the usual distance policy, the coarsest permitted level and the finest level again.
Precise meshes stay at full detail.
The map checks the saved pixel hashes and compares final RGBA values at frames 0, 35 and 71.
A pixel that differs between the two reference runs is always marked unstable.
The optional tolerance of 8 per channel is a diagnostic filter for small differences, with no claim about human perception.

Dark pixels match the reference under both policies.
Cyan means only normal matches, violet means only coarse matches, and red means neither matches.
Yellow marks unstable pixels.
These are whole-frame substitutions, including changes to shadows and postprocessing.
Matching pixels can include sky, unchanged meshes and covered surfaces.
The percentages measure sensitivity to mesh detail and cannot predict asset bytes, GPU savings or safe per-object removals.

If a competing browser invalidates a run, repeat the captures with a fresh report label using the same builds.

```bash
SCREEN=1 SAVE_SHOTS=1 node web/render-lab/bench.mjs bananaengine-raw pixels-02 pixels-01-full pixels-01-normal pixels-01-low pixels-01-full
node web/render-lab/visibility/map.mjs pixels-02
```

## Camera occlusion

Run from the repository root with a fresh label and a quiet GPU.

```bash
lab=web/render-lab/visibility
bash "$lab/run.sh" occlusion cover-01
bash "$lab/run.sh" occlusion-player cover-01
bash "$lab/live.sh" cover-01 player walk
bash "$lab/run.sh" play cover-01
```

The first command builds two private renderers from the same source snapshot.
Both use the same baked mesh levels, dense mesh frustum tests, native resolution, 4× MSAA and settled lighting.
Only the candidate builds the [camera depth grid](../../../docs/web/visibility.md#proof-for-a-covered-tile).
The player uses the usual adaptive settings and lighting budget.

The replay runs control, candidate and control again.
The report checks all 72 RGBA hashes, camera and quality settings, unchanged shadow triangles and agreement between rejected slots and reduced main geometry.
Slots count draws of an instance, so a multipass object can count more than once.
The fraction removed uses totals across the recording.
A recording with missing content remains diagnostic even when every pixel matches.

To repeat an interrupted series without rebuilding, use a new report name.

```bash
IMAGES=1 node web/render-lab/bench.mjs bananaengine-raw cover-repeat cover-01-frustum cover-01-cull
node web/render-lab/visibility/occlusion.mjs out/render-lab/cover-repeat.json
```

Measure wall time separately with both orders on a quiet machine.
Inspect each row for a competing browser before interpreting its timing.
The timings include queue completion and exclude the three captured images.

```bash
SCREEN=1 node web/render-lab/bench.mjs bananaengine-raw cover-01-speed cover-01-frustum cover-01-cull cover-01-cull cover-01-frustum
bash web/render-lab/visibility/run.sh report cover-01
```
