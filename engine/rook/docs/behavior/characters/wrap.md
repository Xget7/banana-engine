# WrapDeformer and WrapTarget

Implemented 2026-12-20 from the Creator Hub snapshot
2026-12-18T21:25:37Z and the 0.744.0.7441077 reflection database.
Only the property writes are compared with Studio.

`WrapTarget` and `WrapDeformer` are creatable `BaseWrap`/`Instance`
classes, and `WrapTextureTransfer` is an `Instance` used under a
`Decal`.
Rook stores their inherited properties from the reflection database
(`CageMeshContent`, `CageMeshId`, `CageOrigin`, `CageOriginWorld`,
`ImportOrigin`, `ImportOriginWorld`, `HSRContent` and `HSRAssetId`;
the HSR members stay inaccessible to scripts).
Game scripts read `CageMeshContent`, `CageMeshId`, `CageOrigin`, `ImportOrigin`,
`WrapTarget.Stiffness`, and WrapLayer's `BindOffset`, `ReferenceMeshContent`,
`ReferenceMeshId` and `ReferenceOrigin`, and a write of any of them is refused
for lacking `PluginOrOpenCloud` (Studio capture 2026-12-22).
WrapLayer's `TargetShaping` stays writable.
`ShrinkFactor` stays Plugin.
`CageOriginWorld`, `ImportOriginWorld` and `ReferenceOriginWorld` stay
read-only, because the database tags them ReadOnly and the Creator Hub's
access field leaves that tag out for other properties too.
`WrapTarget.Color` and `WrapTarget.DebugMode` are not in the 0.744
database, so scripts see them as invalid members, as the Creator Hub
documents them.

## Before

None of the three `WrapDeformer` methods nor the two `WrapTarget`
methods had an implementation.
Each call raised `... is not implemented in Rook yet`.
The class properties read their database defaults and the tests in
`crates/rook-lua/src/tests/characters/wrap.rs` record which members are
unavailable.

## Mesh sources

Rook resolves a wrap's mesh content in this order:

- A `Content` object reference to a live `EditableMesh`.
- An opaque `Content` URI (`rbxrookopaque://...`) holding an
  `EditableMesh` copy made by `AssetService:CreateDataModelContentAsync`.
- For `WrapTarget:CreateTextureInCageSpaceAsync`,
  `CreateTextureInTargetSpaceAsync`,
  `WrapTextureTransfer:PrepareProjectionMeshDataAsync`,
  `WrapDeformer:CreateEditableMeshAsync` and `GetDeformedCFrameAsync`, any other
  URI is
  loaded as a mesh file by the engine's content loader (local file or cache
  when offline). The call yields, and the DataModel keeps the full level of
  detail for later calls (Studio returns both textures and prepares the
  projection for an uploaded cage, measured 0.751, set `avatars`).
- A URI that does not load raises
  `Wrap cannot load mesh content "<uri>" offline`.

`MeshPart.MeshContent` is resolved the same way.
A mesh content value that is empty, names an `EditableImage`, or names
a destroyed or missing `EditableMesh` raises an error instead of
deforming.
`CageOrigin` is applied to cage vertices before they are compared with
the parent mesh; `ImportOrigin` is not applied, because how the two
origins compose is not documented (Inference).

## WrapDeformer

`WrapDeformer:SetCageMeshContent(content, cageOrigin?)` validates that
`content` is mesh content, stores it in `CageMeshContent`, and sets
`CageOrigin` only when `cageOrigin` is given.
A wrong argument type raises the standard argument error, and an
invalid content raises the same errors as above.

`WrapDeformer:CreateEditableMeshAsync()` returns a new `EditableMesh`
instance holding a fixed-size copy of the parent
MeshPart's mesh with its vertex positions deformed.
It requires the deformer to be parented to a `MeshPart` with mesh
content and a `WrapTarget` child whose cage has mesh content.
The returned mesh keeps the parent mesh's vertex, face, normal, UV and
color IDs; only positions change.

`WrapDeformer:GetDeformedCFrameAsync(originalCFrame)` returns a
`CFrame` with the same rotation and a displaced position.
The position is the closest point on the parent mesh surface to the
input position, displaced by the same field.

The deformation field (Inference, since the Creator Hub describes the
pairing but not the interpolation):

- Cage corners pair by UV equivalence, within `1e-4` in UV space.
- Each `WrapTarget` cage triangle carries a displacement at each corner:
  the paired `WrapDeformer` cage position minus the target cage position,
  both in parent MeshPart space after `CageOrigin`.
- A UV inside a target cage triangle interpolates the three corner
  displacements barycentrically.
- A UV outside every cage triangle takes the displacement of the
  nearest cage corner.
- A mesh vertex takes the average of the displacements at every face
  corner that uses it.
- Ties keep the first cage triangle or corner in face order.

Cage triangles with no UV match are ignored; if no triangle matches,
the call raises `WrapDeformer cage mesh has no UVs matching the
WrapTarget cage mesh`.
An empty deformer cage raises `WrapDeformer cage mesh has no faces`.

## WrapTarget

`WrapTarget:CreateTextureInCageSpaceAsync(texture, options?)` returns a
new `EditableImage` in cage UV space.
`texture` must be a live `EditableImage`.
The parent MeshPart needs mesh content and the target needs cage content.
`options` accepts only `MinUVBounds` and `MaxUVBounds`, each a finite
`Vector2`; unknown keys, other types and a maximum not greater than the
minimum on both axes raise an error.
Omitted bounds come from the cage's UV bounds.

Each cage corner is projected to the closest point on the parent mesh
surface, which gives it a target-space UV.
A cage UV texel interpolates those target UVs across its cage triangle
and samples the input image bilinearly with clamped edges.
Texels outside every cage triangle stay transparent.

`WrapTarget:CreateTextureInTargetSpaceAsync(texture, wrapTextureTransfer)`
returns a new `EditableImage` in the parent MeshPart's UV space.
`wrapTextureTransfer` must be a `WrapTextureTransfer` under a `Decal`
that is parented to the same MeshPart as the `WrapTarget`.
`ReferenceCageMeshContent`, when not empty, prunes target cage triangles
whose UVs are not shared with it; no shared UVs raises an error.
`UVMinBound` and `UVMaxBound` bound the input cage-space image, with
non-finite values falling back to the cage's UV bounds.

Each target UV texel finds its mesh triangle, interpolates a position on
it, finds the closest point on the cage, and samples the input image
there.
Texels outside the mesh UV layout, or mapping outside the cage UV bounds,
stay transparent.

Both texture methods keep the input image's size for the output image
(Inference; the Creator Hub does not state a size) and sample bilinearly
on straight RGBA with clamped edges.
Rook has no device editable memory budget, so the methods never return
`nil`; an invalid image size fails instead.

## Limits

- No Studio comparison was run: the deformation and transfer fields are
  inferred from the Creator Hub descriptions, not measured.
- Mesh assets load only when they are in-memory `EditableMesh` content;
  uploaded asset IDs need the network and are not loaded.
- Nothing renders the deformed mesh, and no physics or collision changes.
- Hidden surface removal, layered-clothing simulation and avatar
  appearance are not implemented.
- `ImportOrigin` and `ImportOriginWorld` are not applied.

A `BaseWrap` refuses a `Part` or other non-mesh `BasePart` as its parent with `BaseWrap must be parented to a MeshPart.` (measured, `studio-queue-2/avatar-rules`, `clothing_rules`; other parents are not measured).
