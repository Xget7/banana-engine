# SceneAnalysisService

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, for each result's outer shape and for which scripts and clips are listed.
A value on this page is still Rook's own count, not a Studio observation.

## Access

`SceneAnalysisService` is a `NotCreatable`, `Service`, `NotReplicated` class under Instance.
`game:GetService("SceneAnalysisService")` returns it, while `Instance.new("SceneAnalysisService")` is denied.
The six query methods take no arguments and are documented with Security None, so game scripts may call them.
They are declared as yielding. `GetScriptMemoryAsync` resumes at the next task step, so reads in a row do not add up to the script timeout; with core scripts one read walks their whole heap and takes seconds. Rook answers the others at once.
Call them with `:`, and pass no `self` of another class.

The pinned reflection for Roblox 0.744.0.7441077 lists the same six methods with the `Yields` tag and no security level.
The Creator Hub snapshot (2026-12-18T21:25:37Z, `engine-api/classes/SceneAnalysisService.md`, SHA-256 `854ecf01...`) documents each returned dictionary tree.

## What each method measures

Each result is a dictionary tree with `Name` and either `Size` or, for the triangle query, `Sizes`.
Entries are ordered: categories in the documented order, services, classes and paths alphabetically, and the `Not In DataModel` group last.

### GetInstanceCompositionAsync

`InstanceComposition`, with `Size` the number of descendants of the scanned services.
The scanned services are Workspace, Players, Lighting, MaterialService, ReplicatedFirst, ReplicatedStorage, ServerScriptService, ServerStorage, StarterGui, StarterPack, StarterPlayer, Teams, SoundService and TextChatService; a service that does not exist is skipped, and the service itself is not counted.
Each descendant is classified by the first matching row of the documented category table using `IsA`, so a Part is in 3D Objects and a Folder in Services & Storage.
A category entry holds one class entry per actual `ClassName`, and categories with no instances are omitted.
Anything matching no row is counted under `Unclassified`.

### GetScriptMemoryAsync

`ScriptMemory`, with `Size` the bytes the listed scripts hold: their code and their Luau heap.
Every `LuaSourceContainer` descendant of the DataModel is grouped by the first segment of its dotted full name, then into `ModuleScripts` (anything that is a `ModuleScript`) or `Scripts`.
Only scripts that have run on this side are listed: a required ModuleScript, and a Script or LocalScript that started here, which stays listed after it finishes (measured, Studio 0.751, set `analysis-scripts`, server and client).
A module nobody required, a disabled script, a script placed where it cannot run and the `StarterPlayerScripts` template on the server are left out.
Whether a script disabled or stopped after it ran stays listed is not measured; Rook lists it while it is in the DataModel.
A script with no code is left out too.
A leaf's `Size` is the length of the bytecode Rook runs when the script came compiled, otherwise the byte length of its `Source`.
A running script's heap is added to its leaf, counted by the Luau memory category its threads inherit, after a full collection, so it rises and falls with what the script holds (measured, `sweep-rules-services` and `sweep-rules2-memory`).
A required module's allocations count for the script that required it, a signal handler's thread may count for none, and past 254 scripts the rest share the unlisted heap.
Byte totals do not match Studio's, and Studio also lists its own `Chat` scripts.

### GetAnimationMemoryAsync

`AnimationMemory`, with `Size` the sum over loaded clips of the memory Rook keeps for each clip, counted once per clip.
A clip entry is named by its asset id (`rbxassetid://<id>`), which `AssetId` repeats.
A clip registered by `KeyframeSequenceProvider` or `AnimationClipProvider` is listed under its id only while a track of it runs: from `Play` until the track has stopped moving the rig, and neither when registered nor when loaded (measured on the server and the client, probe `animation_clip_memory`).
`Owners` lists every Animator with a track on that clip once, by full path and class `Animator`.
A clip whose owners are all outside the DataModel goes into the single `Not In DataModel` group, whose owners are named by class as the page's example shows; a clip with no owners, or with any owner in the DataModel, stays at the root.
The size is the Rust structure of the clip: its vectors' capacity, each curve's two part names and keys, and the named keyframes and markers with their strings.

### GetAudioMemoryAsync

`AudioMemory`, with `Size` the sum of loaded audio assets, each asset counted once.
Only AudioPlayers with a loaded waveform are measured; a Sound's decoded file is held by the engine's playback bridge and is not visible to the script runtime, so it is not counted.
An asset's `Size` is the decoded audio bytes Rook holds (`Audio::byte_len`).
One owner under a parent gives a flat entry named by the instance path.
Several assets under one parent give a parent group named by the parent path, with flat children.
An asset with owners under different parents is a shared entry named by the asset id, with an `Owners` array of `{ Name, ClassName }`.
An owner with no parent is grouped under the empty path.

### GetUnparentedInstancesAsync

`UnparentedInstances`, with `Size` the number of instances in the arena that no parent reaches and that are not destroyed.
They are grouped under one host entry, `(unknown)`, with one class entry per class, because Rook does not trace a Luau reference back to the script that holds it.
Instances still referenced from Lua but already destroyed are not counted, and instances parented anywhere in the DataModel are not either.

### GetTriangleCompositionAsync

The call returns `TriangleComposition` with `Sizes = { Triangles, Drawcalls }` and an ordered `Children` array of render pass leaves, each `{ Name, Sizes }`.
The root `Sizes` is the sum of the leaves.
Passes are emitted in the documented order, and a pass with zero triangles or zero draw calls is omitted.
Every call builds fresh tables.

The offline value measures geometry that is present locally in the main viewport.
The scanned parts are descendants of `Workspace` that are not under a `WorldModel` or a `ViewportFrame`; `Terrain` is not scanned.
A part whose `Transparency` reaches 1 contributes nothing.
A part with positive transparency, or material `ForceField` or `Water`, is placed in `Transparent`; every other counted part is placed in `Opaque`.
Only `Opaque` and `Transparent` can appear: the other documented passes need renderer statistics that the script runtime does not hold.

Triangle counts come from local topology, not guesses:

- A `Part` own shape uses its actual faces: `Block` 12 triangles, `Wedge` 8, `CornerWedge` 6, `Cylinder` 92 and `Ball` 432.
  `WedgePart` and `CornerWedgePart` use their own shape, and a `Part` reads `Shape`.
- The last `DataModelMesh` child that draws a built-in shape replaces the part's geometry, as the renderer does: `BlockMesh`, `CylinderMesh` and the `SpecialMesh` shape types reuse the primitive counts, an empty `MeshId` file mesh is the 1 stud box at 12 triangles, and the `Head` type is Rook's 720-triangle head mesh.
- A `MeshPart` whose `MeshContent` holds a live `EditableMesh`, or an opaque snapshot of one, uses that mesh's actual faces, counting a quad as two triangles.
  The topology is read once per call and each `MeshPart` instance adds its own copy of the triangles and one draw call, so two parts sharing one mesh both count, mesh edits show on the next call, and destroying the mesh removes its geometry from both.
  A `MeshPart` with empty mesh content is its 12-triangle placeholder box, and a local mesh with no faces contributes nothing.
- `Drawcalls` counts geometry-bearing part instances in each pass.
  It is a local drawable count, not the GPU command count: camera culling, batching, instancing, shadow maps and mesh levels need the renderer.

Unsupported sources contribute nothing and are omitted rather than estimated.
These are asset-backed mesh files and unions (a non-empty `MeshContent` URI, a `FileMesh` or `SpecialMesh` file mesh with a `MeshId`, and `PartOperation` geometry), `TrussPart` without a mesh child, `Terrain` and grass, UI, decals and textures, particles and effects, sky and clouds, shadows and post-processing.
Hidden properties stay hidden from scripts: the measurement reads local DOM content references internally and exposes only the documented count tables.

## Limits

A game script cannot write the `Source` of a Script or a ModuleScript: it raises `The current thread cannot write 'Source' (lacking capability PluginOrOpenCloud)` (measured in Studio 0.751 on the server and a client).
Inference: a LocalScript, which inherits the property, refuses it the same way.

Studio kept two more children at the root in every state of `animation_clip_memory`, with no animation of the probe running.
What they are is not measured, so Rook has none; the harness probe `out/relay-coverage/studio-queue-5/avatar`, `clip_length_and_roots`, asks it.

Apart from the outer shape and the names at the root, the exact dictionary shape, the owner paths and the grouping choices above are Inference from the Creator Hub page except where a test pins Rook's own behavior.
Rook reports the memory it actually keeps, which is smaller than Roblox's asset and VM figures; the numbers are not comparable across engines.
Sounds are absent from the audio query, a clip's true asset memory is not known, and the unparented query cannot name a host script.
Triangle composition is likewise not a renderer frame trace: unsupported geometry is absent, draw calls are per local instance, and the values are not comparable with Studio's StatsService figures.

## Verification

Offline tests on 2026-12-20, `cargo test --locked --offline -j 3 -p rook-lua --lib scene_analysis` with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`:

- Red: 5 existing tests passed and the 5 new triangle tests failed with `SceneAnalysisService:GetTriangleCompositionAsync is not implemented in Rook yet` (`engine/rook/out/be245-triangle/red-tests.log`).
- Green: 10 passed and 0 failed (`engine/rook/out/be245-triangle/green-tests.log`).
  The new tests cover primitive shape topology and schema keys, shared `EditableMesh` instances and edits, hierarchy moves and cleanup including opaque snapshots, unsupported sources, access denials and invalid calls.
- Full `rook-lua` library suite: 770 passed and 0 failed (`engine/rook/out/be245-triangle/full-lib.log`).
- `rustfmt --edition 2024 --check` passed on both changed Rust files.
- Clippy with `-D warnings` reports only pre-existing diagnostics in another session's `functional_test.rs` and `properties.rs`; allowing those two lints passes with no diagnostics in the changed files (`engine/rook/out/be245-triangle/clippy.log` and `clippy-allow-other.log`).
- Engine `npm run check` and `npm run check:docs` passed (`engine-npm-check.log`).
  Harness `npm run check` reached formatting and stopped on another session's `docs/harness/HSSG-paper.md` (`harness-npm-check.log`).
- No Studio run happened and no renderer frame was captured, so all counts remain local offline measurements.
