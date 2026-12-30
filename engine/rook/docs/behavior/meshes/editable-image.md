# EditableImage

Not yet checked against Studio: behavior follows the Creator Hub's
[EditableImage reference](https://create.roblox.com/docs/en-us/reference/engine/classes/EditableImage)
retrieved 2026-12-18 and offline Rook tests run 2026-12-19.
No Studio comparison was run.

## Storage and size

`EditableImage` is a `NotCreatable` class whose superclass in the API dump
is `Object`, so scripts create one through `AssetService` rather than
`Instance.new`, and it has no `Parent` or `Clone`.
Rook stores one RGBA8 pixel buffer per image in the DOM
(`crates/rook-dom/src/editable_image.rs`).
The image is transparent black when created, row-major from the top-left
pixel at `(0, 0)` to the bottom-right at `(Size.X - 1, Size.Y - 1)`.
Dimensions are capped at 1024 pixels on each axis; a blank image defaults
to 512 by 512.
`Size` is read-only: reading it returns the dimensions and assigning it
raises `Unable to assign property Size. Property is read only`
(Approximation: the Creator Hub documents the property as read-only but
its reflection access says ReadWrite).

`Destroy` releases the pixel buffer and destroys the instance.
Calling any method on the retained userdata afterwards raises
`EditableImage has been destroyed`; a second `Destroy` is a no-op.
Every image has its own buffer: drawing on one image or a DOM
`Clone` does not change another.

## Drawing

The pixel coordinate convention puts pixel centers at integer coordinates.
All drawing methods clamp color components and alpha to `0..=1` and round
the source to bytes before compositing; antialiasing coverage is Inference.

- `DrawRectangle(position, size, color, transparency?, combineType?,
  alphaBlendType?)` needs `position` inside the image bounds (otherwise it
  raises an out-of-bounds error) and a non-negative size; pixels beyond the
  right or bottom edge are clipped.
  Its defaults are transparency 0 and `Overwrite`.
- `DrawLine(p1, p2, color, transparency?, combineType?,
  antiAliasing?, alphaBlendType?)` draws a one-pixel line; points may lie
  outside the image and the visible part is clipped.
  `AntiAliasing.Disabled` keeps pixels within half a pixel of the segment;
  `Enabled` gives pixels coverage `1 - distance` (Inference).
- `DrawCircle(center, radius, color, transparency?, combineType?,
  antiAliasing?, alphaBlendType?)` allows a center outside the image and
  requires a finite non-negative radius.
  With antialiasing disabled, pixels at distance at most the radius are
  filled; enabled uses coverage `clamp(radius + 0.5 - distance, 0, 1)`
  (Inference).
- `DrawImage(position, image, combineType?, alphaBlendType?)` copies the
  source pixels (RGBA with alpha) at a position that may lie outside the
  image; off-canvas pixels are clipped.
  Its default combine is
  `AlphaBlend`.
- `DrawImageTransformed(position, scale, rotation, image, options?)` maps
  the source's pivot (default `image.Size / 2`) to `position`, scaling by
  `scale` and rotating by `rotation` degrees clockwise in screen
  coordinates.
  `SamplingMode` defaults to bilinear (`Default`) and may be `Pixelated`
  (nearest neighbor).
  The inverse transform maps destination pixel centers
  into the source rectangle from zero to `Size`.
  Outside samples are
  skipped.
  Inside the rectangle, bilinear interpolation clamps to the
  nearest edge texels.
  `CombineType` defaults to `AlphaBlend` and `AlphaBlendType` to `Default`.
  A zero scale, non-finite transform or non-image source is an error.
- `transparency` is `0` for opaque and `1` for transparent; pixel buffers
  instead use alpha bytes where 255 is opaque, as the Creator Hub notes.

### Combine types and alpha modes

Every `Enum.ImageCombineType` value composites source and canvas bytes with the
arithmetic measured in Studio 0.751.0.7511598 (probe set `rendering`,
`rendering_blend`).
`DrawRectangle`, `DrawImage`, `DrawImageTransformed` and both projection
methods give the same bytes for the same pixels.

- `BlendSourceOver` is straight-alpha source-over.
- `Overwrite` writes the source.
- `AlphaBlend` moves every channel, alpha too, to the source by the source alpha, so half-alpha red on opaque white gives `255,126,126,191`.
- `NormalMapBlend` renormalizes the `AlphaBlend` result as a normal and keeps its alpha.
- `Add` and `Subtract` add or subtract the source color times its alpha, and the source alpha itself.
- `Multiply` multiplies every channel and rounds up.
- `Darken`, `Lighten`, `Screen`, `Overlay`, `SoftLight`, `HardLight` and `Difference` mix the color toward the mode's result by the source alpha and apply the same function to the two alphas.
  `DrawImage` leaves the canvas under a source pixel of alpha 0 in these modes.

Color and source-over results are truncated from single precision.
`ImageAlphaType.LockCanvasAlpha` keeps the destination alpha byte and
`LockCanvasColor` keeps the destination RGB bytes.

## Pixel buffers

`ReadPixelsBuffer(position, size)` returns a Luau buffer of
`size.X * size.Y * 4` bytes in RGBA order.
`WritePixelsBuffer(position, size, buffer)` copies such a buffer back.
Coordinates and sizes are rounded to whole pixels; negative or
out-of-bounds regions raise an error rather than clipping (Inference: the
Creator Hub does not state clipping behavior).
A write whose buffer length differs from the expected size raises
`Pixel buffer length is N bytes, expected M`; a missing or non-buffer
argument raises an argument error.

## Projection methods

`DrawImageProjected(projectionSource, projectionConfig, brushConfig)` and
`SampleImageProjected(projectionSource, sourceTexture, projectionConfig,
brushConfig)` work offline against an `EditableMesh`'s triangles and UVs.
Both require `Projection` keys `Direction`, `Position`, `Size` and `Up`
as `Vector3` values; `Direction` and `Up` are normalized and
orthogonalized (`right = Direction x Up`, `up = right x Direction`), and
`Size.X`, `Size.Y` and `Size.Z` must be positive.
Rook treats the projector as an orthographic box whose image plane is
centered at `Position`, spans `Size.X` by `Size.Y` along `right` and `up`,
and reaches half of `Size.Z` to each side of that plane along `Direction`; `Up` points to the image's top.
A surface exactly half of `Size.Z` past `Position` is painted and one exactly half before it is not, for both methods (measured, `studio-queue-8/meshes`, `image_projection_depth`).
`DrawImageProjected` cuts a surface at the near limit pixel by pixel, but leaves out a triangle past the far limit only when all its corners are past it (measured in Studio 0.751 Edit, twice, on sloped quads of a plain mesh and of a wrap transfer, `out/close91/reopen94/coverage`).
Unsupported: the far limit of `SampleImageProjected` on a sloped surface is not measured, and Rook keeps it per pixel.
The `Size.X` and `Size.Y` bounds, the top-left decal mapping and the exact Studio projector basis are Inference because the Creator Hub only names the keys.
Both methods read the nearest texel: normalized coordinate `t` reads texel
`floor(t * size)`, clamped to the image, without filtering (measured,
`rendering_geometry`, `filter` and `uv` rows).
`DrawImageProjected` paints only the pixels whose centers the mesh UVs cover,
and `SampleImageProjected` clamps a UV outside `0..1` to the border.
Quads split along their `v0-v2` diagonal like `EditableMesh:Triangulate`
when the mesh exposes its triangles.
Collinear, zero-area and non-finite triangles are skipped without changing
the image.
The exception is `DrawImageProjected` with a zero-area triangle, in space or
in UV, inside the projector: it composites a transparent source over the pixels
the UVs touch, and Darken to Difference leave them (measured, `assets_rules`;
the other blend modes and back-facing cases are unmeasured).
`DrawImageProjected` faces and fades each pixel by the mesh's corner normals,
interpolated and not normalized: the pixel is painted where
`-normal dot Direction` is above zero, faded by that value over the cosine of
`FadeAngle`, at most 1 (measured, Studio 0.751, set `wrap-pixels`, the
`projected` rows: triangles edge-on to the projector are painted with partial
alpha).
`SampleImageProjected` uses the triangle's winding normal: only
`normal dot Direction < 0` is read (its use of corner normals is unmeasured).

- `DrawImageProjected` rasterizes each triangle into this
  image using its UVs, interpolates the projector-plane coordinates and
  depth, checks the projection box, samples the nearest texel of
  `BrushConfig.Decal` and composites it.
  A surface behind another one is painted too (measured, `rendering_geometry`, `occlusion` rows).
  A texel is drawn when its centre is inside the triangle in UV or exactly on an edge, and not when it is outside by any amount (measured, Studio 0.751.0.7511605 Edit: all four edge directions at three triangle widths, from 0.00003 to 0.1 of a texel to each side, and set `wrap-local-place`).
  `BrushConfig` requires `Decal` as a live `EditableImage`, `FadeAngle` and `BlendIntensity`.
  `AlphaBlendType` and `ColorBlendType` may be left out (measured, `world-batches/uncaptured-meshes-collections-fluid`, `image_projection_fields`; Inference for the defaults, `Default` and `BlendSourceOver`).
  A projection config missing a key raises `EditableImage::DrawImageProjected Param ProjectionParams, is missing <field>` for both methods (measured, same probe; which key is named when several are missing is inferred).
  `BlendIntensity` must be finite in `0..=1` (Inference) and has no effect:
  0, 0.25 and 1 painted the same bytes in every combine mode (measured, `rendering_blend`, `intensity` rows).
  Triangles composite in face order, so of two surfaces sharing a UV texel the
  later one lies on top (measured, `wrap-pixels`); a texel on an edge that is
  already painted is left alone, so a quad's shared diagonal does not
  double-blend translucent decals.
- `SampleImageProjected` casts one orthographic ray per pixel of this
  image across the projector rectangle, finds the nearest front-facing
  triangle inside the depth range, interpolates its UV and samples
  the nearest texel of `sourceTexture`.
  When several front-facing surfaces project
  to one pixel, the first one along `Direction` wins.
  `brushConfig` requires `AlphaBlendType`, `ColorBlendType` and `FadeAngle`;
  a missing, non-table or invalid value raises an error before any pixel
  changes.
- A missing brush field raises
  `EditableImage::DrawImageProjected Param BrushConfig, is missing <field>`
  or, for `SampleImageProjected`,
  `EditableImage::DrawImageProjected Param SampleImageProjectedBrushConfig, is missing <field>`,
  and draws nothing.
  Two Studio 0.751.0.7511598 Play sessions raised the first for a config
  holding only `Decal`, naming `FadeAngle`, and the second for an empty
  config, naming `AlphaBlendType` (harness
  `out/relay-coverage/world-batches/render-play`, probe
  `editable_image_projected`).
  That measures only that `FadeAngle` comes before the three other drawing
  fields and that `AlphaBlendType` comes first when sampling.
  The rest of the order, and that every listed field is required, is
  Inference.
- `FadeAngle` weakens a surface seen at an angle by
  `cos(angle) / cos(FadeAngle)`, at most 1; from 90 degrees on nothing fades,
  and back faces are never painted (measured, `rendering_geometry`, `fade` rows).
  `BlendSourceOver`, `Add`, `Subtract` and `NormalMapBlend` color scale the
  source alpha by that factor; the other modes move the canvas toward the
  unfaded result by it (measured, `rendering_blend`, `fade-sixty` rows).
  Values outside `0..=180` or non-finite values are errors.
- Both methods accept a live `EditableMesh`, or a `WrapTextureTransfer`
  whose `PrepareProjectionMeshDataAsync` preparation is still valid.
  Other objects, an unprepared or invalidated transfer, missing or
  malformed dictionaries, invalid projection vectors or invalid brush
  values raise errors without changing the destination.

### WrapTextureTransfer preparation

`WrapTextureTransfer:PrepareProjectionMeshDataAsync()` takes no
parameters, yields until the offline transfer is built, and returns no
values.
It requires the transfer to be parented to a `Decal` whose parent is a
`MeshPart` with mesh content and a `WrapTarget` child in the DataModel.
Rook reads `ReferenceCageMeshContent`, `UVMinBound`, `UVMaxBound` and the
MeshPart's `Size` at preparation time.
`UVMinBound` and `UVMaxBound` that a script never set default to positive
and negative infinity, so each axis takes the cage's own UV range, as the
Creator Hub documents; an explicit value limits the cage triangles whose
UV center lies outside it.

Offline preparation works on local `EditableMesh` content only: the
MeshPart mesh, the `WrapTarget.CageMeshContent` and an optional
`ReferenceCageMeshContent` are `Content.fromObject` values naming live
EditableMeshes, or mesh file URIs the content loader can load (see
[wraps](../characters/wrap.md#mesh-sources)).
A URI that does not load, opaque content, a missing mesh or cage and a cage
without UVs are explicit errors.
The prepared projection mesh keeps the target triangles whose corners
reach the cage surface, gives each corner the barycentric UV of its
closest cage point, remaps UVs linearly between the bounds, scales
positions to the MeshPart `Size` and keeps the corner normals.
When a reference cage is set, cage corners without a shared reference UV
are pruned first, and no shared UVs is an error.
Target triangles with no cage coverage are dropped, and a result with no
triangles is an error.

The prepared data is cached on the WrapTextureTransfer instance.
Changing the target mesh, cage, reference cage, UV bounds, MeshPart size or
the hierarchy invalidates it, and the next projected call raises
`WrapTextureTransfer projection mesh data is invalid; call
PrepareProjectionMeshDataAsync again`.
Calling a projection method before preparation raises
`WrapTextureTransfer projection mesh data has not been prepared`.
Destroying the transfer drops the cache.

Inference and limits: the Creator Hub describes target segmentation for
better projection near cage holes, which Rook does not model; Rook uses
the nearest cage surface for every target corner.
The exact Studio cage-to-target UV transfer, pruning tolerance and scaling
are Inference.
Prepared data is internal: scripts cannot read, convert or publish it, and
Rook stores it in the DOM only.
Normals from the target mesh are not interpolated by the projection code,
which uses each triangle's geometric normal as before.

## Drawing local images on parts

`Decal` and `Texture` children whose `TextureContent` (or legacy `Texture`)
property is `Content.fromObject(editableImage)` now draw that live image on
their part.
The scene gives each `EditableImage` a stable image hash from its instance id
and converts its RGBA8 buffer to the renderer's image layout, with a full mip
chain, only when its content generation changes and at least one part draws it.
The generation advances only when pixels actually differ; failed validation,
no-op draws and writes of the same bytes leave it unchanged, emit no render
change and queue no upload.
`DataModel:take_render_changes` names changed or removed images in
`RenderChanges.editable_images`; a live edit with users draws from the existing
image slot under its stable hash, so only the image is replaced and the part is
not placed again.
The existing `ToRender.images` and `ToRender.upgraded` hand-over carries the
pixels and replacements across `RemoteFrame` without a packet format change.
The renderer uploads replacements under the existing per-frame byte and time
budget, coalescing repeated edits of one image to one queued upload.

Changing a Decal or Texture's `TextureContent` marks its part changed and
switches to the new image.
Destroying an `EditableImage` removes its pixels immediately, drops the scene's
image and part links, and redraws the affected parts without that layer.
Edits while nothing draws an image are not converted or uploaded; the next
binding refreshes from the latest pixels.
Images on different instances are isolated, while Decals sharing one image
share its stable hash and update together.

### GUI ImageLabel and ImageButton

An `ImageLabel` or `ImageButton` whose `ImageContent` holds
`Content.fromObject(editableImage)` draws that live image, and an `ImageButton`
does the same for `HoverImageContent` and `PressedImageContent` while hovered
or pressed.
GUI quads use the same stable per-instance hash and the same scene image slots
as Decals, so a same-size pixel edit queues one replacement under the existing
hash without rebuilding the GUI quads.
Changing an image's dimensions marks the referencing GUI objects to draw again
so their texture coordinates pick up the new size.
The renderer swaps the GUI image under the existing byte and time budget.

A laid-out `ImageLabel` or `ImageButton` registers the live EditableImage
objects in all three of its content properties as users.
When a property is replaced, unbound or set to `Content.none`, or the GUI
object is destroyed, its old links are removed so edits to the old image are
not converted or uploaded again until something newly binds it.
Destroying an `EditableImage` clears its scene image and GUI links, redraws
the affected labels and buttons without the image and turns their `IsLoaded`
false; the next edit of a live image refreshes from the latest pixels when a
GUI object binds it again.
`IsLoaded` reads true while `ImageContent` is a live EditableImage object and
false after that image is destroyed or replaced by other content.

Inference and limits: the stable hash scheme, whole-image replacement and
exactly when a stale texture is swapped are Rook choices, not Studio
measurements.
A conversion allocates the RGBA copy and full mip chain for the whole image,
up to 5.3 MB for 1024 by 1024, and schedules no partial or dirty-region
uploads.
At most one conversion per changed referenced image happens per frame.
A GUI image object counts as a user for all three of its content properties
even when only one is currently shown, so edits to an image referenced only by
a hidden hover or pressed property still convert when it is referenced.
The renderer keeps a replaced GPU image until it uploads the replacement and
keeps its uploaded image cache for the renderer's lifetime; CPU pixel buffers
are freed by `Destroy`.
Decal placement, face orientation, filtering and lighting and GUI image
scaling, filtering, tinting and clipping use the existing renderer paths and
have not been compared with Studio for EditableImage content.
`SurfaceAppearance`, `MeshPart` textures, `ComposeDecalAsync` and
ScrollingFrame bar images still do not draw EditableImage pixels.
Screen GUI rendering is verified headlessly; SurfaceGui and BillboardGui
labels and buttons share the same draw path but have no dedicated world-GUI
test here.
`IsLoaded` for local object content is Inference.

## Verification

Offline tests on 2026-12-19:

- `cargo test -p rook-dom editable_image`: 11 tests, including six
  projection tests covering DrawImageProjected/SampleImageProjected UV
  identity, rotated/translated/scaled geometry and non-unit projector
  vectors, occlusion and backface controls, out-of-bounds and clipped UV
  behavior, degenerate and non-finite triangles, translucent alpha,
  combine modes, alpha locks, BlendIntensity and FadeAngle, and invalid
  inputs leaving the image unchanged, plus the existing buffer, drawing,
  transform, combine and DOM cleanup tests.
- `cargo test -p rook-lua-space editable_image`: 3 tests covering every method's
  valid and invalid inputs, shape and image compositing, transforms,
  raw buffers, `Size` and `Destroy`, isolation, projected draw/sample
  pixels and projection argument errors.
- `cargo test -p rook-engine meshes`: 5 tests, including a server script
  drawing, compositing, reading and writing pixels, running projected
  draw and sample and destroying an image; render changes now name edited
  images in `editable_images`.

Local Decal drawing (2026-12-19):

- Before implementing, `cargo test --offline -p rook-scene --lib
  editable_image_pixel_edits_emit_render_changes` failed with "pixel edit
  produced no render change".
- After implementing, the headless renderer tests in
  `crates/rook-scene/src/look/editable_image_tests.rs` cover known RGBA
  writes and display changes, texture invalidation, Decal rebinding,
  isolated and shared images, image destruction and Decal cleanup,
  unreferenced edits waiting for a binding, repeated edits coalescing to
  one replacement, no-op frames and drawing bytes, and a serialized
  `RemoteFrame` carrying a replacement to a far scene:
  `cargo test --offline -p rook-scene --lib editable_image` passed 9 tests,
  including shared-image updates across two decals.
- `cargo test --offline -p rook-scene --lib content::images` passed 3 tests,
  including coalescing local image upserts.
- `cargo test --offline -p rook-render --lib gpu::cache` passed 5 tests,
  including repeated replacements queueing one upload of the latest file.
- `cargo test --offline -p rook-dom editable_image` passed 11 tests.
- `cargo test --offline -p rook-scene --lib` passed 65 tests before the final
  shared-image test addition; the focused editable_image filter passed 9.
- `cargo test --offline -p rook-engine meshes` passed 5 tests,
  `cargo test --offline -p rook-lua-space --lib editable_image` passed 3 tests,
  and `cargo test --offline -p rook-lua-space --lib asset_service` passed 4 tests.
- WASM compile passed in `web/host` with the shared
  `CARGO_TARGET_DIR=$REPO/engine/rook/target`:
  `cargo check --offline --locked --release --target wasm32-unknown-emscripten
  --features engine,platform,scene,content,render,types,audio,dom --bin
  browser`, sourcing `.tools/emsdk/emsdk_env.sh`.
- `rustfmt --edition 2024 --check` passed on the changed Rust files;
  `cargo clippy --offline -p rook-dom -p rook-render --all-targets -- -D
  warnings` passed; a combined clippy check including rook-scene and
  rook-lua stopped on unrelated pre-existing rook-lua lints
  (`procedural_models.rs`, `reflection.rs`, `teleport.rs`), with no
  diagnostics in the changed files before it stopped.
- `npm run check` passed from the banana-engine root: quality,
  documentation links, 28 quality tests, 4 bundle tests and 12 editor unit
  tests.
  Shared Cargo target `engine/rook/target` was used only (54 GiB free
  at the last check).

Local GUI image drawing (2026-12-19):

- New headless renderer tests in
  `crates/rook-scene/src/look/editable_image_tests.rs` cover known RGBA
  pixels on a screen ImageLabel, in-place color updates without redrawing GUI
  quads, repaint after an image size change, ImageContent replacement,
  unbinding and deferred edits, destruction of the image and of the label,
  unchanged no-op frames and an ImageButton's hover and pressed images.
  `cargo test --offline -p rook-scene --lib editable_image` passed 13 tests.
- `cargo test --offline -p rook-scene --lib` passed 70 tests.
- `cargo test --offline -p rook-gui --lib` passed 81 tests.
- `cargo test --offline -p rook-content --lib` passed 106 tests.
- `cargo test --offline -p rook-dom editable_image` passed 11 tests.
- `cargo test --offline -p rook-render --lib gpu::cache` passed 5 tests.
- `cargo clippy --offline -p rook-gui -p rook-content --lib -j 2 -- -D
  warnings` passed.
- `rustfmt --edition 2024 --check` passed on the changed Rust files.
- WASM compile passed in `web/host` with the shared
  `CARGO_TARGET_DIR=$REPO/engine/rook/target`:
  `cargo check --offline --locked --release --target wasm32-unknown-emscripten
  --features engine,platform,scene,content,render,types,audio,dom --bin
  browser`, sourcing `.tools/emsdk/emsdk_env.sh`.
- `npm run check` passed from the banana-engine root: 181 files checked,
  documentation links, 28 quality tests, 4 bundle tests and 12 editor unit
  tests.
  A later rerun of the workspace check after concurrent edits by another
  session hit compile errors in that session's untracked
  `crates/rook-lua-space/src/api/methods/world_drag.rs`; the changed crates above
  had already passed, and `npm run check:docs` passed after the guide edits.

WrapTextureTransfer preparation (2026-12-20):

- `cargo test --offline --locked -j 3 -p rook-dom` passed 48 tests,
  including eight texture transfer tests: preparation from local mesh and
  cage content with Size scaling and normalized UVs, reference-cage
  pruning and disjoint-UV rejection, invalidation after UV bound or target
  geometry changes with re-preparation, malformed hierarchy and content,
  explicit URI unsupported errors, no-UV cages and the not-prepared and
  destroyed lifecycle.
- `cargo test --offline --locked -j 3 -p rook-lua-space texture_transfer` passed
  3 tests: a prepared transfer paints every projected pixel and samples
  known source corners, unprepared, invalidated, URI reference and
  destroyed-cage errors, and hierarchy and destroyed-transfer errors.
- `cargo test --offline --locked -j 3 -p rook-lua` passed 677 tests and
  `cargo test --offline --locked -j 3 -p rook-engine meshes` passed 5.
- `rustfmt --edition 2024 --check` passed on the changed Rust files.
- No Studio comparison was run: no asset-backed mesh or cage content is
  loadable offline, so the exact transfer and error text stay Inference.

Still to check against Studio: exact antialiasing coverage, combine and
alpha rounding, fractional bilinear edge sampling, read/write bounds and rounding,
`Size` write error text, projector box/basis semantics, projection
occlusion and fade curves, bilinear projection sampling, `WrapTextureTransfer`
preparation, displaying EditableImage content on ImageLabels, ImageButtons,
Decals and Textures, GUI image filtering and tinting, and world GUI labels and
buttons in Studio itself.

## Transformed image readback, 2026-12-20

Two server and client Play runs on Studio 0.751.0.7511598 used an opaque
four-color 2 × 2 source with zero pivot.
Scaling by two at position (1, 1)
produced 16 opaque pixels in both sampling modes.
The upper-left texel
remained opaque red.
A positive 90-degree rotation at (4, 0) put red at
(3, 0) and green at (3, 1).
The harness stores the traces in
`out/relay-coverage/world-batches/image-recheck`.
These observations cover pixel buffer readback.
Browser rendering needs a separate test.

## Transformed image rounding, 2026-12-22

Two server and client Play runs on Studio 0.751.0.7511598 drew the same source with fractional pivots, positions and scales and at angles of 30, 45, 135 and -17.5 degrees, in both sampling modes.
All 183 rows match, byte for byte, with the traces in `out/relay-coverage/image-fractional`.
The bytes at rounding ties fix the order of the arithmetic, all in 32-bit floats: the scale, rotation and pivot make one 2 by 3 matrix, its inverse is the adjugate times the reciprocal of the determinant, and each pixel center is multiplied by that inverse.
Undoing the position, rotation, scale and pivot one after the other gives the same picture but rounds five rows differently.
Inference: that the same order holds for sizes, angles and scales outside those cases.
