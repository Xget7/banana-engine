# InsertService

Not yet checked against Studio: behavior follows the Creator Hub's
[InsertService reference](https://create.roblox.com/docs/en-us/reference/engine/classes/InsertService)
retrieved 2026-12-18 and offline Rook tests run 2026-12-20.
No Studio comparison was run.

## Loading models

`LoadAsset(assetId)` and its deprecated `loadAsset` spelling load a published model through the content providers and the cache, as
[asset fetching](asset-fetching.md#published-models) describes: a fresh parentless Model named `Model` per call, `Request asset was not
found` for a missing asset, and a refusal on a client.

`LoadAssetVersion(assetVersionId)` waits on the same queue, asking for the asset version instead of the asset id.
The content resolver looks a version up in the cache under `assetversion-<id>`, so a mounted or cached version loads like any model;
asset delivery no longer serves version ids, so an unmounted one fails with the same not-found error.
The returned Model is the same shape as `LoadAsset`'s.
Rook does not check ownership, and both calls are refused on a client with
`InsertService cannot be used to load assets from the client`.

`Insert(instance)` is the deprecated local operation: it parents the instance to `Workspace` and returns nothing.
A non-instance argument is `Unable to cast value to Object`, and a missing one `Argument 1 missing or nil`.

## Meshes

`CreateMeshPartAsync(meshId, collisionFidelity, renderFidelity)` creates a parentless `MeshPart` and sets its `MeshContent`,
`CollisionFidelity` and `RenderFidelity`.
`meshId` may be `Content` (from `Content.fromObject`, `Content.fromAssetId`, `Content.fromUri`) or a content string.
Content naming a live `EditableMesh`, directly or as a DataModel opaque snapshot, is copied in, and the part takes its size and collision as
[AssetService's method](asset-service.md) does.
Content naming an `EditableImage`, an opaque id this DataModel doesn't hold, or empty content raises an error, as does a string that
is not a content id.
An asset id is stored as given; Rook does not fetch the mesh during the call, so a missing asset is not detected here and draws
nothing later.
Both fidelity arguments are required enum items.

## Catalog and version lookups

The catalog members (`GetFreeModels`, `GetFreeModelsAsync`, `GetFreeDecals`, `GetFreeDecalsAsync`, `GetBaseCategories`,
`GetBaseSets`, `GetCollection`, `GetUserCategories`, `GetUserSets`) and `GetLatestAssetVersionAsync` need Roblox's web services.
Offline they validate their arguments and then raise
`InsertService:<name> requires Roblox web services and is not available offline`.
Rook returns no invented catalog page, set list or version number.

`ApproveAssetId` and `ApproveAssetVersionId` take an int64 and change nothing: the Creator Hub deprecates both and says calling them has no effect.
A missing id raises `Argument 1 missing or nil`, and a table, Vector3, function or Instance raises `Unable to cast <type> to int64`; `true` is taken (measured, both Studio sessions of `studio-queue-26/insert-approve`).
A string that isn't a number raises too (Inference).

## Limits

The pinned reflection declares `LoadLocalAsset`, `GetLocalFileContents`, `LoadAssetWithBytecodeAsync`, `LoadAssetWithFormat` and
`LoadPackageAssetAsync` as RobloxScript-only; ordinary game scripts stay denied them.
Rook has no Studio expectation for any InsertService member, so error wording, the catalog failure text and the Model shape that
`LoadAssetVersion` returns are Inference.
