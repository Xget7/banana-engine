# Pivots

Checked against Studio 0.751 on 2026-12-25.

Where `GetPivot` and `PivotTo` measure from: `rook_lua_space`'s
`api::methods::physics::models`.

- A part's pivot is its `CFrame` times its `PivotOffset`.
- A Model with a `PrimaryPart` pivots on that part's pivot, whatever its
  stored pivot is (measured: a model with `WorldPivot` set 50 studs up
  and a PrimaryPart 10 studs over pivoted at the part; `WorldPivot`
  still read the stored 50). Setting `WorldPivot` then changes neither.
- Without a PrimaryPart, a Model pivots on its stored pivot
  (`WorldPivotData`), else on the center of its box. `WorldPivot` reads the
  same value.
- `PivotTo` moves every part of the model rigidly so the pivot lands on
  the target. Without a PrimaryPart it stores the target, which stays when a
  part moves or is added.
- `TranslateBy` moves the parts and leaves a stored pivot where it was.
- `MoveTo` without a PrimaryPart measures from the pivot. It stores the
  target when a pivot was stored, and the target plus the shift when none
  was: a model whose box is at 14.5, 500 moved to 50, 700 reads its pivot at
  85.5, 900, and the next `MoveTo` measures from there (set `pivot-move`).
  An empty model stores nothing.
- An empty model's box is at its stored pivot, with size 0.
- Not yet: Studio sets the stored pivot to the PrimaryPart's pivot when
  `PrimaryPart` is cleared (measured: a cleared model's pivot was where
  its PrimaryPart had been moved to); Rook keeps the stored one.

## The box without a stored pivot

The box of a Model with no PrimaryPart and no stored pivot is turned to one
of its parts (sets `pivot-pick`, `pivot-pick2`, `batch19-box`):

- The part is the descendant whose world-axis box covers the largest area on
  X and Z. Height does not count. A tie goes to the first descendant.
- The first read of the pivot or the box picks the part. The pick is kept
  through size changes, moves and turns of parts, setting and clearing
  `PrimaryPart`, `TranslateBy`, and the model leaving and entering Workspace.
- Adding or removing any descendant drops the pick, and so does moving a part
  between folders inside the model. A clone picks again.
- The turn follows the picked part when it turns.

Not measured: a descendant added inside a part (Rook drops the pick), and
where `MoveTo` stores the pivot of an unpivoted model that it also raises out
of other parts.

## Deprecated primary part moves

`SetPrimaryPartCFrame` in Rook places each part at
`target * (primary:Inverse() * part.CFrame)` with both rotations cleaned.
It is not bit for bit Studio's: one move differs by up to 0.00003 studs and
1000 moves at 500 studs from the origin by up to 0.003 (set `batch19-pivots`).
Without the cleaning, and with the primary part set to the target itself,
1000 moves differ by up to 0.012, so neither is used.

## Stored rotations

Measured in Studio 0.751 on 2026-12-22, with every component bit for bit.

- `CFrame:Orthonormalize()` makes the right vector unit, then the up vector
  square to it, then the back vector square to both, so a mirrored rotation
  stays mirrored.
  A zero or parallel axis gives NaN.
- A part's `CFrame`, `PivotTo`, `BulkMoveTo` and a Bone's `Transform` keep a
  rotation whose axes are unit and square to within 1e-5, and
  orthonormalize any other.
  A part given one that can't be cleaned isn't
  turned.
- A joint's `C0` and `C1` do the same more strictly: a squared length off by
  4.8e-7 is kept and one off by 7.2e-7 cleaned; Rook takes 5e-7.
- A joint's `C0` and `C1` and a Bone's `Transform` hold NaN after a rotation that can't be cleaned, and keep the position.
  The part it places then has a NaN CFrame ([NaN values](physics/nan-and-infinite-values.md)).
- `tostring` of a CFrame writes a NaN number as `NAN`, while a Vector3 writes `nan` (measured, harness `out/relay-coverage/uncaptured-20261222-engine-rows`, probe `nan_joint_parts`).
  How it writes infinite, tiny and huge ones is not measured; the harness probe `out/relay-coverage/studio-queue-5/avatar`, `non_finite_text`, asks it.
- An Attachment's or Bone's `CFrame` takes the back vector from its right and
  up ones, whatever was given.
- A Bone's `TransformedWorldCFrame` follows its chain of Bones, each with its `Transform`, to the part.
  Under a MeshPart the position in the part is scaled by `Size / MeshSize` (measured on an R15 hand, set `avatars`, case `digits`).
- `PivotOffset`, `WorldPivot`, a Camera's `CFrame` and a CFrameValue keep what
  they're given.
- A Motor6D's `Transform` reads back as if stored as a unit quaternion, whatever was given: a shear of 2e-7 reads as a turn of half that, and a zero rotation as a half turn about Z.
  The quaternion is normalized before the matrix is built again, in single precision, which gives every measured digit of 28 general rotations (harness `out/relay-coverage/uncaptured-20261222-engine-rows`, probe `motor_transform_turns`).
- An AnimationConstraint's `Transform` reads back as if stored as a rotation vector, the axis times the angle (measured, the same probe).
- The `Transform` the Animator writes comes from the keyframe's packed quaternion ([animation](characters/animation.md#easing)).
- `CFrame * CFrame`, `Inverse`, `ToObjectSpace`, `ToWorldSpace`, `VectorToObjectSpace` and `PointToObjectSpace` turn a vector with fused multiply-add, X first and Z last, and add the position after it.
  `CFrame * Vector3`, `PointToWorldSpace` and `VectorToWorldSpace` round each product and each sum.
  Both rules give every bit of 25 general cases of each call (measured, Studio 0.751 on Apple silicon, set `batch19-math`).
- `PivotTo` places each part at `target * (pivot:Inverse() * part.CFrame)`, which gives every bit of 24 parts of 8 models (the same set).
  Turning a model 1000 times this way at 500 studs from the origin leaves it within 0.02 studs, where one world move `target * pivot:Inverse()` took it 2.1 studs away (set `batch19-pivots`).

## Model scale

Measured in Studio 0.748 on 2026-11-22, with the rest from creator-docs
`Model:ScaleTo`:

- `GetScale` reads the model's `Scale`, 1 until it's scaled.
- `ScaleTo` scales the model about its pivot by the new scale over the old:
  each part's size, `PivotOffset` and offset from the pivot, the offsets of
  Attachments and Bones, joints' `C0` and `C1`, WeldConstraints' offsets,
  and meshes' `Offset`. A file mesh's `Scale` scales, but a primitive
  mesh's (a Sphere SpecialMesh, a BlockMesh) doesn't, as it already scales
  with its part. A model inside moves its pivot and scales its own `Scale`
  (measured: a part of size 2, 4, 6 read 4, 8, 12 after `ScaleTo(2)`; a
  nested model's pivot at 10, 4, 0 went to 20, 8, 0 and its `Scale` to 2).
- Lengths, distances and speeds inside the model scale too: Rope and Rod
  `Length` and `Thickness`; Spring `FreeLength`, `Radius`, `MinLength` and
  `MaxLength`; Prismatic `UpperLimit` and `LowerLimit`; ParticleEmitter
  `Size`, `Speed` and `Acceleration`; Fire `Size`; Beam `Width0`, `Width1`
  and `CurveSize0`; Trail `MaxLength`; Texture `StudsPerTileU` and `V`;
  Sound `RollOffMinDistance` and `RollOffMaxDistance`; BillboardGui
  `StudsOffset` and `MaxDistance`; Humanoid `HipHeight`, `WalkSpeed` and
  `JumpHeight`. A Humanoid's `JumpPower` scales by the square root (50 read
  70.71 after `ScaleTo(2)`), so the height it reaches scales by the factor.
  A BillboardGui's `Size` and a Light's `Range` stay. Inference: a
  CylindricalConstraint's limits scale as a Prismatic's, a Beam's
  `CurveSize1` as its `CurveSize0`, and a ParticleEmitter's `Size`
  envelopes with its sizes.
- Zero and negative scales raise `Only positive non-zero scale values are
  allowed.`; NaN changes nothing. Inference: infinity is ignored like NaN.

## BulkMoveTo

`WorldRoot:BulkMoveTo` moves each part to its CFrame, as setting its
`CFrame` would. Its errors, measured in Studio 0.748 and checked in this
order:

- Something in the part list that isn't an Instance: `Unable to cast value
  to Object`.
- Lists of different lengths: `Length of part list (2) and length of CFrame
  list (1) do not match.`
- Something that isn't a part: `Can only call BulkMoveTo on BaseParts,
  partList[1] is a Folder.`
- Something that isn't a CFrame: `CFrame list must only contain CFrames,
  cframeList[1] is a Vector3.`
- An `eventMode` that isn't a `BulkMoveMode`: `Unable to cast string to
  BulkMoveMode`. Approximation: Rook signals the moves as any other move,
  whichever mode is given (listed in [stubs](../guide/stubs.md)).

## PVInstance editor-only properties and verification

Checked against the local Creator Hub snapshot on 2026-12-18
(reflection 0.744.0.7441077); automated tests are offline.

- `PVInstance.Origin` and `PVInstance.Pivot Offset` are editor-only
  properties not available to scripts.
  Rook doesn't expose them on
  members: reading or writing either on a Part, Model or MeshPart raises
  `<name> is not a valid member of <Class> "<full-name>"` (for example
  `Origin is not a valid member of Part "Part"` and
  `Pivot Offset is not a valid member of Model "Model"`), and nothing
  changes.
  The denial is kept intact for every PVInstance subclass.
- `PVInstance:GetPivot` and `PVInstance:PivotTo` are native methods shared
  by Part, Model, MeshPart and Workspace (`part.GetPivot == model.GetPivot`
  etc.) and are verified by `tests/pv_instance.rs`: moving a Model with a
  PrimaryPart in Workspace keeps each part's relative pose, moves its
  query colliders, respects both sides' collision groups and leaves the
  old location empty; a Model inside an isolated WorldModel moves only
  its own query world, and Workspace queries don't see it; collision
  group filtering on the WorldModel is independent of Workspace.
- `PivotTo` without an argument raises `Argument 1 missing or nil` and a
  non-CFrame raises `invalid argument #1 to 'PivotTo' (CFrame expected,
  got Vector3)`; an invalid call leaves the model unchanged.

Not measured: exact Studio error wording for these denied properties was
not re-run in Studio; the tests establish Rook's pinned member table.
