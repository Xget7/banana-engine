# Faces, Axes and PhysicalProperties

Checked against Studio 0.747 on 2026-11-11.

Rook keeps these three as values with no Lua datatype of their own
(`Opaque` in `crates/rook-lua/src/types/opaque.rs`), one userdata type
per kind, so each acts as its Roblox datatype:

- `typeof` gives `Faces`, `Axes` or `PhysicalProperties`.
- `tostring` of Faces lists the faces set in the order Right, Top, Back,
  Left, Bottom, Front; of Axes, X, Y, Z (`Axes.new(Enum.NormalId.Top)`
  prints `Y`); joined by `, `, and empty when none are set.
  PhysicalProperties print their six numbers as `%.9g`.
  `Color3` prints as `%.6g`, and `Vector2`, `UDim2`, `Ray` and `CFrame` write non-finite components as `NAN` and `INF`, where `Color3` and `Vector3` keep lower case (Observed: Studio play sessions).
- A part's `CustomPhysicalProperties` reads nil until set (creator-docs
  BasePart.CustomPhysicalProperties), and setting it to nil unsets it
  (measured in Studio 0.748).
- Two with the same members compare equal.
- Faces reads `Top`, `Bottom`, `Left`, `Right`, `Back` and `Front` as booleans.
  Axes reads those and `X`, `Y` and `Z`, where each face answers for its axis.
  Writing one is refused: `X member of Axes is read-only and cannot be assigned to`.
- Both constructors read a string as nothing. `Faces.new` refuses an item of
  another enum with `Faces.new expects Enum.NormalId inputs` (measured in
  Studio 0.751, 2026-12-25).
- Reading a member they don't have is an error with the key quoted
  ([datatype errors](datatype-errors.md#members-a-datatype-doesnt-have)).

A write of a byte-backed `Color3` property keeps each channel as `value * 255` truncated to an integer, and a channel outside 0 to 255 carries into its neighbour (measured, `studio-queue-5/properties`, `color_outside_range`).
