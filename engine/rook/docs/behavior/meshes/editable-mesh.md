# EditableMesh

Behavior follows the Creator Hub's
[EditableMesh reference](https://create.roblox.com/docs/en-us/reference/engine/classes/EditableMesh)
retrieved 2026-12-18.
The rules under [Measured in Studio](#measured-in-studio) come from saved captures.
The rest is unmeasured unless it names a capture.

## Measured in Studio

Two Studio 0.751.0.7511598 Play sessions agree on these rules.
The captures are in the harness under `out/relay-coverage/world-batches/render-play` and `render-detail`, probes `editable_mesh_bones`, `editable_mesh_topology`, `editable_mesh_queries`, `editable_mesh_attributes` and `editable_mesh_batch`.

- An ID that names nothing raises `Invalid id`, whatever its type.
- `GetBones` lists virtual bones before the others, in one array that Studio reorders by swapping (measured, `studio-queue-10` probe `bone_order` and `studio-queue-11` probe `bone_kinds`).
  A new virtual bone trades places with the first ordinary one, a bone that changes kind trades places across the boundary, and the last bone fills the place of a removed one.
  Removing a virtual bone follows the same two steps (Inference).
- `AddBone` needs `Name`, `CFrame` and `Virtual`; a missing one raises `Missing bone <field> value`.
- A FACS pose that names an ordinary bone raises `Only virtual bones can be used in Facs Poses, unable to use bone "<name>", id <id>`.
- Colors and alphas are kept in 8 bits: `min(255, floor(256 * x)) / 255`, the rule bone weights follow.
- `Triangulate` gives both triangles new face IDs, and the quad's ID stops existing.
- `RaycastLocal` reaches as far as its direction is long, and a surface exactly at its end is not hit.
- `BatchGetValues({})` returns two empty tables.
- `Clear` starts the IDs over, so the first vertex added afterwards has the first ID again.
- After `Destroy`, reads answer as an empty mesh does.

## What Rook keeps

`EditableMesh` is a `NotCreatable` class whose superclass in the API dump is
`Object`, not `Instance`.
Scripts cannot create one with `Instance.new` and cannot call `Clone` or
`Parent` on it.
Rook stores one geometry value per `EditableMesh` instance in the DOM
(`crates/rook-dom/src/editable_mesh.rs`), copied by `Clone` where the DOM
allows it and dropped when the instance is destroyed or collected.
Every one of the 95 methods listed for `EditableMesh` in the pinned API
database is implemented as offline geometry behavior.

Edits change no `MeshPart` collision or size.
A MeshPart takes both when [`CreateMeshPartAsync`](../content/asset-service.md) builds it and when [`ApplyMesh`](file-meshes.md#applymesh) copies such a part.
The integration tests assert that edits leave `RenderChanges` empty
while a server or client script can still query and edit geometry.
Serialization, replication and opaque `Content` conversion are not
implemented yet.

## Stable IDs

IDs are positive 64-bit integers made by `rook-dom` with the attribute type
in the high bits and a per-type serial in the low bits.
Removing an element never frees its ID; only `Clear` starts them over.
Removing an element makes its ID invalid for every typed getter, while
`IdDebugString` still describes the removed ID by type and serial (`v12`,
`f3`, `n1`, `u1`, `c1` in Rook's numbering; Studio's exact ID encoding is
not measured).
The following rules come from the Creator Hub reference:

- Vertices carry one position; normals, UVs and colors are separate
  attribute IDs assigned per face corner.
- A new face corner reuses the normal, UV and color IDs of the vertex's
  first existing face; a vertex used for the first time gets a fresh
  automatic normal, UV `(0, 0)` and white color with alpha 1.
- `GetVertexNormals`, `GetVertexUVs` and `GetVertexColors` report one ID
  per referencing face corner in face and winding order, including
  duplicates of a shared attribute.
- `SetFaceVertices` keeps the face ID, preserves attributes positionally
  on existing corners, and assigns automatic attributes to added corners.
  It converts triangles and quads in either direction unless the mesh is
  fixed-size.
- Removed faces and attributes stay until `RemoveUnused` runs, which
  removes only vertices, normals, UVs and colors no remaining face uses and
  returns the removed IDs in ascending order.
- `Clear` removes every vertex, face, attribute, bone, skinning binding and
  FACS pose.

## Limits and fixed size

`AddVertex` and `BatchAdd` stop at 60,000 vertices; faces stop at 20,000
triangles, where a quad counts as two.
`AddBone` stops at 256 bones (the Creator Hub does not name the bone
limit, so this is Inference).
Bone names are unique and limited to 100 characters.

A fixed-size mesh (`AssetService:CreateEditableMeshAsync` with
`FixedSize` true in the future, or `EditableMesh::into_fixed_size` in
Rook) allows position, normal, UV, color and color-alpha edits and
same-length face vertex replacement.
It refuses `AddVertex`, `AddNormal`, `AddUV`, `AddColor`, `AddFace`,
`AddTriangle`, `AddBone`, `RemoveBone`, `RemoveFace`, `RemoveUnused`,
`Clear`, `MergeVertices`, `BatchAdd` and `BatchRemove` with
`Cannot modify topology of a fixed-size EditableMesh`.
`Triangulate` is a no-op without quads and refuses a fixed-size mesh with
quads.
`FixedSize` is read-only and its database security denies scripted writes
with `The current thread cannot write 'FixedSize' (lacking capability
RobloxEngine)`.

## Normals, UVs, colors and quads

Automatic normals are calculated on read: the face normal is the
normalized cross product for a triangle and the normalized area-weighted
sum of the two v0-v2 split triangles for a quad.
For a normal ID, Rook sums the area-weighted normals of each face that
uses the ID once and normalizes the result, returning zero for a
degenerate or unused normal instead of NaN.
`SetNormal`, `AddNormal(vector)` and `BatchSetValues` store a manual vector
verbatim; `ResetNormal` and `BatchSetValues(normalIds, nil)` return it to
automatic.
Exact Studio smoothing weights and degenerate-normal behavior are
unverified.

UVs and colors are edited in place through their IDs or swapped per
corner with `SetFaceUVs`, `SetFaceNormals`, `SetFaceColors`,
`SetVertexFaceUV`, `SetVertexFaceNormal` and `SetVertexFaceColor`.
Color alpha is clamped to `0..=1`.

Queries and `FindClosestPointOnSurface` split a quad along its v0-v2
diagonal and return three of its four vertex IDs with barycentric weights
summing to 1.
`RaycastLocal` is two-sided, returns the nearest non-negative hit and
returns `nil` on a miss, a parallel ray or a zero direction.
`Triangulate` chooses the diagonal with the larger minimum interior angle
for convex quads (shorter diagonal on ties, interior diagonal for concave
quads).
The exact quad diagonal heuristic is unverified.

`MergeVertices(tolerance)` unions vertices in connected groups within the
tolerance and keeps the smallest ID in each group.
Faces keep their corner attribute IDs and take the surviving vertex ID.
The merged vertices stay in the mesh until `RemoveUnused`.
The result maps each merged vertex ID, written as a string, to its survivor, for groups of three or more vertices only.
Studio merges a lone pair and lists neither vertex (Studio 0.751.0.7511598, harness `out/relay-coverage/studio-queue-13/reviews`, probe `merge_vertices_order`, and `studio-queue-10/content`, probe `merge_vertices_shape`).
A negative or non-finite tolerance is an error; tolerance 0 merges
vertices at exactly equal finite positions.

Which vertices Studio groups together is open.
Studio does not group by connected component: a line of five vertices one stud apart keeps three of them at tolerance 1.
Its grouping also depends on where each vertex ID sits along the line (`studio-queue-18/vehicles`, probe `merge_vertices_order`), and no rule tried so far fits all the captured rows.

## Bones, skinning and FACS poses

`AddBone`, `RemoveBone`, `GetBoneByName`, bone names, CFrames, virtual
flags and parent links are implemented with duplicate-name, missing-bone,
100-character and cycle checks.
`SetBoneParent(id, 0)` makes a root.
A vertex holds up to four distinct existing bones and matching weights in
`0..=1`; `RemoveBone` clears the bone from every vertex's bones and
weights and from every FACS pose, and reparents its children to root.

On 2026-12-20, Studio 0.751.0.7511598 returned 0.25098041 for an input
of 0.25 both before and after removing the other bone.
Two Play runs per fixture agreed on the server and client.
Rook applies `min(255, floor(256 * w)) / 255` independently to each
weight on assignment.
This rule fits the 22 input rows in the harness
`weight-detail` and `weight-boundaries` captures under
`out/relay-coverage/world-batches/`.
The probes measure readback only.
The internal Studio representation
and rendered deformation remain unverified.

FACS base and corrective poses only accept virtual bones.
Base poses map a `FacsActionUnit` to bone transforms; corrective poses map
two or three distinct action units, stored in canonical sorted order so
`GetFacsCorrectivePose` finds a combination regardless of the order passed
in.
Setting an empty pose list removes the pose.
Non-virtual bones, duplicate bone IDs and wrong array lengths are errors.
Rook does not enforce Roblox's note that corrective combinations of a left
and right action unit cannot be expressed.

## Batching

`BatchAdd` creates vertices, normals, UVs, colors (with a matching alpha
array as its third argument) and faces; checks and additions are
all-or-nothing for limits and invalid inputs.
`BatchGetValues` returns values in ID order and returns `(values, nil)`
except for colors, which return `(colors, alphas)`, and an empty list; mixing attribute types,
or passing face, bone or invalid IDs, is an error.
`BatchSetValues` writes in order and, as the Creator Hub specifies for
batching, keeps updates before the first invalid ID before stopping.
Its `values` argument may be `nil` only for normal IDs, resetting each
normal to automatic.
`BatchRemove` raises `BatchRemove: faceIds must be an array` for anything that is not a table (Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/repair-editables`, probe `editable_mesh_batch`).
It validates every face ID first, so an invalid or already
removed ID removes nothing; duplicates collapse to one removal.
`BatchGetFaceAttributes`, `BatchGetVertexAttributes`,
`BatchGetVertexFaceAttributes`, `BatchSetFaceAttributes` and
`BatchSetVertexFaceAttributes` enforce the attribute kinds each member
supports, array lengths and same-type IDs.

## Destroy and errors

`Destroy` releases the mesh geometry and destroys the instance as
`Instance:Destroy` does for other classes; later calls on the retained
userdata read an empty mesh.
`Destroy` is repeated safely.
Exact Roblox error wording is not in the Creator Hub, so Rook's messages
(`Cannot mix normal and
UV IDs in one batch` and so on) are Inference unless listed as measured.
A vertex ID that can't be one raises the [measured text](../scripting/argument-casts.md#members-with-their-own-text).
Several methods return arrays or tuples whose `nil`-return paths in the
API reference are not documented; Rook raises on invalid IDs and returns
empty arrays or `nil` where the reference expects a miss (for example
`RaycastLocal`).

## Verification

Offline tests on 2026-12-19:

- `cargo test -p rook-dom editable_mesh`: 10 tests, ID stability,
  limits, fixed size, automatic and manual normals, closest point and
  raycast barycentrics, merging, partial batch writes, atomic batch
  removal, bones/FACS and DOM cleanup.
- `cargo test -p rook-lua-space editable_mesh`: 8 tests covering a triangle,
  splitting a quad, UV and normal edits, face removal, stable IDs,
  invalid references, every member's invalid input or denied operation,
  batch operations, skinning/FACS, fixed-size denials and isolation.
- `cargo test -p rook-engine editable_mesh`: 2 integration tests running
  scripts on a server and a client, with render changes verified empty and
  destroyed geometry removed from the DOM.

Still to check against Studio: the other error messages, automatic normal
smoothing weights, the `Triangulate` diagonal, `MergeVertices`, bone limit,
`FacsCorrectivePose` restrictions, `GetNormal`/`GetUV`/`GetColor` return
values for invalid IDs and all rendered or collision behavior.
`AssetService:CreateEditableMesh` and `CreateEditableMeshAsync` are
implemented locally in [AssetService](../content/asset-service.md);
a MeshPart built from one takes its size and collision from it.
