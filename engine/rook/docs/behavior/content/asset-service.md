# AssetService

Not yet checked against Studio: behavior follows the Creator Hub's
[AssetService reference](https://create.roblox.com/docs/en-us/reference/engine/classes/AssetService)
retrieved 2026-12-18 and offline Rook tests run 2026-12-19.
No Studio comparison was run.

## Local creation

Rook implements AssetService as a local service.
Creating editable objects never reads the network, and the web-backed
methods fail with `AssetService:<name> requires Roblox web services and is
not available offline`.
`CreatePlatformContentAsync` and `GetComposedDecalLayers` are members (measured) and fail that way.
Meshes still neither draw nor collide through MeshParts.
A Decal or Texture whose `TextureContent` holds an `EditableImage` object draws that local image incrementally on its part, and an ImageLabel or ImageButton whose `ImageContent`, `HoverImageContent` or `PressedImageContent` holds one draws it in the GUI (see [editable-image.md](../meshes/editable-image.md#drawing-local-images-on-parts)).

- A client has 80 MiB for editable meshes and images together: an image costs width x height x 4 bytes, a mesh 10,480,000 bytes, and `Destroy` frees it, except for one pixel of an image.
  Past that, `CreateEditableMesh` and `CreateEditableImage` return nil; a server has no limit (measured, `sweep-rules2-memory`, and `be114-mesh1`, `be114-mesh5`, `be114-mesh5tri` and `be114-mesh8` in `verify-114-main38`).
  One, five and eight empty meshes cost that much each, and five with one triangle each cost the same as five empty ones; what more geometry adds is unmeasured.
- A destroyed `EditableImage` keeps 4 bytes of the budget, whatever its size, for as long as its client runs, although Rook frees its pixels and the instance; a destroyed mesh keeps none (measured, `be114-*` in `verify-114-main38`).
  In two Studio captures the weak values of 64 destroyed images were gone 10 s after the last strong references were dropped, yet every ten seconds through 120 s a 1x1 image was still refused, and one was made after a large image was destroyed (measured, `be114-lifetime120`).
  Destroyed images of 1x1, 11x11 and 1024x1024 kept 4 bytes each, destroying or allocating a large image later returned none for 1x1 and 1024x1024 ones, and a new Play session started with the whole budget (measured, `be114-cc-*`).
  Whether Studio returns them after 120 s is unverified.
  Rook never does, so a client that destroys many images has less room for meshes: once it has destroyed more than 11,520 it cannot hold eight.
- `CreateEditableMesh(options?)` returns a new empty `EditableMesh` with
  `FixedSize` false.
  Options must be `nil` or a dictionary; no option changes an empty
  mesh (Creator Hub: no options are available yet).
- `CreateEditableMeshAsync(content, options?)` copies a mesh from
  `Content` wrapping an `EditableMesh` (as `Content.fromObject` or a
  DataModel opaque snapshot).
  `FixedSize` defaults to true and may be set false.
  The new mesh has the source mesh's stable IDs and geometry at call
  time; later edits to the original do not affect the copy.
  `Content.none`, asset URI content (offline) or another object class
  raise an error.
- `CreateEditableImage(options?)` creates an `EditableImage` with
  `Size` from the options dictionary, default 512 by 512.
  Width and height must be between 1 and 1024 pixels.
  The image starts transparent black; `EditableImage` drawing, pixel reads
  and mesh projection are in [editable-image.md](../meshes/editable-image.md).
- `CreateEditableImageAsync(content, options?)` copies an `EditableImage`
  from object or opaque `Content`; the size stays the source's size
  (the Creator Hub exposes no image options).
  URI image content fails offline.
  Empty content raises `Failed to load texture` and another object `AssetService:CreateEditableImageAsync: Object is expected to be an EditableImage` (measured).
- `CreateDataModelContentAsync(content, options?)` snapshots an
  `EditableMesh` or `EditableImage` wrapped by `Content` and returns
  `(Enum.CreateContentResult.Success, opaqueContent)`.
  Empty, URI and opaque content raise `The input content type is not supported by AssetService::CreateDataModelContentAsync yet!` (measured for empty and opaque).
  The opaque content reports `SourceType` `Opaque` with `Uri` and
  `Object` nil, keeps a copy isolated from later edits, and is held by
  the DataModel.
  Rook stores opaque content as an internal URI (`rbxrookopaque://<id>`)
  hidden from scripts; this is an implementation detail, not a Studio
  format.
- `CreateMeshPartAsync(meshContent, options?)` returns a parentless
- A part made from an `EditableMesh` with `CollisionFidelity.Box` reads `Hull`, clones included, and still collides as its box (measured, `studio-queue-10/content`, `box_fidelity_timing`, and `mesh_part_from_mesh`).
  A mesh that is itself a box keeps reading `Box` (measured, `studio-queue/rigs-meshes`, `mesh_apply_content`).
  A closed mesh's part weighs as the mesh's own volume whatever the fidelity.
  `MeshPart` with `MeshContent` set to the content and the
  `CollisionFidelity`, `RenderFidelity` and `FluidFidelity` options
  (defaults `Default`, `Automatic`, `Automatic`).
  `MeshContent` may be an `EditableMesh` object, an opaque mesh snapshot
  or non-empty URI content; an image, empty content or non-`Content`
  argument fails.
  Object-backed and opaque meshes read the stored collision option.
  Other meshes
  retain the saved-geometry rule.
  A part made from an `EditableMesh` or its snapshot has `Size` and
  `MeshSize` equal to the mesh's bounds, as Studio 0.742 showed for file
  meshes, and collides with the mesh as it was at the call.
  A side of zero reads as 0.001.
  A flat mesh built `Default` or `PreciseConvexDecomposition` collides as its own triangles at the mesh's coordinates, and its mass is its density times 0.001 times each other side plus 0.001.
  Built `Hull` it is a box around the mesh's center reaching the mesh's full size each way in the plane and 2.5 times the shorter side each way across it, and it weighs 2.5 times the triangles' area times its density.
  `Box` keeps the mesh's bounds with the 0.001 side.
  Editing the mesh later changes neither until the part is built again and
  passed to [`ApplyMesh`](../meshes/file-meshes.md#applymesh), as the
  Creator Hub documents.
  `Hull` is the convex hull, `Box` the bounding box, and `Default` and
  `PreciseConvexDecomposition` a convex decomposition.
  The exact pieces, counting vertices no face uses in the bounds, and
  placing the box at the bounds' center are Inference.
  A mesh without faces leaves the size of a new MeshPart, which is
  unmeasured.
  URI meshes are not loaded during the call, so they keep that size too.
- `CreateDecalAsync(content)` accepts the dictionary keys
  `TextureContent`, `NormalMapContent`, `MetalnessMapContent` and
  `RoughnessMapContent`, each a `Content` wrapping an `EditableImage`.
  At least one supported key is required; asset URIs, `Content.none`,
  other object classes and non-`Content` values are rejected.
  Unknown keys are ignored with a warning.
  The new parentless Decal stores the map contents.
  Once parented to a part, its `TextureContent` image draws locally and
  updates incrementally as that `EditableImage` changes; the other map
  properties are stored but not drawn yet.
- `ComposeDecalAsync(decal, layers)` validates up to 8 layer tables, a
  mandatory URI `ColorMap` in each layer, optional URI
  `RoughnessMap`, `MetalnessMap`, `NormalMap`, `EmissiveMap` contents and
  optional `UVScale`/`UVOffset` vectors, then clears the decal's map
  properties.
  It does not yet composite texture pixels, and the layer stack is not
  exposed because `GetComposedDecalLayers` is not in the pinned reflection
  database.
- `CreateSurfaceAppearanceAsync(content)` accepts a dictionary with
  optional `ColorMap`, `MetalnessMap`, `NormalMap`, `RoughnessMap` and
  `EmissiveMask` contents, storing them in the matching `*Content`
  properties of a new parentless `SurfaceAppearance`.
  Non-`Content` values fail; SurfaceAppearance maps still don't draw an
  editable image.

## Content objects

`Content.fromObject(object)` now accepts live `EditableMesh` and
`EditableImage` instances as well as the existing URI constructors.
The wrapper reports `SourceType` `Object`, `Object` returns the instance
and `tostring` prints `Content{SourceType=Object, Object=EditableMesh}` or
`EditableImage`.
Other instances still fail with
`invalid argument #1 to 'fromObject' (Object expected, got Instance)`.
Setting a `Content` property to an object content stores the wrapper; see
[Content](../scripting/content.md) for the datatype rules.
`ImageLabel` and `ImageButton` image properties draw wrapped `EditableImage` objects locally, while ScrollingFrame bar images and GUI styles still read only URI content.

## Web-backed methods

These methods validate their arguments and then raise the offline error
instead of the fallback `not implemented in Rook yet`:
`CreateAssetAsync`, `CreateAssetVersionAsync`, `CreatePlaceAsync`,
`PromptCreatePlatformContentAsync`, `PromptImportAnimationClipFromVideoAsync`,
`SavePlaceAsync`, `GetAssetIdsForPackageAsync`, `GetAssetIdsForPackage`,
`GetAudioMetadataAsync`, `GetBundleDetailsAsync`, `GetGamePlacesAsync`,
`LoadAssetAsync`, `SearchAudioAsync`, `SearchAudio` and
`GetCreatorAssetID`.
`CreatePlaceInPlayerInventoryAsync` raises the Creator Hub's removed-in-
release-471 error after validating its arguments, and
`PromptCreatePlatformContentAsync` only accepts `AssetType.Image` and a
live `Player` on the server before reporting offline.
No upload, query, page object or save happens.

Two methods in the Creator Hub's newer page are absent from the pinned API
database, so scripts see `is not a valid member` until the reflection
snapshot is updated: `CreatePlatformContentAsync` and
`GetComposedDecalLayers`.

## Verification

Offline tests on 2026-12-19:

- `cargo test -p rook-lua-space asset_service`: 4 tests covering creation and
  copying of meshes and images, opaque snapshots and isolation, MeshParts,
  Decals, ComposeDecal, SurfaceAppearance, argument errors and every
  web-backed method's offline failure.
- `cargo test -p rook-engine meshes`: 5 integration tests, including
  server and client scripts creating editable meshes, images, opaque
  content, a MeshPart and a Decal through AssetService.

Local Decal and GUI drawing (2026-12-19): the headless tests in
`crates/rook-scene/src/look/editable_image_tests.rs` passed 13 tests covering
known RGBA edits, texture invalidation, rebinding, isolation, destruction
cleanup, coalesced replacements, no-op frames, remote frame delivery, screen
ImageLabel and ImageButton pixel display, image resizing, replacing, unbinding
and deferring edits, and image and label cleanup.
`cargo test --offline -p rook-lua-space asset_service` and `-p rook-engine meshes`
remain the AssetService integration checks.

Still to check against Studio: exact error wording, option-key policy for
empty meshes, `ComposeDecalAsync` pixel output, Decal, ImageLabel,
ImageButton and SurfaceAppearance draw behavior in Studio, GUI image
filtering and tinting, MeshPart geometry/size from an EditableMesh, opaque
content format, and every web-backed method's online behavior.

## Local asset readback, 2026-12-20

Two server and client runs in Studio 0.751.0.7511598 returned `Default`
for an object-backed triangle mesh without options and `Hull` when requested.
An object-backed `ColorMap` failed URI validation during composition.
The local implementation applies the same validation to optional maps.
Only the required map rejection was observed in Studio.
The evidence in
`out/relay-coverage/world-batches/repair-assets-go` in Banana Harness
covers metadata and validation.
No collision hull was generated or tested.
