# Solid modeling and GeometryService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-20.
Automated Rook tests run offline.

`GeometryService` is the service for geometric operations.
Rook implements
its offline site generator and keeps the solid-modeling operations as
explicit "not implemented in Rook yet" errors: Rook has no boolean mesh
kernel, and returning a copy, a box or an untouched input would be a fake
result rather than a union, intersection or subtraction.

## GenerateFragmentSites

`GeometryService:GenerateFragmentSites(part, options)` returns Voronoi
sites for `FragmentAsync`.
Creator Hub publishes a Luau implementation
described as nearly identical, and Rook follows it
(`rook-lua/src/api/methods/physics/geometry_service.rs`):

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

## Solid-modeling operations

`UnionAsync`, `IntersectAsync`, `SubtractAsync`, `SweepPartAsync`,
`FragmentAsync`, `SplitApartAsync` and `CalculateConstraintsToPreserve`
have no implementation.
Scripts get Rook's ordinary unimplemented-member
error and the call is counted. `CalculateConstraintsToPreserve` needs a
settled tolerance rule and destination surface geometry that Rook does not
have yet; the CSG operations need a real boolean mesh kernel.

Rook does decode existing union geometry from content assets
([unions](unions.md)), but that is a reader for saved CSG results, not an
operation that can combine new parts.
