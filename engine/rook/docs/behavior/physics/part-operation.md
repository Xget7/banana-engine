# PartOperation:SubstituteGeometry

Written 2026-12-20 from the local Creator Hub snapshot and Rook's reflection data.
A recorded Studio fixture in the harness `relay-coverage/cycle19` and `go-wasm` evidence observed that `SubstituteGeometry` changes the receiver's `Size` with the substituted geometry and that a string source raises `Unable to cast value to Object`.
Statements beyond that fixture are Inferences from the published description and data model.

## What the API says

`PartOperation:SubstituteGeometry(source: Instance): ()` substitutes the geometry of the receiver with the geometry of another `PartOperation`.
The reference lists Security None, thread safety Unsafe and capabilities Basic and CSG, so game scripts may call it.
It exists to reuse the result of a solid modeling operation while keeping the receiver's properties, attributes, tags and children, such as `Attachment`s, `Constraint`s, `ParticleEmitter`s, lights and decals.
The reference example repositions the substitute part to the receiver's `CFrame`, calls the method, then drops the constraints and attachments that `GeometryService:CalculateConstraintsToPreserve` says not to keep.
The parameter is documented as the `PartOperation` whose geometry substitutes the receiver's, though its reflected type is `Instance`.

## What Rook copies

Rook treats the geometry as the properties that hold the solid model's payload, including both the legacy and the newer shared-string storage:

| Property | Owner | What it holds |
| --- | --- | --- |
| `Content` | PartOperation | The union asset; `AssetId` is its legacy view |
| `MeshData`, `MeshData2` | PartOperation | The render geometry |
| `ChildData`, `ChildData2` | PartOperation | The parts the operation was made from |
| `PhysicalConfigData` | TriangleMeshPart | The saved collision geometry |
| `PhysicsData` | PartOperation | The older collision storage |
| `InitialSize` | PartOperation | The geometry's size, read by scripts as `MeshSize` |
| `Size` | BasePart | The substituted geometry's bounds size, observed to follow the source |
| `TriangleCount` | PartOperation | The polygon count scripts read |

`AssetId` is a view of `Content`, so copying `Content` copies what `AssetId` reads.
A property the source leaves at its default is copied as that default, which clears a value the receiver had: substitution replaces the whole geometry rather than merging it.
The copy goes through the engine's DOM write path, so it records the same property changes a file load would and fires their signals.

## What stays on the receiver

`CFrame`, `Color`, `Material`, `MaterialVariant`, `Transparency`, `Reflectance`, `Anchored`, `CanCollide`, `CollisionGroup`, `CustomPhysicalProperties`, `UsePartColor`, `SmoothingAngle`, `RenderFidelity`, `CollisionFidelity`, `FluidFidelity`, `Name`, `Parent`, attributes, tags and children stay as they were.
The receiver is the same instance after the call, and the source is unchanged.
The recorded Studio fixture substituted a 9 x 4 x 4 union into a 6 x 4 x 4 receiver and observed the receiver's `Size` change, so Rook copies `Size` from the source too.

## Permissions

The method is reachable by game scripts, but the properties it copies stay hidden behind `RobloxSecurity`.
Scripts can read `MeshSize` and `TriangleCount` and cannot read or write `MeshData`, `InitialSize`, `PhysicsData` or `ChildData`, before or after a substitution.
The implementation reads and writes those properties inside the engine; it does not widen the member table.

## Collision refresh

`PhysicalConfigData` and `PhysicsData` are structural properties for the physics sync, so a substitution that changes either rebuilds the collider and its mass.
The regression test puts a solid saved hull on the receiver and a two-hull shape with a gap on the source: a ray through the receiver's center hits it before the call and passes through the gap after it.
`InitialSize` alone is not in the physics sync's structural set (it resolves the `MeshPart` declaration), so a substitution that changed only `InitialSize` would not rebuild the collider.
When the saved collision changes too, the rebuild reads the final `InitialSize` and scales the new hulls by it.

## Errors

Rook validates the source before changing anything:

| Call | Result |
| --- | --- |
| `part:SubstituteGeometry(other)` | `Parameter 1 must be PartOperation in SubstituteGeometry.` |
| `part:SubstituteGeometry(nil)` | `Parameter 1 must be PartOperation in SubstituteGeometry.` |
| `part:SubstituteGeometry()` | `Argument 1 missing or nil` |
| `target:SubstituteGeometry(source)` with `source == target` | No-op, no error |
| `plainPart:SubstituteGeometry(target)` | `SubstituteGeometry is not a valid member of Part "Part"` |

Only the first message is Rook's own wording, following the `Parameter 1 must be BasePart in SetPartCollisionGroup.` pattern; the missing-argument and member-lookup messages come from the shared argument and member lookup paths.
An invalid source leaves the receiver's geometry unchanged.

## Evidence

`crates/rook-lua/src/tests/physics/part_operation.rs` covers:

- a valid cross-subclass call (`IntersectOperation` receiving from `UnionOperation`) that copies every property above, decodes the copied collision as two hulls, flips the ray from a hit to a miss, and keeps the receiver's `Name`, `Parent`, `Size`, `CFrame`, `Color` and child `Attachment`;
- an invalid `Part` source, an explicit `nil`, a missing argument and a `Part` receiver, each failing and leaving the receiver as it was;
- a self-substitution and two repeated substitutions, which stay stable;
- the hidden geometry staying unreadable and unwritable from the script before and after;
- the same substitution inside an isolated `WorldModel`, where its ray finds the model's parts and the Workspace ray does not.

## Limits

- No Studio session was available, so the exact set of properties Roblox copies and the exact error wording are Inferred from the reference, the API data and the data model.
- This method only copies geometry an operation already produced.
  It never computes a boolean. `GeometryService:UnionAsync`, `IntersectAsync` and `SubtractAsync` have offline polyhedral `Part` slices, and the older `BasePart:UnionAsync`, `BasePart:IntersectAsync` and `BasePart:SubtractAsync` reuse the same slice; `SweepPartAsync`, `FragmentAsync`, `SplitApartAsync` and `CalculateConstraintsToPreserve` remain unimplemented.
- `SolidMeshHolder`, `OffCentered`, `ComponentIndex`, `FormFactor` and the deprecated `ManifoldMesh_DEPRECATED` are not copied.
- Rook draws union geometry from the asset `Content` names, so a substitution that changes only in-file `MeshData` (including offline `UnionAsync` results) changes what physics and scripts see but not what the renderer draws.
- The recorded Studio fixture covered `UnionAsync` plus `SubstituteGeometry` for polyhedral `Part` inputs and the invalid string source; unmeasured property and error details stay Inferred.
- Older files that save collision only in `PhysicsData` copy that blob, but the physics sync does not watch `PartOperation.PhysicsData`, so their collider may not rebuild until another structural property changes.
