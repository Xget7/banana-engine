# Datatype rounding

Measured in Studio 0.751 on 2026-12-25, in a server script, on 40 random turns
and the edge values named here.

## Made from angles

- The sine and cosine of each angle are taken in double precision and rounded to
  single. The matrix is then multiplied out in single precision, in the order of
  the `RotationOrder`'s letters, with no fused step. `CFrame.Angles`,
  `fromOrientation` and `fromEulerAngles` in all six orders match bit for bit.
- `CFrame.new(x, y, z, qx, qy, qz, qw)` makes the quaternion unit before
  turning it into a matrix. A zero one, or one whose squares are too small for a
  normal float, gives NaN; one whose squares overflow gives no turn.

## Read back as angles

- Each order takes its middle angle with `asin` and the other two with `atan2`,
  in double precision, rounded to single.
- With the sine of the middle angle past `1 - 5e-7`, the middle angle is a
  quarter turn, the last angle of the order is 0 and the first holds the whole
  turn about the pole. A sine of `0.99999958` locks and `0.99999952` does not.
- `ToAxisAngle` comes from the matrix: the angle from the trace, the axis from
  the differences across the diagonal, or from the largest diagonal element at a
  half turn. No turn gives the X axis and 0.
- Left different: 38 to 40 of 40 turns match bit for bit in each order, except
  the last angle of ZXY in 34. The rest are one unit in the last place.

## Vectors and lookAlong

- `Vector3.Unit` multiplies by one over the length. A squared length too small
  for a normal float counts as 0.
- `Vector3:Angle` is `atan2` of the cross product's length and the dot product,
  of the vectors as given, so a zero vector gives 0.
- `CFrame.lookAlong` uses the direction as given: it does not add it to the
  position and subtract it again.
- `CFrame:Lerp` moves the position as `a + (b - a) * t`.

## A part's Orientation and Rotation

- The degrees are `radians * 180 / pi` in single precision. A script reads a
  part's rounded to three decimals, also in single precision, and -180 reads as
  180. An
  attachment's are not rounded, and neither is `CFrame:ToOrientation`.
- Writing back the value just read therefore changes the CFrame, by up to about
  0.0001 in a component.

## Not matched

- The rotation of `CFrame:Lerp`.
- `CFrame.fromRotationBetweenVectors`.
- `Vector3:Angle` in some random pairs, by one unit in the last place, and
  between opposite vectors, where Studio gives `3.1415925`.
- `lookAlong` with a direction whose squared length overflows, where Studio gives
  NaN.

A NaN prints as `nan` through `string.format`, whatever its sign bit, and a
`utf8.graphemes` cluster of broken bytes ends with the byte that breaks the
sequence, when a lead byte started one (probe set `runtime-graphemes`).
`CFrame.lookAt` and `lookAlong` along a direction too long to normalize give NaN
right and up vectors (probe set `datatype-rounding-edges`).

