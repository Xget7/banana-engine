# Solid modeling and GeometryService

Written from the local Creator Hub snapshot on 2026-12-20 and checked against
one Studio 0.751.0.7511598 server Play replay for the sweep and constraint
cases; other cases remain unmeasured.
Automated Rook tests run offline.

`GeometryService` is the service for geometric operations.
Rook implements
its offline site generator, an offline polyhedral boolean slice for
`UnionAsync`, `IntersectAsync`, `SubtractAsync` and `SweepPartAsync`, and an
offline constraint recommendation slice for `CalculateConstraintsToPreserve`.
`FragmentAsync` cuts a part into the Voronoi cells of the given sites.
A fragment's `MeshSize` is its `Size` divided by the `Size` of the part it was cut from, axis by axis, and a copy, a resize and `ApplyMesh` keep it (Studio 0.751, blocks, wedges and corner wedges; `parity/BE-187/fragment-size`).
`SplitApartAsync` returns Studio's refusal that the API is not yet released.

## GenerateFragmentSites

`GeometryService:GenerateFragmentSites(part, options)` returns Voronoi
sites for `FragmentAsync`.
Creator Hub publishes a Luau implementation
described as nearly identical, and Rook follows it
(`rook-lua-space/src/api/methods/physics/geometry_service.rs`):

- The sites are a jittered grid over the part's box, centered on the part.
  Each cell is `SiteSpacing` wide; the jitter is half a cell in every
  direction, and three quarters of a cell (`√3/2`) on the outer shell when
  the grid is localized.
- Without `SiteSpacing`, the spacing is the cube root of the part's volume
  divided by five for a whole-part fragment, and half the radius for a
  localized one.
- `Origin` and `Radius` come together.
  With both, the grid covers the
  sphere of that radius around the origin, the first returned element is an
  inner array holding every site outside the radius, and the remaining
  elements are the sites inside it.
  With neither, the result is a flat
  array over the whole part.
- One of `Origin` and `Radius` alone logs
  `Either both origin and radius should be provided, or neither.` and
  returns an empty table, as the published implementation does.
- Wrong argument types use Roblox's `Argument 1 missing or nil`,
  `invalid argument #2 ...`, `Unable to cast ...` style messages.
  A
  non-positive or non-finite `SiteSpacing` or `Radius` is refused rather
  than producing an unbounded grid.
  A grid above 1,000,000 sites is
  refused too; that cap and the exact error wording are Rook's, not
  measured from Studio.

The site positions are random: Rook uses its own PCG32 generator seeded
from the clock, so two calls differ just as Studio's do.
The count of
sites, their cell, and their inside/outside split are determined by the
inputs.

Known differences from Studio:

- Rook centers the grid on the part's `CFrame`.
  Studio's published
  implementation uses `ExtentsCFrame`, which Rook doesn't expose.
  For a
  primitive part the two coincide; for a MeshPart whose geometry is not
  centered in its box they can differ.
- A MeshPart is treated as its `Size` box, not its mesh surface.
  The
  published implementation does the same.
- Studio's real spacing heuristic may differ from the published one; Rook
  follows the published code.

Automated coverage: `rook-lua` test
`physics::geometry_service::generate_fragment_sites_grids_the_part_box`,
`generate_fragment_sites_localizes_around_origin`,
`generate_fragment_sites_needs_both_origin_and_radius`,
`generate_fragment_sites_rejects_bad_input`, and the unit tests in
`geometry_service.rs` (seed repeats, spacing counts, localized split, cap).

## Offline polyhedral boolean slice

Rook implements `GeometryService:UnionAsync`,
`GeometryService:IntersectAsync` and `GeometryService:SubtractAsync`
offline for primitive polyhedral `Part` geometry: `Block`, `Wedge` and
`CornerWedge`, including arbitrary CFrames and any number of parts.
It uses a polygon BSP boolean in
`rook-csg/src/lib.rs`, not a box or
input copy:
the returned part carries real CSG boundary polygons encoded as
`CSGMDL2` in `MeshData`, exact result-surface mass in `PhysicalConfigData`,
`Size` and `InitialSize` set to the result's local bounds, and
`TriangleCount` set to the triangulated polygon count.
`CFrame` is the main part's, and geometry vertices stay in that part's
coordinate space, matching the Creator Hub statement that returned parts
share the main part's coordinate space.

The operations follow CSG semantics:

- `UnionAsync` returns the space occupied by the main part or any other
  part.
  It returns `UnionOperation`s named `Union`.
- `IntersectAsync` returns the space of the first part inside the union of the others (measured for `GeometryService`, `studio-queue-19/vehicles`; `BasePart:IntersectAsync` does the same, not measured).
  It returns `IntersectOperation`s named `Intersection`.
- `SubtractAsync` returns the space occupied by the main part minus every
  other part.
  It returns `UnionOperation`s named `Union`.

Collision geometry stays faithful to each result:

- `UnionAsync` keeps the convex hull of each input part, whose union is the
  result because every supported input part is convex.
- `IntersectAsync` and `SubtractAsync` never keep an input hull or use the
  result bounds as a hull.
  They decompose the result into disjoint convex
  cells by splitting the main part with the other parts' face planes, keep
  the cells inside every part for intersection or the cells outside every
  subtracted part, and store one convex hull per surviving cell.
  Removed regions and enclosed cavities therefore collide as empty space,
  and the cells' volumes sum to the result volume.

An empty result, such as an intersection of disjoint parts, a subtraction
that removes the whole main part, or subtracting a part from itself,
returns an empty array rather than a fake part.
The Creator Hub `GeometryService` page does not state the empty-result
behavior; the older `BasePart:SubtractAsync` page says a completely empty
subtraction fails, so returning an empty array is Rook's offline choice and
is not measured from Studio.

`SplitApart` defaults to `true`: disconnected components of the result
become separate parts, each with its own result mesh and collision hulls.
Parts of a union stay connected only where they share area: balls or blocks that meet at one point or along one edge come apart, as blocks on one face or overlapping do not (measured in Studio 0.751 Play on 2026-12-27, probe `splitapart`).
Rook applies the same rule to subtraction and intersection results, where it isn't measured.
`SplitApart = false` keeps them in one operation whose geometry and
collision hulls still contain only the result.
`RenderFidelity` and `FluidFidelity` are accepted and stored.
Any `CollisionFidelity` is accepted (`studio-queue-2/geometry`).
`Hull` collides as one hull around the result.
A `UnionAsync`, `IntersectAsync` or `SubtractAsync` result asked for `Box` keeps it while the center of its bounds is the first part's center, and reports `Hull` otherwise (measured, `studio-queue-18/vehicles`, `studio-queue-17`, `studio-queue-12/leftovers`, `studio-queue-6/csg`, `studio-queue-2/geometry` and `studio-queue-19/vehicles`).
This holds for results of another size than the first part too (measured, `studio-queue-19/vehicles`).
`AssetService:CreateMeshPartAsync` keeps `Box` on a mesh that is a box; on any other mesh the part reads `Hull` and still collides as its bounding box (measured, `studio-queue/rigs-meshes`, `studio-queue-10/content` and `world-batches/uncaptured-meshes-collections-fluid`).
No single rule explains all three.
`MeshPart` results report `Box` as `Hull`.
Collision blobs use `CSGPHS` version 7 with that fidelity byte.

A union of unturned blocks is drawn over its true corners: the faces of one color on one plane are one surface, cut only where another face has a corner on it, so the mesh is closed (measured in Studio 0.751 on 2026-12-27: pairs of blocks aligned, offset, overlapping and of two colors).
Three or more blocks follow the same rule by Inference.
Turned blocks, other shapes and unions that leave more than 4096 faces keep the faces the clipping left.
Mass and collision come from those faces in every case.

A `MeshPart` with no mesh counts as a block of its `Size` in `UnionAsync`, `IntersectAsync` and `SubtractAsync`.
With no other part, each of the three returns that block (measured, probe set `be187-empty-meshpart/attributes`).
Every result is then a `MeshPart` named `MeshPart`, with the first part's frame, material, `CanCollide` and `Anchored`, `Color` white and the asked `CollisionFidelity` (measured in Studio 0.751 Play, probe set `be187-empty-meshpart`).
In Studio a union's collision can stand up to 0.73 studs above its surface where the empty part sticks out, and `CreateEditableMeshAsync` cannot read a result's `MeshContent`.
Rook keeps the collision of the same union of blocks and can read the result.

The same three calls take a `MeshPart` that `SweepPartAsync` or one of them generated, with that mesh's faces at its current `Size`, concave and resized ones included, at every `CollisionFidelity` of the input (measured in Studio 0.751 Play, probe sets `be187-empty-meshpart/cleared` and `be187-empty-meshpart/nonbox`).
Rook splits a concave input's collision into convex cells along its faces.

A `MeshPart` result at `Default` then collides on an approximation of those cells (measured in Studio 0.751 Play, sets `geometry-openings103`, `geometry-openings103b` and `geometry-openings103c`, and probe set `be187-empty-meshpart/grid`):

- Take the convex hull of the whole result.
- A piece whose own hull holds more empty space than 5% of the whole hull's volume is cut at the middle of its longest side, X before Y before Z on a tie, and each half is taken again.
- Every other piece collides as its convex hull.

So a 2 by 2 opening in a 6 by 6 frame 2 deep leaves a diamond, a 1 by 1 opening is filled, and the same 2 by 2 opening is filled in a frame 8 deep, whose first cut runs across the depth.
The 5% is Fitted between 4.5% (filled) and 5.0% (open).
Two openings that leave only 2 and 0.5 studs of a 24 and a 6 stud frame are still narrower at their corners in Rook, because Studio cuts one more piece there, which holds 3.5% (Approximation).
Curved and slanted results were not measured (Inference), and neither was a `SweepPartAsync` or `FragmentAsync` result, which keeps its cells.
On the same samples, `PreciseConvexDecomposition` and a `UnionOperation` subtracted from plain parts at `Default` match a frame built of four `Part`s.
These are rays along the depth and from the middle of the opening at those sizes: they give no rule for other shapes, and Studio reports a hit for a ray that runs along a slanted face, a tie that nothing should depend on.
With such a mesh among its inputs, a call fails with `mesh geometry is too complex` past 4096 input triangles, 20000 result triangles or 4000000 clipped polygons; this refusal is Rook's own, and Studio's limits are not measured.
The call is synchronous and no script timeout interrupts it: in a native development build, accepted inputs under 4000 result triangles took about 1 s, and the crossed combs of 24 and 28 teeth, the slowest accepted results of the budget fixture, took 0.6 to 3 s on a loaded machine.
In the browser build in Chrome the same fixture stalls the game for 0.46 s at most in an accepted call, the crossed combs of 28 teeth, and for 0.21 s at most in a refused one, the same in three runs (2026-12-26).

`UnionAsync` takes `Cylinder` parts.
Measured in Studio 0.751 on 2026-12-26: a cylinder alone, or around a part hidden inside it, makes a union of 92 triangles with 0.775461 of the volume of its box, the box as wide as the smaller of the cylinder's Y and Z, turned or not.
That is a prism of 24 sides whose corners are where the sides of a square, cut in thirds, project onto the circle; Rook uses it for the mesh (Inference: rays at `PreciseConvexDecomposition` fit those corners, and the drawn vertices aren't read).
At `PreciseConvexDecomposition` the cylinder collides on those corners, and at `Default` as a regular prism of 24 sides (rays).
Studio's `PreciseConvexDecomposition` rays also find slightly turned faces at most sizes, which Rook doesn't.
A part strictly inside a cylinder adds nothing to the union's surface.
Parts that cross or touch a cylinder's surface aren't measured.
A union with a cylinder fails as too complex past the limits above, counting 26 input faces for each cylinder; this refusal is Rook's own.

Two unrotated blocks of one color that share a whole face make a union drawn as one block of 12 triangles, and two colors keep the seam and make 20 (measured in Studio 0.751 on 2026-12-27).
Blocks that share only part of a face still get another triangle count than in Studio.

`UnionAsync` also takes `Ball` parts.
Measured in Studio 0.751 on 2026-12-26: a ball around a part hidden inside it makes a union of 432 triangles, the hull of a cube with six squares along each edge pushed out onto the sphere, turned with the ball.
Its mass matches that mesh within one step of a 32-bit float at d = 1, 4, 7, 12, 20, 40 and 100, and Studio's rays at `PreciseConvexDecomposition` find the same surface.
At `Default` Studio collides on another surface, from 0.065 studs inside that hull to 0.049 studs outside it on a ball of 12 studs; Rook uses the hull there too.
A part strictly inside a ball adds nothing to the union's surface.
A block apart from a ball leaves the ball's triangles whole: the two make 444.
A block or ball crossing a ball's surface cuts only the faces it reaches, and the new points are where an edge of one surface crosses the other: a 3 stud block on a ball of 8 makes 482 triangles, balls of 8 and 6 studs make 908.
A block face touching a ball at one point, or 0.001 studs from it, leaves 444 triangles; 0.001 studs into it makes 462.
Rook cuts that way when a part is a ball, and keeps the general boolean when surfaces lie in one plane or the cut surface would not close.
Faces lying in one plane aren't measured.
A union with a ball counts 432 input faces for each ball towards the limit above.

The slice refuses `Ball` and `Cylinder` parts in other operations, other `MeshPart`
and `PartOperation` inputs, non-`BasePart` inputs, empty part arrays,
non-finite or non-positive sizes and malformed options with explicit
errors that name the called method.
Those curved shapes, arbitrary meshes and CSG inputs from existing operations
need a real mesh/boolean pipeline Rook does not have offline yet.
The slice also does not simplify results above 20,000 triangles or populate
`ChildData`.
There is no separate part-count cap; the collision cell count grows with
the cutter face planes processed for an intersection or subtraction.

## SplitApartAsync

Studio refuses every call with `GeometryService:SplitApartAsync: This API is not yet released!`, and so does Rook (`studio-queue-2/geometry`).
A missing argument still reports as missing.

Automated coverage: unit tests in `rook-csg` and `geometry_service.rs`, plus
`rook-lua` tests `physics::geometry_service::union_async_and_substitute_geometry_match_studio_fixture`,
`union_async_builds_real_nonconvex_geometry` (decoded mesh bounds, volume
120 for two overlapping 4-stud cubes, ray misses through the bounding box's
missing corner and no hit through the concavity), `union_async_splits_disconnected_parts_by_default`,
`union_async_rejects_unsupported_geometry_and_bad_input`,
`intersect_and_subtract_async_are_implemented`,
`intersect_async_builds_real_overlap_mesh_and_collision`,
`subtract_async_builds_real_cut_mesh_and_collision`,
`intersect_and_subtract_handle_disjoint_containment_and_empty_results`,
`subtract_async_enclosed_cavity_has_real_mesh_and_concave_collision`,
`intersect_and_subtract_keep_main_coordinate_space_and_transforms`,
`subtract_async_splits_disconnected_bodies_by_default` and
`intersect_and_subtract_reject_unsupported_geometry_and_bad_input`.
The CSG unit tests also check wedge and corner-wedge volumes, disjoint,
contained, identical and face-touching operands, and that decoded collision
hull volumes sum to the result volume.

## CalculateConstraintsToPreserve

`GeometryService:CalculateConstraintsToPreserve(source, destination, options)`
recommends where attachments and constraints from the original part should go
after a solid modeling operation replaces it with the destination parts.
Rook implements the documented table shapes and option names offline from
genuine part topology and real attachment and constraint references.
The source and every destination may be a polyhedral primitive `Part`
(`Block`, `Wedge`, `CornerWedge`) or a `PartOperation` carrying local
`MeshData` or `MeshData2` bytes from this slice.
Geometry is built lazily: a call with no attachments left to emit and no live
`Touching` weld returns an empty table without checking source or destination
geometry.
Measured Studio 0.751.0.7511598 replay returned an empty table for a curved
`Ball` source, an empty `UnionOperation` source or destination, and a
`MeshPart` destination when the source had no attachments.
When an attachment or live contact does need geometry, curved `Ball` and
`Cylinder` parts, `MeshPart`s and `PartOperation`s without local mesh bytes
are refused explicitly instead of being approximated by their boxes.
Existing local test coverage also checks that malformed options or invalid
arguments create or change nothing.

Attachment positions use the attachment's `CFrame` relative to its part.
For each direct child `Attachment` of the source part that a call emits,
Rook computes the true point-to-triangle distance to the source surface and
the minimum true distance to any destination surface, including cut faces
and enclosed cavity walls from decoded `CSGMDL2` geometry.
The recommendation keeps the attachment when the absolute change between
those two distances is at most `tolerance`, and drops it by returning `nil`
for both `AttachmentParent` and `ConstraintParent` otherwise.
The nearest destination surface chooses `AttachmentParent`.
`ConstraintParent` is the same destination when the constraint is directly
parented to the source part and `nil` otherwise.
Measured Studio replay gave `nil` `ConstraintParent` for a `HingeConstraint`
parented to `Workspace`, while preserving its attachment at the destination.
Mapping a constraint child of the source to the destination is covered by
local live controls and remains Rook behavior without a separate Studio
measurement.
A preserved attachment with no constraint gets `Constraint = nil` and
`ConstraintParent = nil`.

Rook treats a constraint as live only when the constraint instance is a
descendant of `Workspace`.
Measured Studio replay with the source, destination and constraints under the
detached source ignored `SpringConstraint`, `RodConstraint`,
`WeldConstraint` and `NoCollisionConstraint`, while a `HingeConstraint`
parented to `Workspace` was still associated with its attachment even though
the parts themselves were detached.
Whether every referenced part must also be in `Workspace` for a live weld is
unmeasured; local live controls parent the source, neighbor and constraints
under `Workspace` as positive controls.
With default `dropAttachmentsWithoutConstraints = true` an attachment with no
live associated constraint is not returned; with `false` it is returned with
its parent recommendation and `Constraint = nil`.
Live constraints are found through real `Attachment0` and `Attachment1`
references, in either slot, not by names or hierarchy.
One row is returned per attachment and associated live constraint.
Rows use the documented general fields `Attachment`, `Constraint`,
`AttachmentParent` and `ConstraintParent`; parent fields are explicit
`nil`s for dropped items.

`WeldConstraints` and `NoCollisionConstraints` are found through their real
`Part0` and `Part1` references to the source only when the constraint
instance is a descendant of `Workspace`.
Their rows resolve the source side to a destination part and leave an
unoperated other side as its original part, preserving whether the source
was `Part0` or `Part1`.
Weld rows use `WeldConstraint`, `WeldConstraintParent`,
`WeldConstraintPart0` and `WeldConstraintPart1`.
NoCollision rows use `NoCollisionConstraint`, `NoCollisionConstraintParent`,
`NoCollisionConstraintPart0` and `NoCollisionConstraintPart1`.
`weldConstraintPreserve` accepts the documented enum values.
`None` omits weld rows.
`All` returns a row for every destination part replacing the source side.
The default `Touching` returns only destination parts whose actual decoded
surfaces intersect, touch or contain the other connected part, using the
geometry epsilon of the boolean mesh code rather than a stud threshold.
NoCollision rows are not filtered by a weld option and are returned for
each destination part.
When the destination array is empty, attachment and NoCollision rows carry
`nil` parents; an `All` weld row also carries a `nil` parent with the
original parts, while the default `Touching` mode does not return a row
because there is no resulting surface to touch.

Argument and option failures use the measured Studio wording.
A missing source argument is `Argument 1 missing or nil` and an explicit nil
source is `CalculateConstraintsToPreserve: source cannot be nil`.
Non-`BasePart` source and destination entries give
`CalculateConstraintsToPreserve Error: source input must be a BasePart` and
`CalculateConstraintsToPreserve Error: parts in destination input must be a
BasePart`.
Non-instance source or destination entries give `Unable to cast value to
Object`, and a string destination gives `Unable to cast string to Array`.
An omitted or nil destination argument is `Argument 2 missing or nil`.
Non-dictionary options give `Unable to cast string to Dictionary`.
Key type failures name the key: `argument for Key 'tolerance' needs to be a
float`, `argument for Key 'weldConstraintPreserve' needs to be a
Enum.WeldConstraintPreserve` and `argument for Key
'dropAttachmentsWithoutConstraints' needs to be a boolean`.
`tolerance` accepts any Lua number, including negative, NaN and infinite
values, as measured; non-numbers fail with the float message.
`weldConstraintPreserve` accepts only an `Enum.WeldConstraintPreserve`
item; another enum or a string gets the enum message.
Every valid call reads the scene only.
Rows are ordered as attachments in source child order, then their associated
constraints in creation order, then `WeldConstraint` rows, then
`NoCollisionConstraint` rows, each in creation order.

### Studio replay and remaining uncertainty

The harness `out/relay-coverage/sweep-play/replay` holds one Studio
0.751.0.7511598 server Play capture.
Measured constraint observations:
an omitted tolerance kept a surface attachment at distance change zero;
a tolerance of `0.1` preserved the interior attachment whose source distance
and result distance were both 1, confirming the absolute difference between
the two surface distances rather than the direct resulting-surface distance;
the removed-surface attachment at distance change 1 dropped at `0.1`;
detached general and part-level constraints were ignored;
a `Workspace`-parented hinge was associated while its `ConstraintParent` was
`nil`;
all ten detached weld and NoCollision scenarios returned zero rows; and the
validation probes above matched.
The harness has no trace for `sweep-errors`, which is excluded from the
replay and was not run.
The omitted tolerance default of zero, the exact `Touching` contact rule,
split-result piece selection, empty-destination rows, nested attachments
and live Studio captures for `Workspace`-parented constraints and welds
remain Rook/Inference and are covered only by local controls.
Existing local controls are the tests listed below plus the controlled cases
under `out/relay-coverage/go-csg-constraints/cases/` and
`out/relay-coverage/sweep-play/cases/`.

Automated coverage: `rook-lua` tests
`physics::geometry_service::calculate_constraints_preserves_attachments_by_surface_topology`,
`calculate_constraints_matches_detached_studio_capture`,
`calculate_constraints_uses_surface_distance_change_and_explicit_tolerance`,
`calculate_constraints_selects_split_piece_by_topology`,
`calculate_constraints_handles_weld_and_no_collision_references`,
`calculate_constraints_supports_part_operation_source_geometry`,
`calculate_constraints_returns_dropped_parents_for_empty_destination` and
`calculate_constraints_rejects_bad_input_without_scene_changes`.

## BasePart boolean methods

Rook implements `BasePart:UnionAsync`, `BasePart:IntersectAsync` and
`BasePart:SubtractAsync` with the same offline kernel for the same
supported shapes.
Unlike `GeometryService`, the receiver is the main part, the first argument
is the `Instances` array of other parts, and the optional
`collisionfidelity` and `renderFidelity` arguments are positional enum
values with defaults `Default` and `Automatic`.
The result is one unparented `Instance`: `IntersectOperation` named
`Intersection` for intersection, and `UnionOperation` named `Union` for
union and subtraction.
Disconnected bodies stay in that single operation, as the old API has no
`SplitApart` option.
At least one operand must be linked to the DataModel, through the receiver
or any listed part; detached operands fail with
`CSG API requires at least one object to be linked to a DataModel`.
An empty intersection or subtraction returns `nil` without creating an
instance.
A destroyed operand is cut like any other, by both APIs (measured, set `geom102`).
`GeometryService` keeps its separate behavior: operands need not be linked,
and results are returned as an array, empty when the result is empty.
The result keeps the main part's coordinate space and copies
`Color`, `Material`, `MaterialVariant`, `Reflectance`, `Transparency`,
`CanCollide`, `Anchored` and custom physical properties from the receiver.
`RenderFidelity` is stored from the argument; `FluidFidelity` stays
`Automatic`.
`CollisionFidelity` accepts only `Default`; other values fail explicitly.
Every invalid call validates before creating an instance, leaving the
scene unchanged.

Measured in Studio 0.751.0.7511598 on 2026-12-20 with two server Play
captures per case in the harness
`out/relay-coverage/basepart-controls` evidence: both detached operands
fail for all three methods with the exact DataModel error above; linking
either the calling part or the listed part through `Workspace` or
`ReplicatedStorage` succeeds; intersection is named `Intersection`;
disjoint intersection and full subtraction return `nil`; and the inputs
stay unchanged and unparented.
The repaired native replay matches all three differential cases
(`geometry/links`, `geometry/parented`, `geometry/part`).

Automated coverage: `rook-lua` tests in `base_part.rs`
`base_part_boolean_async_copies_properties_and_respects_fidelity`,
`base_part_boolean_async_builds_real_geometry_and_raycasts` (decoded mesh
volumes 120, 8 and 48, collision hulls, rotated nonzero world-space CFrames
and workspace rays through removed regions),
`base_part_boolean_async_rejects_bad_input_without_scene_changes`,
`base_part_boolean_async_supports_wedge_and_corner_shapes` and
`base_part_boolean_async_requires_datamodel_link_and_nils_empty_results`,
plus the CSG unit test `encoded_results_declare_default_collision_fidelity`.

Limits: the Studio captures cover operand linkage through `Workspace` and
`ReplicatedStorage`, exact error wording, the `Intersection` name and `nil`
for empty results; no new Studio run was made for this repair.
Linkage to the DataModel is checked as descent from the DataModel root, so
parts under other services are expected to count but are unmeasured.
Positional argument casting, property copying including legacy physical
property names, the `CSGPHS` version 7 fidelity byte, non-positive sizes,
multiple result bodies and validation precedence among invalid arguments
remain Rook choices grounded in the Creator Hub pages and existing kernel.
Collision fidelity values other than `Default`, curved shapes, MeshParts,
PartOperations and Terrain remain refused instead of faked.
`Density`, `Elasticity`, `ElasticityWeight`, `Friction` and `FrictionWeight`
are copied when the engine exposes those properties; modern physical
properties travel through `CustomPhysicalProperties`.

## Offline local union rendering

`SceneCache` renders a `PartOperation`'s own geometry from valid local
`MeshData` or `MeshData2` bytes without requiring an external `Content`
asset.
Local geometry is tried first and wins when it decodes; otherwise the
existing `Content`/`AssetId` asset path runs.
Each distinct byte blob is decoded by the same union mesh reader as union
assets, hashed with BLAKE3 into a `MeshHash`, and inserted into
`Scene::meshes` for the existing `DrawShape::File` renderer path.
That shares local geometry between instances with equal bytes, keeps
`Size / InitialSize` scaling, `CFrame` placement, `UsePartColor` vertex
colors, `NegateOperation` color and face decals, and reports dropped
`MeshHash` values through `ToRender` for renderer cleanup.
`SubstituteGeometry`, other geometry property changes, `Destroy`, leaving
the drawn tree and replacing valid bytes with invalid data update or drop
the local mesh.
Empty, `CSGK`, truncated, mis-listed, non-finite or triangle-less blobs
draw nothing rather than a box.
This path is for `PartOperation` local blobs; `MeshPart` local blob
rendering is not wired.

Automated coverage: `rook-scene` tests
`look::union_tests::union_async_local_mesh_extracts_and_renders_concavely`
(real `GeometryService:UnionAsync` output, decoded bytes, bounds, volume,
inside/outside concavity and a headless render with the bounding box's
missing corner left empty),
`local_union_transform_and_size_scale_are_extracted`,
`substituting_local_union_geometry_replaces_the_extracted_mesh`,
`destroying_a_local_union_removes_and_drops_its_mesh`,
`invalid_local_union_mesh_data_draws_nothing`,
`corrupting_local_union_mesh_data_invalidates_the_old_mesh`,
`local_union_mesh_data2_shared_string_is_drawn` and
`local_union_mesh_hash_is_content_hash`.

Limits:

- Local union rendering is checked by offline scene extraction and
  headless renderer tests, not in Studio; precedence over an external
  `Content` asset, invalid-data handling and invalidation timing are
  Rook's offline behavior.
- `ChildData` is not populated.
- The `FragmentAsync` argument errors are Rook's own.
- `SweepPartAsync` matched the Studio `sweep-basic` and `sweep-transforms`
  replay; `sweep-errors` has no captured trace and is excluded.
- `CalculateConstraintsToPreserve` matched the measured Studio constraint
  replay for detached constraints, detached welds and validation.
  Workspace-live controls, the omitted tolerance default of zero, the
  `Touching` contact rule, split piece selection, empty-destination rows,
  `ConstraintParent` mapping for source-parented constraints and row ordering
  beyond the captured child order remain Rook/Inference without separate
  Studio live captures.
- The fixture comparison is the recorded Studio observation in the
  harness `relay-coverage/cycle19` and `go-wasm` evidence, not a new
  Studio run.
  `IntersectAsync` and `SubtractAsync` have offline automated tests but no
  Studio differential fixture; their empty-result behavior, default
  result names and exact error wording are documented as Rook/Inference
  choices, not Studio measurements.

Rook also decodes existing union geometry from content assets and local
files ([unions](unions.md)).
