# Mouse events of handle adornments

Measured in Studio 0.751 with virtual input (BE-408), 2026-12-24.
A real mouse and a touch were not measured.

## Who hears

- HandleAdornments, Handles and ArcHandles under PlayerGui, also inside a
  Folder or a disabled ScreenGui. One under Workspace hears nothing.
- The hit test reads the adornment's own shape. Parts in front, the Adornee
  included, block nothing, with `AlwaysOnTop` or without it, and so does
  `Transparency` 1.
- Every adornment under the cursor hears, whatever its depth, `ZIndex` or
  `AlwaysOnTop`, the one parented last first.
- The ClickDetector of a part under the cursor keeps working at the same time.
- A button or an `Active` object under the cursor takes the mouse: no
  adornment event fires, and what was hovered stays hovered until the cursor
  moves clear of it. An inactive Frame changes nothing.

## When

- Hover follows mouse moves only. An adornment that appears under a still
  cursor, or a camera that turns away from one, fires nothing until the next
  move, also a move to the same position.
- A press or release does not move the hover.
- `MouseButton1Down` and `MouseButton1Up` go to what is under the cursor, so a
  release over a HandleAdornment fires `Up` without a press on it.
- A hidden, destroyed or removed adornment gets no `MouseLeave`.
- HandleAdornment events have no arguments and leave the input unprocessed.

## Shapes

- Box, Sphere, Cone and Cylinder are their drawn solids, the cylinder with its
  `InnerRadius` hole and `Angle` sector, from +X toward +Y.
- A LineHandleAdornment is heard within half its `Thickness` in pixels of the
  line, at any distance. A WireframeHandleAdornment is heard on its lines only,
  whatever its `Thickness`.
- An ImageHandleAdornment is its whole quad from the front, also with no image
  or on a transparent pixel. From behind it hears nothing.
- A PyramidHandleAdornment is heard within `Size` / 2 of its `CFrame`, on the
  side of negative local X only, whatever its `Height`.
- An adornment on a Model is placed at the model's pivot.

## Handles and ArcHandles

- Each event passes the face or the axis. A press on a grip is processed.
- Handles pass `MouseButton1Up` to the pressed face wherever it is released,
  and fire `MouseDrag(face, distance)` on each move while held, before
  `MouseLeave`: studs along the face's axis since the press.
- A grip ball was heard within about 12 pixels, 20 studs away.
  Inference: it grows with distance as the drawn grip does.
- The arcs of ArcHandles hear nothing, only their balls.
- Not measured: `ArcHandles.MouseDrag`, which did not fire in two drags, the
  `Movement` arrows' width, and two grips over one another.
