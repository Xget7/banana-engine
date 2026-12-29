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

Under `Default` Rook cuts a mesh as Studio does, with the convex decomposition John Ratcliff published and Bullet ships in its extras, at depth 6 and 5 percent and without joining hulls.
Rook has its own implementation (`shape/approximate.rs`), in single precision, since the rounding of a cut decides later cuts.

- A piece is a set of triangles, and starts as the whole mesh in its own coordinates.
- A piece six cuts deep, or whose hollow is at most 5 percent of the volume of the whole mesh's hull, collides as its hull.
- Any other piece is cut at the middle of its own bounds across its longest side, with x before y before z when sides are equal.
- The cut is not closed, so a piece is an open mesh, its bounds come from its own triangles only, and a solid that no triangle reaches is left empty.
- A corner on the cut goes to one side, which depends on the other two sides of the bounds: for a cut across x to the lower side when z is at most as long as y, across y to the lower side when x is longer than z, and across z to the lower side when x is at most as long as y.
- A piece without volume collides as a flat sheet.
- The corners of a hull are first moved to a grid of 10,216 steps over the piece's own bounds on each axis, rounded towards its center, as Bullet's `btConvexHullComputer` does.

The hollow of a piece is the sum over its triangles of a wedge between the triangle and the hull face that looks most the same way, within 45 degrees.
A triangle on a hull face, within 0.001, or at most 0.05 studs from it counts as nothing.
The published wedge has faces wound the wrong way and is measured from the mesh's origin, so moving a mesh from its origin or turning the corners of its triangles changes where Studio stops, and Rook repeats that.
The grid matters for the same reason: on a piece longer than about 10 studs a step is more than the 0.001 within which a triangle lies on a hull face, so a round convex sheet reads as hollow and is cut until its pieces are small.
Studio therefore cuts an open bowl 12 studs wide into four quarters, and leaves the lid on the same bowl at half the size.
An open mesh and one turned inside out follow the same rule.

Measured 0.751 (2026-12-29) by casting rays on Studio's part and on Rook's hulls offline, with a difference of more than 0.03 studs counted as off:

| Meshes | Off before | Off now |
| --- | --- | --- |
| 104 prisms the rule was found on | 14 | 0 |
| 144 L and plus prisms of a size sweep, used for the rule too | 14 | 0 |
| 65 copies of five L prisms, moved, or with other corner and triangle orders | 24 | 0 |
| `bowl192`, `torus192`, `torus768` and a frame, rays off | 23, 4, 8, 4 | 0, 0, 0, 0 |
| `bowl768`, rays off | 29 | 0 |
| 24 open bowls and cups that pointed to the grid, rays off of 2,880 | 88 | 2 |
| 60 random meshes not used for the rule, rays off of 7,200 | 266 | 46 |
| 48 open, inside out, tiny and huge meshes, rays off of 5,760 | 536 | 38 |

The path is only for meshes built at run time, since a mesh from a file collides as the hulls saved in it.
The table gives the halving Rook used before, then this rule (release build, the least of 5 to 63 runs on a loaded machine).

| Mesh | Triangles | Hulls | Cut, ms |
| --- | --- | --- | --- |
| `bowl192` | 192 | 56, 22 | 16.2, 3.4 |
| bowl | 2,048 | 60, 12 | 114, 32 |
| bowl | 8,192 | 60, 20 | 480, 215 |
| `torus192` | 192 | 35, 18 | 9.9, 2.3 |
| torus | 2,000 | 29, 16 | 119, 27 |
| torus | 8,000 | 26, 20 | 521, 174 |
| irregular | 192 | 63, 50 | 17.4, 6.7 |
| irregular | 2,000 | 62, 64 | 87, 38 |
| irregular | 8,000 | 64, 64 | 330, 85 |

Pieces whose union is convex are joined afterwards, which changes no solid point.
Step times were not measured again.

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

Above 48 pieces Rook cuts a closed mesh where a piece strays most from the surface, until every face is within 0.3 percent of the mesh's longest side or there are 200 pieces (`shape/close.rs`).
Open meshes, meshes of more than 4,096 triangles and meshes this cut cannot read are broken up by VHACD.
The limits count pieces, never time, so a server and a client build the same shape.

A body that is not anchored collides with fewer pieces.
When a mesh cut at run time under `PreciseConvexDecomposition` has more than 48 pieces, neighbouring pieces are joined, the pair that adds the least volume first, until 32 are left or no two touch.
The joined pieces are worked out once for each mesh, when the first such body is built, and follow a change of `Anchored`.
Collision saved in a file keeps its pieces, and a blob written at run time carries a mark that tells the two apart, in the unused fourth number of the first hull's translation.

Measured 0.751 (2026-12-29), worst ray error in studs on the set `meshes-decomposition`, 153 rays on an anchored part:

| Mesh | Studio | VHACD | Rook |
| --- | --- | --- | --- |
| `bowl768` | 0.09 | 1.31 | 0.12 |
| `bowl2048` | 0.12 | 1.74 | 0.16 |
| `torus768` | 0.08 | 0.18 | 0.06 |
| `torus2000` | 0.06 | 0.17 | 0.07 |

The farthest face centre from the surface of the joined pieces is 0.34 and 0.35 studs on those bowls and 0.05 and 0.09 on those tori.

Step time in ms per 1/60 s frame with 100 boxes, medians of 3 runs on a heavily loaded 12 core machine, optimized dev build, against VHACD:

| Scene | Bowl of 2,048 triangles | Torus of 2,000 triangles |
| --- | --- | --- |
| 20 moving, piled | 10.2 (VHACD 11.7) | 15.6 (VHACD 10.1) |
| 20 moving, apart | 2.4 (VHACD 1.8) | 3.3 (VHACD 3.9) |
| 200 anchored | 2.4 (VHACD 1.8) | 1.6 (VHACD 2.0) |

Without the joining, 20 piled bowls took 152 ms a frame against 14.

Cutting takes 1.0 s for the bowl of 2,048 triangles (VHACD 0.7) and 0.5 s for the torus of 2,000 (0.4).
Without the limit a bowl of 10,080 triangles took 4.1 s (0.9) and a torus of 10,000 took 2.3 s (0.6).
The first moving body of a mesh takes about 0.1 s more to join its pieces.

Known differences:

- On random `Default` meshes about one ray in 150 still differs, most of them on two star prisms, and the reason was not found: an exact integer hull gives the same rays.
- Studio counts vertices that no triangle uses in the first bounds of a `Default` mesh, and Rook leaves them out.
- Studio keeps the same surface on a part that moves, and Rook's moving part with more than 48 pieces does not.
- A mesh of more than 4,096 triangles keeps the looser surface of VHACD.
- With `PreciseConvexDecomposition` open meshes are not cut: an open mesh that
  lies on its own hull, such as a single-sheet box or bowl, is that one hull, as
  in Studio.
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
