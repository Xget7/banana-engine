# WrapDeformer and WrapTarget

Implemented 2026-12-20 from the Creator Hub snapshot
2026-12-18T21:25:37Z and the 0.744.0.7441077 reflection database.
The property writes, the argument rules, the refusals and the texture bake are compared with Studio (see *Limits*).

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

## Deformed mesh

`CreateEditableMeshAsync` returns the deformed mesh with the center of its
bounds at the origin, whatever moved (measured, Studio 0.751, set
`wrap-recentre`: four meshes of different shapes under three cages each).
`GetDeformedCFrameAsync` is not recentered.

## Before

None of the three `WrapDeformer` methods nor the two `WrapTarget`
methods had an implementation.
Each call raised `... is not implemented in Rook yet`.
The class properties read their database defaults and the tests in
`crates/rook-lua-characters/src/tests/characters/wrap.rs` record which members are
unavailable.

## Mesh sources

Rook resolves a wrap's mesh content in this order:

- A `Content` object reference to a live `EditableMesh`.
- An opaque `Content` URI (`rbxrookopaque://...`) holding an
  `EditableMesh` copy made by `AssetService:CreateDataModelContentAsync`.
- Any other URI is loaded as a mesh file by the engine's content loader (the
  install for `rbxasset://`, a local file or the cache for the rest when
  offline). The call yields, and the DataModel keeps the full level of detail
  for later calls. `AssetService:CreateEditableMeshAsync` and
  `CreateMeshPartAsync` load `rbxasset://` files the same way, so a part made
  from one takes its size (measured, Studio 0.751, set `wrap-local`: `rbxasset://avatar/meshes/torso.mesh`
  makes a 2 × 2 × 1 part).
- A URI that does not load raises
  `Wrap cannot load mesh content "<uri>" offline` from a wrap method, and
  `AssetService cannot load mesh content "<uri>" offline` from `AssetService`.

A script can set a `WrapDeformer` cage and no `WrapTarget` cage: writing it is
refused and `SerializationService` is plugin only (measured, set
`wrap-local-explore`).

`MeshPart.MeshContent` is resolved the same way.
A mesh content value that is empty, names an `EditableImage`, or names
a destroyed or missing `EditableMesh` raises an error instead of
deforming.
`CageOrigin` is applied to cage vertices before they are compared with
the parent mesh; `ImportOrigin` is not applied, because how the two
origins compose is not documented (Inference).

## WrapDeformer

`WrapDeformer:SetCageMeshContent(content, cageOrigin?)` stores `content` in
`CageMeshContent` and sets `CageOrigin` only when `cageOrigin` is given.
`content` may be a Content, or a string or number taken as a URI, and
`Content.none` clears it (measured, set `wrap-local`).
A wrong argument type raises the standard argument error.

Without a `MeshPart` parent holding a `WrapTarget`, both methods raise
`WrapDeformer:<method>(): WrapDeformer has no WrapTarget. Must be parented to
a MeshPart with a WrapTarget or WrapLayer.`, and with a `WrapTarget` that has
no cage, `WrapDeformer:<method>(): Failed to fetch assets` (measured).

`WrapDeformer:CreateEditableMeshAsync()` returns a new `EditableMesh`
instance holding a fixed-size copy of the parent
MeshPart's mesh with its vertex positions deformed.
It requires the deformer to be parented to a `MeshPart` with mesh
content and a `WrapTarget` child whose cage has mesh content.
The returned mesh keeps the parent mesh's vertex, face, normal, UV and
color IDs; only positions change.

`WrapDeformer:GetDeformedCFrameAsync(originalCFrame)` returns a
`CFrame` with the same rotation and a displaced position.
The position and every vertex of the deformed mesh move by one spline of
the cage displacements, evaluated at the input point itself: with `x_i` the
cage positions and `d_i` their displacements, weights `w` solve
`sum_j (R - |x_i - x_j|) w_j = d_i`, and a point `p` moves by
`sum_i (R - |p - x_i|) w_i`.

- The cage positions are those of the target cage, one for each distinct
  cage UV, taken from its first vertex.
  `headH` has 101 of them, because most of its triangles share the UV `0, 0`.
- `R` is 5 times the diagonal of the box around those positions: 15 for the
  torso cage and 10.19 for `headH`.

Measured in Studio 0.751:

- Set `wrap-local-place`: 14 `GetDeformedCFrameAsync` readings on the torso
  cage within print rounding.
- All 517 vertices of `head.mesh` under ten deformations of `headH`, within
  print rounding.
- A uniform lift of `head.mesh` under `headH`, `headK`, `headG` and `headA`,
  with `R` from 6.89 to 10.72, within 0.00005 stud in two sessions.

Each cage position carries one displacement: the deformer position minus
the target position, both in parent MeshPart space after `CageOrigin`.
A target cage corner pairs with the deformer cage corner of the same face
and place in the face when both cages have the same UV layout, and
otherwise with the first deformer corner of the same UV, within `1e-4`.

Not measured: whether `R` follows a rotated `CageOrigin`, and what Studio does
with more than 1,000 cage positions.
Above 1,000, or where the system has no solution, Rook moves each vertex by
the displacements of all cage positions, weighted by
`exp(-(d² - n²) / 0.25)`, where `d` is the distance to the position and `n`
to the nearest one, and moves the `GetDeformedCFrameAsync` point by those of
the closest point of the parent mesh surface.

Target cage corners with no UV match are ignored; if none matches, the call
raises `WrapDeformer cage mesh has no UVs matching the WrapTarget cage mesh`.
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

Each corner of a parent mesh triangle takes the UV of the closest point
on the cage.
Cage triangles whose UVs have no area are part of the cage like any other
(measured, set `wrap-pixels`: 684 of the 846 triangles of `headH`, under
`head`, are such triangles).
The triangle is drawn at those cage UVs and samples the input image at its
own mesh UVs.
Texels outside every drawn triangle stay transparent, and the first triangle
in mesh face order keeps a texel.

`WrapTarget:CreateTextureInTargetSpaceAsync(texture, wrapTextureTransfer)`
returns a new `EditableImage` in the parent MeshPart's UV space.
`wrapTextureTransfer` must be a `WrapTextureTransfer` under a `Decal`
that is parented to the same MeshPart as the `WrapTarget`.
`ReferenceCageMeshContent`, when not empty, prunes target cage triangles
whose UVs are not shared with it; no shared UVs raises an error.
`UVMinBound` and `UVMaxBound` bound the input cage-space image, with
non-finite values falling back to the cage's UV bounds.

Each parent mesh triangle is drawn at its own UVs and samples the input
image at the cage UVs of its corners.
A corner's alpha is `smoothstep(-0.05, 0.05, d)`, where `d` is its distance
inside the window in window units, and alpha is interpolated across the
triangle, so paint fades out at the window edge.

Both methods read the other UV space through a window: the bounds with V
mirrored, from `min.u` to `max.u` and from `1 - max.v` to `1 - min.v`.
They read input texel `i` at coordinate `i` (not `i + 0.5`), bilinearly, with
clamped edges, and keep the input image's size.

These rules are measured (Studio 0.751, set `wrap-pixels`: the torso, right
leg and left arm meshes as their own cages).
Where a point lies on the cage and the triangles there give different UVs,
Studio takes one through a tree over all the cage triangles: a node of more than
two splits at the middle of its triangle centres along their widest axis, the
later axis on a tie, and the choice is the first tied triangle in the last leaf
that holds one.
Measured in Studio 0.751.0.7511605 Edit, twice, on 12 cages of 8 triangles
made to tell this from other rules (`out/close91/w18/heldout`): all 24 texture
results match.
Inference: the same order for other cage shapes and for a cage that a reference
cage prunes.
Some earlier synthetic seam cases, mostly with an off-centre vertex, do not
follow it.
Where the point is off the cage and several triangles are equally near, Rook
takes the UV the most of them use, and on a tie the first in face order.
Unsupported: no rule for Studio's choice there is known.
Measured in Studio 0.751.0.7511605 Edit, twice, on 60 made cages with off-cage ties (`out/night103/be606`): 188 of 412 small triangles, with corners 0.004 studs apart and the same tied faces, took different faces at different corners.
Last in face order explains 370 of 621 corners of the cages the rules were compared on and 320 of 552 held back, the tree order 305 and 227, and face order, area, plane distance and twelve other tree walks no more.
The tree order also moves an 846 triangle head further from the saved Studio texels.
Rook has no device editable memory budget, so the methods never return
`nil`; an invalid image size fails instead.

`WrapTextureTransfer:PrepareProjectionMeshDataAsync` gives the projection
mesh the cage UVs seen through the same mirrored window, so
`DrawImageProjected` paints cage space as the texture methods read it
With neither bound set, a target face with a corner outside the window is left out of that mesh, and a seam takes the same tree order as the texture methods.
Measured with mesh and cage equal (set `wrap-pixels`): every projected texel of the head, torso, right leg and left arm equals Studio's.
Unsupported: what Studio does with such a face under explicit bounds is not measured, and Rook clips it at the canvas edge.

## Limits

- Uploaded asset IDs need the network or the cache.
- Nothing renders the deformed mesh, and no physics or collision changes.
- Hidden surface removal, layered-clothing simulation and avatar
  appearance are not implemented.
- `ImportOrigin` and `ImportOriginWorld` are not applied.

A `BaseWrap` refuses a `Part` or other non-mesh `BasePart` as its parent with `BaseWrap must be parented to a MeshPart.` (measured, `studio-queue-2/avatar-rules`, `clothing_rules`; other parents are not measured).
