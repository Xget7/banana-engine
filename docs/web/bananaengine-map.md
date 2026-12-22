# BananaEngine from input to pixels

[Drawings (PDF)](../references/bananaengine-map.pdf) · [Editable diagrams (draw.io)](../references/bananaengine-map.drawio)

**A game step advances the world.**
**A draw submits a picture of it.**
The player can advance the world several times while the GPU finishes an earlier picture.
That is how a character can cross a street at normal speed while the camera looks jerky.

## What runs where

The [BananaEngine player](../../player/README.md) runs the Rook engine in the browser.
Clearview is its default private world.

```mermaid
%%{init: {"theme":"base","themeVariables":{"background":"#fff","primaryColor":"#fff","primaryTextColor":"#000","primaryBorderColor":"#000","lineColor":"#000","edgeLabelBackground":"#fff"}}}%%
flowchart TB
    Host["Local Node server · port 4173"]
    Page["Browser page · play.js"]
    Worker["Web Worker · worker.js"]
    Sim["browser.wasm · Rook session"]
    Draw["draw_bg.wasm · Rook renderer"]
    GPU["WebGPU · Metal on this Mac"]
    Host -->|Player and editor| Page
    Host -->|Place, scripts and assets| Worker
    Page -->|Input and steps due| Worker
    Worker -->|Run the game| Sim
    Sim -->|Scene changes via worker| Page
    Page -->|Apply each packet| Draw
    Draw -->|Submit commands| GPU
    GPU -->|Present| Canvas["Game canvas"]
```

The [Node server](../../web/run.mjs) serves the place, packages, assets and [add-on](../../player/addon.mjs).
The game server and its local client both run inside [one Rook session](../../engine/rook/crates/rook-engine/src/session.rs) in the browser worker.
Replication copies changes from the game server to the client inside that session.
The worker sends a separate rendering message to the page.

The two `.wasm` files contain compiled Rust code that runs in the browser.
The [server configuration](../../web/server/runtime-files.mjs) can point `SIM` and `DRAW` at different private builds.
An experiment can be in the source tree while the installed player still serves earlier binaries.

The [editor](../../player/planner.js) can send an event to [Luau in the session](../../player/planner.luau) to mark a building point.
That edit reaches the screen through the same scene updates as movement.
The [optional AI service and offline spatial kernel](https://github.com/Xget7/banana-harness/blob/d619fccdae17eea7aa22c708dce49c99b46c7387/docs/banana-harness.md) have separate jobs outside the normal frame loop.

## One key press

Hold **W** and follow the next update during ordinary play.
The page [schedules up to four game steps per request](../../web/play.js), with one request outstanding at a time.
The [worker](../../web/worker.js) runs the requested steps before sending one packet.

```mermaid
%%{init: {"theme":"base","themeVariables":{"background":"#fff","actorBkg":"#fff","actorBorder":"#000","actorTextColor":"#000","actorLineColor":"#000","signalColor":"#000","signalTextColor":"#000","labelBoxBkgColor":"#fff","labelBoxBorderColor":"#000","labelTextColor":"#000","loopTextColor":"#000"}}}%%
sequenceDiagram
    participant P as Page
    participant W as Worker
    participant R as Renderer
    participant G as GPU
    P->>W: W pressed, then advance N steps
    loop Each game step
        W->>W: Server step and replication
        W->>W: Client step and camera update
    end
    W-->>P: Camera and scene changes
    alt Two draws pending
        P->>R: stage · update scene and camera
    else Room in the queue
        P->>R: frame · update scene and camera
        R->>G: Submit a new picture
        G-->>R: Completion frees a slot
    end
```

| Unit | What happens | Where to look |
| --- | --- | --- |
| Game step | The target is 60 per second of play. Scripts, animation, physics and other work advance, then the client updates its camera and GUI. | [DataModel frame](../../engine/rook/crates/rook-engine/src/frame.rs) |
| Physics substep | Active simulation uses 240 Hz of game time, normally four substeps per 1/60 second. Idle worlds can skip work. | [Rook and Rapier](../../engine/rook/crates/rook-physics/src/step.rs) |
| Packet | The first snapshot carries the initial scene and installation data. Later snapshots carry the camera and ordered changes, including newly available assets. | [Snapshot](../../web/browser.rs) and [MessagePack format](../../web/wire.rs) |
| Draw | Both `stage` and `frame` consume the packet. Only `frame` submits a picture. The next draw uses the latest state. | [View methods](../../web/draw/src/lib.rs) |

[Local play](../../player/city.js) allows two submitted frames to await GPU completion.
A completion callback frees a slot.
The display may show the picture later.

The [installed run](#reading-f2) counted **1,688 game steps** between the player's readiness signal and the end of the run.
Those steps produced **1,531 packets**.
The page applied **1,294** through `stage` and submitted **237** through `frame`.
These counts include warmup and late asset arrivals.
They come from subtracting `end.atReady` from `end` for the [step, staged and frames counters](../../web/loading.js).

## One object

Imagine an anchored tree beside the character.
Its trunk can block movement, its leaves can be expensive to draw and other trees can share the same mesh.

```mermaid
%%{init: {"theme":"base","themeVariables":{"background":"#fff","primaryColor":"#fff","primaryTextColor":"#000","primaryBorderColor":"#000","lineColor":"#000","edgeLabelBackground":"#fff"}}}%%
flowchart TB
    Part["Part in the game world"]
    Part -->|Rigid joints and ownership| Body["Physics assembly"]
    Body -->|Collision and motion| Pose["Updated position"]
    Pose --> Cache["Client scene cache"]
    Part -->|Shape and appearance| Cache
    Cache -->|Changed entries| Scene["Page copy of the scene"]
    Scene --> Instances["Draw instances"]
    Mesh["Shared mesh · triangles"] --> Instances
    Maps["Textures and material"] --> Instances
    Instances -->|Visible to camera or sun| Passes["Draw commands"]
```

- **Physics** groups rigidly connected parts into [assemblies](../../engine/rook/crates/rook-physics/src/assembly.rs).
  [Ownership](../../engine/rook/crates/rook-lua/src/api/methods/characters/ownership.rs) determines which side simulates each moving assembly.
  A count of scene parts cannot tell you how many bodies are awake.
- **Scene extraction** turns client changes and arriving files into [renderable entries](../../engine/rook/crates/rook-scene/src/frame.rs).
  The [remote scene](../../engine/rook/crates/rook-render/src/remote.rs) tracks which meshes the page already has.
  A tree can stay still while the moving camera changes how it should be drawn.
- **Rendering** can reuse [one mesh across many instances](../../engine/rook/crates/rook-render/src/scene.rs).
  A level of detail (LOD) selects how many triangles to draw.
  [Generated mesh levels](../../web/mesh_lod.rs) affect the rendering packet only, leaving collisions and the saved place intact.

## One pixel

Look through a patch of leaves at an opaque wall.
The renderer can use the wall's depth to reject surfaces behind it.
Several visible leaves in front can still contribute to the same pixel.
If each of two leaves is 50% opaque, the nearer leaf contributes half the blended color, the farther one a quarter and the wall the remaining quarter.

```mermaid
%%{init: {"theme":"base","themeVariables":{"background":"#fff","primaryColor":"#fff","primaryTextColor":"#000","primaryBorderColor":"#000","lineColor":"#000","edgeLabelBackground":"#fff"}}}%%
flowchart TB
    Wall["Opaque wall · color and depth"] --> Far["Blend far leaf"]
    Far --> Near["Blend near leaf"]
    Near --> Final["Post effects, tone mapping and GUI"]
    Final --> Pixel["One canvas pixel"]
    Material["Texture, normal and lighting"] --> Far
    Material --> Near
```

The [main pass](../../engine/rook/crates/rook-render/src/renderer/passes/draw.rs) draws opaque objects and their image layers before ordinary transparent objects, which are sorted back to front.
Each surviving layer can run a [fragment shader](../../engine/rook/crates/rook-render/src/shaders/parts.wgsl), the GPU program that works out its color and opacity.
This can repeat [lighting calculations](../../engine/rook/crates/rook-render/src/shaders/lighting.wgsl) many times for one pixel.
That repeated work is called **overdraw**.

In a [private coverage measurement](bananaengine-transparency.md#where-the-work-remains), tiled transparent surfaces touched about 6% of the image, yet one pixel received 174 layers.
A separate [diagnostic that removed ordinary transparency](bananaengine-gameplay.md#live-gpu-passes) cut the median main pass from 128.39 to 23.00 ms.
It changed the picture and still exceeded the 16.67 ms budget for 60 FPS.

## Reading F2

Press **F2** to see the [rolling meter](../../web/perf.js).
The meter groups work on staged packets into the next submitted frame.
Its `slowest` label ranks the mean values of `step`, `packet`, `draw` and `wait`.
GPU execution is outside that ranking.

**Example from the installed player on the M4 Pro, December 14, 2026**

At spawn in Clearview, the [live probe](../../web/render-lab/live.mjs) measured **8.05 draws/s** while the game advanced **58.08 steps/s**.
Across 113 draw intervals the mean gap was 124.2 ms and the 95th percentile was 170.6 ms.
All 113 missed 16.67 ms.
The median CPU time inside `View.frame` was 5.6 ms, while the [last GPU timing window](../../engine/rook/crates/rook-render/src/renderer/render_scale.rs) reported 123.27 ms.
These clocks overlap and cover different windows.

The last 240-frame F2 report for that run said `slowest: step`.
It averaged 38.42 ms of step work **per draw**, spread over 7.05 game steps.
Dividing the two means gives about **5.45 ms per game step** for all worker step work combined, including scripts and physics.
That label alone cannot isolate physics.

| What you observe | What to separate next | Evidence |
| --- | --- | --- |
| The world takes a long time to open | First picture, entry while streaming, settlement and failed jobs | [Loading states](../../web/loading.js) and [loading experiments](../web-load-results.md) |
| Game speed falls | Cost per step, batched steps, packet construction and delayed requests | [Worker timings](../../web/worker.js) and [packet lab](../web-packet-lab.md) |
| Game speed stays high and FPS falls | CPU submission, GPU execution and gaps between submissions | [Gameplay probe](bananaengine-gameplay.md) and [GPU passes](bananaengine-gameplay.md#live-gpu-passes) |
| The picture softens while the interface stays sharp | Scene resolution, mesh LOD and canvas size | [Adaptive rendering](../web-graphics.md#interactive-rendering) |
| A lab result looks faster than the player | Installed binary hashes, camera, content, detail and whether the simulation ran | [Live builds](../../web/GRAPHICS.md#live), [private experiments](../tickets/GPU.md) and [replay](../web-render-loop.md) |

To repeat the installed measurement with [local test inputs](../contributing/testing.md#web-test-inputs), use a fresh label from the repository root.

```sh
env -u SIM -u DRAW -u VIDEO -u ROBLOX_OPEN_CLOUD_API_KEY \
  STABLE_CONTENT=1 RENDER_PROBE=1 node web/checks/loading/bench.mjs clearview map-example 1
```

Read `steady.simulationHz`, `render.steady.gap`, `render.steady.draw`, `renderStats` and `end.failed` in `out/load-lab/clearview-map-example-1.json`.
The adjacent `.perf` file contains the rolling reports.
Use `step.mean / steps.mean` from the same report.
The example used Chrome 158, simulation `ec8598fde45d37c5`, renderer `7207576a0101654b`, a 1280 × 813 canvas and a final 640 × 407 scene with four samples per pixel.
It had 150 failed jobs out of 3,215, so the measurement describes an incomplete place.

## Proposed experiments

| Question | Change one thing | How to tell |
| --- | --- | --- |
| Can the GPU light a leaf without repeating the full calculation for each fragment? | For one material class, compute diffuse lighting at triangle vertices and interpolate it. Keep texture opacity, blending order, geometry and physics fixed. | Compare the main pass and moving frame gaps, then inspect shadows and highlights on a second route. Lighting can change, so keep the original shader as the reference. |
| Can the worker send fewer repeated poses during congestion? | Combine repeated moves of the same existing instance before serialization while both slots are busy. Preserve creation, deletion, effects, asset requests and input order. | Compare reconstructed scenes at every draw, bytes, CPU time and input delay. Dropping arbitrary packets breaks the scene. This can save CPU work while the GPU remains slow. |
