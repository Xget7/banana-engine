# Surface slots

Checked on 20 December 2026 against pinned reflection 0.744.0.7441077, the local Creator Hub snapshot 2026-12-18T21:25:37Z, and the relay-coverage cycle 7 probe in the Harness (BE-115).
The Studio evidence is the captured probe output under `out/relay-coverage/cycle7/run1` and `run2` (`cases/probes/mesh.luau`, `studio/mesh.txt`), from Studio 0.751.0.7511598 Edit.
No Studio run was made here.

## Declaration

`MeshPart:GetSurfaceSlotsAsync()` takes no parameters and returns an Array (a group type), with the Yields tag and Security None (`engine/rook/crates/rook-reflection/data/members.json`, SHA-256 `27cc3751...`).
The Creator Hub snapshot has no page or section for it: `node scripts/roblox-docs/app.mjs ground MeshPart:GetSurfaceSlotsAsync` exits nonzero with status `unresolved` and no declarations.
`SurfaceAppearance.SurfaceSlot` is in the same reflection data as an Int32 property, ReadWrite, serialized, default `-1`; the snapshot's SurfaceAppearance page does not list it either.

## What a slot is

The installed Studio and player binaries (0.751.0.7511598 and 0.751.0.7511587) contain these strings, read from the files without running them:

- `MeshPart:GetSurfaceSlotsAsync is not yet enabled`
- `GetSurfaceSlotsAsync requires the MeshPart to be in a DataModel`
- `GetSurfaceSlotsAsync could not reach the mesh content provider`
- `GetSurfaceSlotsAsync failed to load the mesh asset `
- `GetSurfaceSlotsAsync: the MeshPart was destroyed while mesh asset  loaded`
- `GetSurfaceSlotsAsync: the MeshPart's MeshId changed away from  while it loaded`
- `[FLog::ModelTranscoder] Multi-SurfaceAppearance mesh: SurfaceSlot {} out of range for geometry {} (submesh count {}); ignoring this SurfaceAppearance.`

With the mesh format's versioned SUBMESH chunk, they show that a surface slot is a submesh of the MeshPart's mesh, that `SurfaceAppearance.SurfaceSlot` selects one, and that the method loads the mesh asset before answering.

## Measured availability

The cycle 7 probe creates a MeshPart with `Instance.new`, gives it a SurfaceAppearance, reads and writes `SurfaceSlot`, then calls `GetSurfaceSlotsAsync` with the SurfaceAppearance and again after destroying it.
Both Studio runs returned `MeshPart:GetSurfaceSlotsAsync is not yet enabled` both times, for a MeshPart that is not in a DataModel.
The feature check therefore runs before the hierarchy check, and the feature is off in the measured build.
A fast flag gates it, but its name is unresolved locally; the guide does not guess one.
The probe's control rows agree with Rook: `SurfaceSlot` starts at `-1`, keeps `-2`, `-1`, `0` and `2`, and `3.5` reads back as `3` (an Int32).

## What Rook does

The handler is in `crates/rook-lua-space/src/api/methods/physics/mesh_part.rs`.

1. Availability comes first, as measured: the feature is off, so every call raises `MeshPart:GetSurfaceSlotsAsync is not yet enabled`, whether the MeshPart is detached or parented, and whether it has mesh content or not.
2. The checks an enabled build makes are kept after it, for when a measurement finds the feature on.
   A MeshPart outside the DataModel raises `GetSurfaceSlotsAsync requires the MeshPart to be in a DataModel`.
   A MeshPart in the DataModel whose `MeshContent` names no mesh returns an empty array.
   One with mesh content, URI or object, raises `GetSurfaceSlotsAsync could not reach the mesh content provider`.

`SURFACE_SLOTS_FLAG` has no name: the measured state is off, and Rook reads the flag only once a measurement names it, rather than guessing one.
Rook never returns a made-up slot list or loads a mesh from the network.
Rook's mesh decoder skips the SUBMESH chunk, so it keeps no submeshes and has no slots to report even for a loaded mesh.
The empty array for an empty mesh, in the preserved path, is Inference: a mesh with no content has no submeshes.

## Tests

`crates/rook-lua-space/src/tests/mesh_part.rs` replays the exact cycle 7 probe, with the conformance runner's `log` as `print`, and expects Studio's eight captured rows.
It also calls the method on a parentless MeshPart, on MeshParts in Workspace with and without mesh content, and on a Part receiver, on the server and on a client; every MeshPart call gets the measured message.
It records that `SurfaceAppearance.SurfaceSlot` reads `-1`, accepts `2`, and does not change the result.
Before the handler, the tests failed with `MeshPart:GetSurfaceSlotsAsync is not implemented in Rook yet`; with the earlier hierarchy-first handler, the replay differed from Studio on its last two rows.
`cargo test --offline --locked -p rook-lua-space --lib tests::mesh_part -j 3` is 6 passed, 0 failed in the shared `engine/rook` target.
The full `rook-lua --lib` suite had 714 passed and one failure in `api::methods::core::test_service::assertions` (another session's uncommitted work), with no failure in `mesh_part`; the counts move with the shared checkout.

## Limits

- The Array's element type and the meaning of each element are unresolved.
- The gate's flag name is unresolved; Rook models the measured state instead of reading a flag.
- The enabled path's exact error strings and the empty result for an empty mesh are Inference, since the measured build never reached them.
- Rook cannot decode submeshes from a local mesh file, so a cached mesh is refused too.
- `SurfaceAppearance.SurfaceSlot` reads and writes as a plain Int32, but it does not affect drawing: Rook draws the first SurfaceAppearance child only (`rook-scene/src/look/materials.rs`).
