# Datatype and library members

Measured in Studio 0.751 on 2026-12-25, in a server script.

## CFrame

- `ToEulerAngles(order)` and `toEulerAngles` answer the angles about X, Y and Z
  for any `RotationOrder`, XYZ when none is given. Only an EnumItem is read: a
  name, a number or nil is `Invalid value for enum 'RotationOrder'`, and an
  item of another enum is `Invalid type 'Axis' for enum 'RotationOrder'`.
- `AngleBetween` takes the cosine `(trace - 1) / 2` of the two rotations in
  double precision and clamps it, so two turns less than about 0.0003 apart can
  measure 0 and positions do not count.
- `fromRotationBetweenVectors` turns about `from:Cross(to)`. When the dot of the
  unit vectors is under `-1 + 1e-5` it turns half a turn about `side:Cross(from)`
  instead, where `side` is X if `from` leans no more along X than along Y, and Y
  otherwise. A zero vector gives a rotation of NaNs. Rook's rotations agree to
  about 1e-6, not to the last bit.

## Color3

`GetLuminance` is `0.2126 r + 0.7152 g + 0.0722 b` of the channels clamped to
0 to 1 (NaN as 0) and made linear: `c / 12.92` up to 0.04045, else
`((c + 0.055) / 1.055) ^ 2.4`. `GetContrastRatio` is
`(lighter + 0.05) / (darker + 0.05)`. `GetContrastingColor` answers the first
argument with the highest ratio, black or white when it has none. Rook's
luminance can differ from Studio's by a few units in the last place.

## Vectors and BrickColor

- `Vector3.max`, `Vector3.min` and the `Vector2` pair need one vector or more.
  A NaN is replaced by the next value and a NaN that comes last stays.
- `Vector3.fromNormalId` and `fromAxis` take an item, its number or its name.
- `BrickColor.palette(n)` reads 0 to 127, rounded, with `true` as 1 and NaN as 0,
  and refuses another with `palette index out of bounds (n)`.
- `BrickColor.New` and `Random` are not the same functions as `new` and `random`.

## buffer, utf8 and debug

- `readvectorf32x2` answers a vector with Z 0. The offset is cut to a whole
  number, and a write that does not fit writes nothing.
- `utf8.graphemes(s, i, j)` splits the whole string and yields the clusters that
  end at or after `i` and start at or before `j`. A negative position counts from
  the end, 0 is 1, and one before the start yields nothing. Malformed UTF-8 is
  split differently: Rook reads each malformed run as U+FFFD, and Studio takes
  as many bytes as the lead byte announces.
- `debug.getmemorycategory` is the script's name until `setmemorycategory`,
  which answers the name before. A new thread starts with its maker's
  category (measured for `coroutine.wrap`).
- `debug.dumpcodesize` answers only the command bar.

## coroutine.finally

The callbacks of a coroutine run once, last registered first, with `finished`
and its results, `error` and the message, or `cancelled` after
`coroutine.close` or `task.cancel`. They run on the thread that resumed or
closed it and may yield; one that fails stops the rest and makes `resume` or
`close` answer false. Any callback value is accepted. A dead coroutine refuses
one with `cannot register a finalizer on dead coroutine`.

A coroutine run through `coroutine.wrap` that registered a callback raises `cannot run finalizers from a wrapped coroutine` when it ends, over an error of its own, and the callback never runs (measured, set `be650-wrap`).

## Values and globals

- `CatalogSearchParams.CreatorId` is a whole number, cut toward 0.
- `DockWidgetPluginGuiInfo.new` checks each argument given, takes the dock
  state as an item or its number but not its name, and its values can only be
  printed or compared.
- `InstanceHandle.new` takes an Instance or nil. `Get` and `Wait` answer the
  instance at once, or nil from an empty handle, and
  `tostring` is the instance's name.
- An Instance or InstanceHandle set as an attribute reads back as a handle,
  and setting the same target again fires nothing (Confirmed: Studio set
  `attr-refs`). A destroyed or nil-parented target stays readable. A clone
  points references into the copied tree at the copies and keeps the others.
  On a client, a target it can't see gives an empty handle that resolves,
  with no `AttributeChanged`, when the target arrives.
- `stats()` is the Stats service. `PluginManager()` and `DebuggerManager()`
  refuse a game script for lacking the Plugin capability.
