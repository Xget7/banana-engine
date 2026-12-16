# Diagnose missing content

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

```sh
bash web/render-lab/private.sh failures jobs1
export TRACE_FAILURES=1 SIM="$PWD/out/render-lab/jobs1"
node web/render-lab/record.mjs small trace-small1
node web/render-lab/record.mjs clearview trace-city1
unset TRACE_FAILURES SIM
```

The private loader emits a marker at the same point it increments FAILED, once per coalesced job.
The key is BLAKE3 over the debug representation of the reference and requested type, comparable within the same source version.
The trace labels resolution versus decode, requested type, Rook failure kind and whether the error explicitly says the request missed the offline replay cache.
It never copies raw error messages or URLs.
The recorder checks the marker count against the cumulative loader count on every packet.
A missing marker or invalid field stops capture.
The frame in the manifest is the first packet reporting completion.
Several jobs may refer to one key.
HTTP requests and dependent instances have different cardinality.

The original captures retain only counters.
New recordings `jobs-small-2` and `jobs-clearview-2` used the same world files, offline relay and private simulation `898cd95d841e6033`.
They are separate generations.
BananaEngine again requested 3165 jobs, with 124 failures across 108 distinct keys.
The old recording had 127 failures.
No attribution of the three-job difference is possible from the old counters.
Both small keys recur in the city, including the audio twice.

| Recorded cause | BananaEngine jobs | Small jobs | Evidence |
| --- | ---: | ---: | --- |
| Offline cache miss | 54 | 0 | 52 Texture(0), 2 Image |
| Forbidden | 53 | 0 | 28 Audio, 22 Texture(0), 2 Mesh, 1 Model |
| Not found | 5 | 2 | 4 Audio and 1 Image in the city, 1 each in small |
| Invalid during decode | 12 | 0 | 11 Mesh, 1 Texture(0) |

Resolve cache gaps separately from access restrictions.
Retain an authorized local sample for each decoder failure before changing the codec.
A complete relay alone cannot establish a clean scene.
No failed job is waived.

## Prepare client packages

Pin `ROBLOX_PACKAGES` to the same private package directory for every web run.
The browser mounts these files locally and never asks the deployment server for missing packages.
If an existing package set is missing Studio textures or sounds, use Rook's native resolver on a private copy.
Rook can replace packages when the client version changes, so finish preparation before collecting either baseline.

```sh
export ROOK_DATA_DIR="$PWD/out/replay-client"
export ROBLOX_PACKAGES="$ROOK_DATA_DIR/content/packages"
mkdir -p "$ROOK_DATA_DIR/content"
cp -R "$HOME/Library/Application Support/Rook/content/packages" "$ROBLOX_PACKAGES"
(cd engine/rook && cargo xtask content \
  rbxasset://textures/AnimationEditor/FaceCaptureUI/FlashingDot.png \
  rbxasset://sounds/action_falling.ogg rbxasset://sounds/oof.ogg)
```

The example uses the macOS package location and a new destination.
Verify the required files exist in the copy, including other packages used by the place.
An installed player can also satisfy a native lookup without preparing the browser's copy.
For legacy sound requests, an exact match wins over the installed Ogg alternatives.
The modern death sound may differ from the original MP3.
For a single legacy XML Decal requested as an image, the resolver follows its asset reference once.
Raw model requests still receive the original bytes.

## Repair a private replay cache

Run a separate online preparation pass with the same world, packages and add-on.
Use a private copy of the cache to preserve the original evidence.
Set `ROBLOX_OPEN_CLOUD_API_KEY` in the server environment when available.
Never include a key, a private capture or an asset URL in a report.

```sh
export RELAY_CACHE="$PWD/out/repaired-cache"
cp -R out/relay-cache "$RELAY_CACHE"
WARM_ASSETS=1 node web/checks/loading/bench.mjs small prepare
WARM_ASSETS=1 node web/checks/loading/bench.mjs clearview prepare
node web/checks/loading/bench.mjs small offline
node web/checks/loading/bench.mjs clearview offline
```

Choose a new cache directory and fresh labels each time.
Preparation retains complete downloads, including expired locations whose CDN data is still available.
It can contact Roblox for missing asset locations, CDN files and the player's single thumbnail lookup.
Only completed thumbnail responses are stored, keyed by the exact request body.
Other API calls and texture batch negotiation stay offline.
The loader can still request the source texture when a transcode is unavailable.
A batch miss alone does not identify a failed job.

Preparation reports have `replay: false` and cannot pass the loading comparison gate.
For each subsequent offline run, check `relay.forwarded` is zero, `end.pending` is zero and the scene inventory is intact.
Compare `end.failed`, including jobs requested after entry.
A fresh refusal, an absent package file or a union with no geometry still counts as a failure.

## Check repeatability after recovery

Use the same private cache and the fixed lighting budget for both independent replays.
The recording includes a camera turn and return.

```sh
export WEB_DETAIL=1 HIERARCHY=1 MESH_UV=1 MAPLESS=1 SKY_SAMPLING=1 ORGANIC_PROJECTION=1 OPAQUE_PART=1
bash web/render-lab/private.sh settled recovery-images
for world in small clearview; do
  STABLE_CONTENT=1 node web/render-lab/record.mjs "$world" "$world-recovered"
  STABILITY=1 node web/render-lab/bench.mjs "$world-recovered" "$world-stability" recovery-images
done
```

The recorder waits for ten simulated seconds without new or pending content after entry.
The comparison rejects a recording with jobs pending at either end or new requests during the turn.
The command checks all 72 full-resolution frames twice in fresh browser profiles.
A blank or frozen image cannot pass.
A change in the RGBA hash, camera, scene, detail settings or triangle counts fails the comparison and lists the frame index.
A stable result covers the captured inputs only.
Inspect `completeWorld` separately before making a claim about all assets.

## December 15 recovery check

The baseline and repaired browser runs used the same two private places, package files and gameplay renderer.
The simulation, resolver and relay capture changed together.
The count is per loader job after entry, including late requests.
The player warning follows subsequent failures until dismissed.
The entry snapshot remains available as `atReady`.

| Place | Jobs | Failed before | Failed after | Meshes before | Meshes after |
| --- | ---: | ---: | ---: | ---: | ---: |
| Small | 223 | 50 | 0 | 19 | 63 |
| Clearview | 3,215 | 103 | 66 | 1,970 | 1,970 |

No jobs were pending and neither offline run forwarded any requests.
The Clearview trace found no new failed job keys.
Roblox refused 55 jobs, covering 28 audio, 24 texture, two mesh and one model requests.
The other 11 are union assets without renderable geometry.
Ten carry only a `CSGK` pointer and one has no mesh data.
Recovering those jobs needs authorized source assets with geometry or a replacement from the place owner.

Both settled recordings covered the full job counts in the table.
All 72 full-resolution frames matched on two independent replays of each recording in Chrome on macOS.
Only the small recording passed the separate completeness check.
This measures repeatability with fixed lighting work, without asserting that different devices or independent live sessions render identical images.
