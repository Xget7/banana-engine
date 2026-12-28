# Collision shapes

Checked against Studio 0.746 on 2026-11-06.

What parts collide and are queried as, and weigh, beyond their primitive
shapes ([M15](../../roadmap/m15-physics-completeness.md) step 1).

## Capsule parts

*Measured in Studio 0.751 (2026-12-24).* `Enum.PartType.Capsule` is 5, and a
`Part` with it behaves as a Block: any `Size`, the box's mass, rays and touches
on the flat faces of the box, and resting at half of `Size.Y`. How Studio draws
one is not measured, and Rook draws a block.

## MeshParts

A MeshPart works as a union does, from a `CSGPHS` blob saved in its
`PhysicalConfigData` or `PhysicsData`, and Studio never looks at the mesh
for it. Of 2,851 MeshParts in a sample of 34 files, 1,686 save one (versions
3, 6 and 7: 288, 551 and 847), 25 a block, 182 an empty value and 958 none.

*Measured in Studio 0.746 (2026-11-06), loading hand-made files:*

- The saved hulls are used as they are, whatever `CollisionFidelity` the file
  says and whether the mesh loads. Rays and collisions follow them.
- No blob, an empty one, a block or a `CSGK` pointer: the part is its box,
  weighs as its box, and `CollisionFidelity` reads Box. The saved token is
  ignored.
- `PhysicsData` alone works.
- `CollisionFidelity` reads what the blob says. Version 7's first byte: 0 Box,
  1 Hull, 2 Default, 3 PreciseConvexDecomposition; 4 fails to load. Earlier
  versions: one hull reads Hull, more read Default.
- *Mass.* Versions 6 and 7 save a volume, a center of mass and an inertia at
  unit density about that center (xx, xy, xz, yy, yz, zz). `GetMass` is the
  saved volume times the scale along each axis (`Size / InitialSize`) times
  the density; the center scales, and the inertia follows through second
  moments: a part saved at (3, 5, 7) reads (6, 37, 41) stretched twice along
  X. Versions 3 and 5 save none, and weigh what their hulls hold.
- *No `InitialSize`.* The hulls stretch from their own bounds to `Size`, and
  mass, center and inertia are the box's.

Unions follow the same mass rules, measured on hand-made files.

The hulls' bounds are `InitialSize` in every file sampled. The geometry,
scale and mass are `rook_physics::shape::saved`.

*Rook reads blobs itself.* Physics reads a part's blob from the DOM when it
needs the part's shape or mass, rather than being handed decoded shapes by
the engine, so a blob written at run time works and nothing rescans a place
for them.

## Meshes built while the game runs

A MeshPart made with `CreateMeshPartAsync` from an `EditableMesh` has no saved
collision. `Default` and `PreciseConvexDecomposition` break its mesh into
convex pieces.

*Measured in Studio 0.751 (2026-12-24), 153 rays against each mesh's own
triangles:*

- `PreciseConvexDecomposition` collides on the true surface for every flat
  faced mesh measured (five prisms, a plate with a hole, two separate boxes)
  and for a bowl and a torus of 192 triangles.
- Above that, curved meshes drift from their surface, by up to 0.12 stud on
  bowls and tori of 768 to 2,048 triangles.
- `Default` is approximate on curved meshes, off by up to 1.3 studs on a bowl
  and 0.15 on a torus.
- Open meshes become solid. `PreciseConvexDecomposition` caps an open box and
  an open bowl flat at the rim. `Default` caps the box and keeps a hollow in
  the bowl.

Under `Default` Rook halves a closed mesh that is not convex, as Studio does: each piece is cut at the middle of its own bounds, across its longest side, until it is convex or six cuts deep, and each last piece collides as its hull.
A face lying on a cut goes to the piece below it, also when its solid is in the piece above.
Measured 0.751: on 77 L prisms of many sizes and arm widths (set `lfill105`) Rook's rays come within 0.02 studs of Studio's on 72, and on the five prisms of `meshes-concave` every ray but the 3 on the long L.
On four of the other five and on the long L, Studio stops early, leaving a small fill in a larger piece, and no rule for that was found.
The fifth is 0.08 studs off.
The path is only for meshes built at run time, since a mesh from a file collides as the hulls saved in it.
The table gives VHACD before the halving, then the halving (release build, medians of 5 alternating runs on a loaded machine).
Times are in ms, the step ones per 1/60 s frame over the first second, and memory is the process's peak in MB.

| Mesh | Triangles | Hulls | Cut | 10 on a floor | 60 on a floor | 10 piled | 60 piled | 200 anchored, 20 blocks | Memory, 60 piled |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| bowl | 192 | 19, 56 | 421, 16 | 0.92, 0.71 | 5.83, 4.42 | 1.75, 4.20 | 13.8, 30.9 | 1.17, 1.60 | 29, 47 |
| bowl | 2,048 | 20, 60 | 534, 116 | 1.77, 2.47 | 9.06, 15.56 | 2.45, 5.62 | 15.7, 36.0 | 0.55, 2.23 | 30, 49 |
| bowl | 8,192 | 21, 60 | 621, 455 | 2.45, 1.69 | 14.8, 11.5 | 4.29, 9.67 | 31.4, 44.3 | 2.74, 1.39 | 37, 54 |
| torus | 192 | 11, 35 | 204, 12 | 0.12, 0.12 | 0.47, 0.58 | 0.56, 0.40 | 2.27, 3.25 | 0.21, 0.35 | 24, 32 |
| torus | 2,000 | 12, 30 | 311, 112 | 0.13, 0.13 | 0.56, 0.55 | 0.42, 0.17 | 1.64, 1.12 | 0.22, 0.35 | 28, 31 |
| torus | 8,000 | 12, 27 | 439, 533 | 0.12, 0.13 | 0.46, 0.71 | 0.39, 0.42 | 1.75, 2.12 | 0.31, 0.43 | 34, 37 |
| irregular | 192 | 16, 47 | 488, 20 | 1.00, 2.55 | 8.11, 17.07 | 0.99, 1.95 | 4.98, 10.17 | 0.70, 0.86 | 25, 31 |
| irregular | 2,000 | 16, 57 | 620, 115 | 1.12, 2.24 | 7.36, 16.52 | 1.46, 2.39 | 8.75, 15.04 | 0.60, 1.05 | 27, 34 |
| irregular | 8,000 | 15, 55 | 673, 382 | 1.34, 2.50 | 8.21, 16.97 | 2.99, 3.16 | 19.3, 20.7 | 1.39, 1.33 | 34, 38 |

Cutting is never more than 1.21 times dearer, but a step with bowls or irregular meshes often costs 1.7 to 4 times more, from about three times the hulls.
Leaves whose union is convex are already merged, which takes 64 leaves to 55 or more on a bowl, so fewer hulls would change which points are solid.
An open mesh, or one the cut leaves nothing of, is broken up by VHACD or cut into patches (below).

The limit is the cost of a physics step with moving parts. Milliseconds per
1/240 step for 10 bowls, release build, rough to within about two times:

| Pieces | On a floor | Resting on each other | VHACD, resting on each other |
| --- | --- | --- | --- |
| 16 | 0.21 | 1.2 | 0.63 |
| 32 | 0.33 | 4.0 | 0.86 |
| 64 | 0.45 | 10.6 | 1.2 |
| 128 | 0.69 | 9.6 | 0.58 |
| 784 | 4.2 | 24 | 1.9 |

`PreciseConvexDecomposition` follows a closed mesh's own surface, anchored or
not, and its inside is solid: rays on a bowl, a torus and an L read the true
surface, unchanged by `Anchored`, and `GetPartsInPart` finds a small part inside
the wall and none in the hollow (measured 0.751, set `precise-probe`). Rook cuts
such a mesh along its own faces into exact convex pieces when the cut stays
within 48 pieces.

Above 48 pieces Studio still keeps the exact surface and Rook does not: the cut
stops there and the mesh is broken up by VHACD. The limit counts pieces, never
time, so a server and a client build the same shape.

The limit against main, medians of 5 to 9 runs on a loaded machine: 20 moving
or 200 anchored copies of one mesh with 100 balls, dev build.

| Mesh | Pieces | Creation | Moving step | Anchored step |
| --- | --- | --- | --- | --- |
| torus, 96 triangles | 34 | under 10 ms (main 340) | 1.24x | 0.81x |
| torus, 192 triangles | 45 | under 20 ms (main 340) | 1.35x to 1.45x | 0.94x to 1.02x |
| torus, 7 by 12 sides | 46 | | 1.34x | 1.14x |
| torus, 7 by 13 sides | 47 | | 2.00x | 0.84x |
| `bowl192` | 48 | 13 ms (main 650) | 1.8x | 2.5x |
| L shape, 20 to 1,280 triangles | 2 | as main | as main | as main |
| torus, 2,000 triangles | over | as main | as main | as main |
| torus, 10,000 triangles | over | as main (600 ms) | | |

Rows of BE-024 that differ in both Studio sessions, by limit:

| Limit | `precise-probe` | `meshes-decomposition` |
| --- | --- | --- |
| main | 112 | 131 |
| 46 | 96 | 121 |
| 48 | 72 | 115 |
| 256 | 72 | 113 |
| none | 72 | 109 |

No limit both keeps every `precise-probe` row and holds moving steps within 1.5
times main, since a torus of 47 pieces already costs twice. Piece count predicts
step time poorly: tori of 53 to 66 pieces cost 1.23 to 1.47 times. At 256 a bowl
of 1,088 triangles costs 7 times when moving, and without a limit the pieces of
a 10,000 triangle torus took 25 s to merge.

Known differences:

- On curved `Default` meshes the halving comes closer to Studio than VHACD did on the tori and the 192 triangle bowl, and no closer by summed ray error on bowls of 768 and 2,048 triangles (sets `precise-probe`, `meshes-decomposition`).
- An exact cut has more pieces than VHACD made, which costs more in a step when
  such parts move and rest on each other (see the tables).
- Open meshes are not cut. With `PreciseConvexDecomposition` an open mesh that
  lies on its own hull, such as a single-sheet box or bowl, is that one hull, as
  in Studio.
- With `Default` such a sheet is halved by its triangles into 16 patches, and is one hull when a patch is flat, so an open box keeps its lid.
  Otherwise it is cut into 4 patches, one hull each, which gives an open bowl the hollow Studio gives it, an inverted pyramid over its four quarters.
  Approximation: the rule is fitted to those two shapes.
  VHACD took 240 to 640 ms on such a sheet.
- All 153 rays on the open bowl of set `meshes-decomposition` come within 0.007 studs of Studio 0.751 when cast on these hulls offline.
  On 315 more rays over three other bowls, a dish and a tiled open box, also cast offline, 123 differ from Studio by more than 0.015 studs, against 154 with 16 patches, and none got worse.
- A mesh or union against terrain voxels is left to Parry, which clips its
  contacts against the first four corners of a face only (see below).

Release runners, step time in ms, 30 alternating pairs on a loaded machine,
median and minimum: meshes built at run time, against batch 26 at cebc0bb3
without the exact cut. The ratio is the median of the pairs.

| Scene | without | with the exact cut | Ratio |
| --- | --- | --- | --- |
| 60 anchored `bowl192`, Precise | 3.60, 1.65 | 4.28, 3.16 | 1.74 |
| 60 anchored and 60 moving, both fidelities, six meshes | 7.78, 5.08 | 9.39, 5.93 | 1.20 |

## Faces with more than four corners

Studio rests every box on prisms of 6 to 32 sides, and slides one across them at
16 studs a second without leaving the face and at 60 with hops of up to 0.7 stud
(probe set `wide-faces`). Parry clips contacts against the first four corners of
a face only, so a box outside them was left with one contact point and sank,
about 0.15 to 0.25 stud a second.

Rook clips such a pair itself (`contacts/faces.rs`), from the whole of both
faces, and keeps up to four points of the result: the deepest, the farthest from
it, and the one on each side that widens the area most. A point keeps the ids of
the face corners and edges it came from, so it keeps its impulse from step to
step. It does so only when a face in contact has more than four corners, for a
box, cylinder or convex hull against another, pieces of meshes and unions
included. A cylinder gives its side line or its cap. Parry still picks the normal. Every other pair is Parry's own.

A standing R6 or R15 Humanoid rested at its height on these faces before, since
the floor is felt by rays (`humanoid/floor.rs`), which see the whole face, and
none of its colliding parts touches it.

## Unions

**Built 2026-10-14** (`rook_content::decode::mesh::union::physics`,
`rook_physics::shape::saved`). Before this a union
collided and was hit by rays, mouse clicks and ClickDetectors as its box,
so in two large places, buttons inside unions couldn't be clicked: they
sit in a doorway cut through a wall union, and the mouse ray hit the
wall's box. Rook now uses the geometry Studio saved for the union.

*Where the geometry is.* A union's collision geometry is a `CSGPHS` blob
saved in the union (and, in a union asset's `PartOperationAsset`, beside
its `MeshData`):

| Where | Large older place | Modern large place |
|---|---:|---:|
| `PhysicalConfigData` in the file (version 7 / 6) | 190 of 190 | 1,555 of 1,802 |
| `PhysicsData` in the file | 0 | 0 |
| `PhysicsData` in the union's asset | 0 (of the assets checked) | 0 (of the assets checked) |
| None: `PhysicalConfigData` saved empty | 0 | 247 |

Counted by decoding every union in both files. `PhysicsData` in the
archive is mostly `CSGK` (a pointer, no geometry; see
[meshes](../meshes/unions.md)).

*The format* (read from the files; Inference where it says so):

- `CSGPHS` and a 32-bit version.
- Version 0 followed by `BLOCK`: the union collides as its box. This is
  also the property's default in the API dump, so a file that doesn't
  save `PhysicalConfigData` reads as a block.
- Versions 3 and 5: convex hulls, one after another to the end of the
  blob. Version 6 first gives the union's volume, center of mass and
  inertia (10 floats); version 7 a geometry type byte before them. Each
  hull is a 40-byte header, the count of position floats, a 4 (Inference:
  a stride), the positions, the count of indices and the indices.
  Every hull is read: the 77 × 77-stud floor union of a large modern
  place is 39 hulls, not one 9.6-stud one.
- Version 8: a geometry type byte and a zero, then everything zstd
  packed: the hull, position and triangle counts, sizes, a bounding box,
  any hulls stored as in version 3, then Edgebreaker codes (C as one 0
  bit; S, L, R and E as a 1 and two bits) in 32-bit words read from the
  top bit, and the other hulls' positions in the order the codes make
  their vertices. Neither large place uses it.
- The hulls are in the same space as `MeshData`: their bounds are the
  union's `InitialSize`, centered on its origin (every union decoded in
  both files). So they are scaled by `Size / InitialSize` like the drawn
  geometry (`mesh_part_scale`).

*Checked in Studio 0.742* (2026-10-14, in a test folder of an open
Studio, by script):

- *Rays follow the collision geometry, by `CollisionFidelity`.* A
  12 × 12 × 1 plate with a 6-stud round hole cut through it
  (`SubtractAsync`): with Default and PreciseConvexDecomposition, rays
  through the hole's center and 0.1 stud inside its edge miss; with Hull
  and Box they hit the face, as they do through the plate's solid part
  under every fidelity. (The mouse and ClickDetectors use the same rays
  in Rook; Inference that Studio's do too.)
- *Studio derives `CollisionFidelity` from the saved geometry*, whatever
  the file says ([MeshParts](#meshparts)).
- *No hulls saved: a box.* The 2016 wall union without its
  `PhysicalConfigData` (as a file that doesn't save it) and a large modern place
  union with it saved empty both read `CollisionFidelity` Box in Studio,
  and every ray across them (8 × 8 per axis) hit their box, through the
  wall's doorway too. Studio doesn't rebuild hulls from the drawn
  geometry (three seconds after loading).

*The rules Rook follows:*

- A union in Workspace is the hulls saved in its `PhysicalConfigData`,
  or, when that is a block (its default), in its `PhysicsData` (older
  files; Inference, no file at hand saves hulls there).
- With no hulls, or a block, it is its box (observed). Rook doesn't fetch
  the union's asset for them: none of the assets checked saves any.
- The saved hulls are read before the place's scripts start, so their
  first queries already see them.
- Rays, shape casts, `GetPartsInPart`, `GetTouchingParts` and collisions
  all use the shape; Region3 and the `GetPartBounds*` queries keep
  testing the `Size` box, as for every part.
- A union or MeshPart that moves (in an unanchored assembly) with
  `CanCollide` off keeps its box (Approximation, for speed: it collides with nothing, but
  its hulls would still be tested against everything near it every step
  for Touched; a large modern place's 9 spinning rings and other spinning parts made
  a 5-second headless run 20% slower).
- Mass, center of mass and inertia are those saved with the hulls, as for
  [MeshParts](#meshparts).
- The client builds the same shapes (the mouse and ClickDetectors query
  the client's world); `PhysicalConfigData` replicates.
- `CollisionFidelity` reads what the blob says, as for
  [MeshParts](#meshparts).

*Checked on a large place* (`cargo xtask run-headless` with a probe script: for every
ClickDetector part, rays from 5 studs out along each axis toward it):
before, 49 of 261 ClickDetectors in a large modern place and 36 of 214 in a large older place were hidden from every direction by
a union's box; after, 16 and 20 are, none by a union and none a button (the rest are behind invisible blocker parts the places put there
on purpose, `RCBlocker`, or other plain parts). The 2016 wall union's
union (1 × 12 × 12.2 studs, 15 saved hulls) now lets rays through its
round doorway.

*Performance* (release builds, base = the build before this step, `cargo xtask run-headless
--seconds 5`, two runs each): a large older place (no moving unions) 17.1 / 17.2 s
against 17.4 / 17.7 s; a large modern place (86 moving unions, most of them not
colliding) 14.8 / 14.7 s against 15.6 / 15.8 s, the cost of its
colliding moving unions (stall doors, elevator railings) touching their
neighbors hull by hull.

*Where a big place's physics time goes* (2026-10-18, a 120k-part place
with spinning machinery, measured with throwaway timers): the server's
step is about 6 ms a frame, nearly all of it Rapier's own collision
detection (about 60% narrow phase, 30% broad phase; the solver is under
5%). Only 18 of its 181 bodies are awake: 8 rotors spinning at 11-28
rad/s, and bodies resting against them that never sleep (two of 101
parts crawl at 0.05 studs/s). Unions are half of it: with their hulls
replaced by boxes the step took 2.9 ms instead of 5.7, though only 13 of
its 726 union contact pairs were touching.
