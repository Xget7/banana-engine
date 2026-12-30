# GUI objects at a position

Checked against Studio 0.743 on 2026-10-22 for `PlayerGui` (see [GUI input](input.md)); the `LayerCollector` root was made public in 0.743 and is Inference until measured.

`GetGuiObjectsAtPosition(x: int, y: int): Instances` is a member of `BasePlayerGui` (`PlayerGui`, `StarterGui`, `CoreGui`) and of `LayerCollector` (`ScreenGui`, `SurfaceGui`, `BillboardGui`, `PluginGui`), public there since 0.743.

- **Access**: `Security: None`, `Capabilities: UI`, thread safety Unsafe (creator-docs).
- **Coordinates**: GUI pixels below the top bar for the BasePlayerGuis ([coordinates](input.md#coordinates)), and window pixels, the top bar included, for a ScreenGui asked directly, whatever its insets (measured in Studio 0.751.0.7511598 on 2026-12-24, probe set `interface-input/input2`).
  On another LayerCollector they are that collector's own canvas coordinates.
- **As of the last layout**: an object hidden since is still listed (measured), while a ScreenGui disabled since is left out of a BasePlayerGui's list at once.
- **Root**: on a LayerCollector the search is that collector alone; on a BasePlayerGui it is every shown LayerCollector under it, through Folders.
  A disabled LayerCollector adds nothing to a BasePlayerGui's list, and asked directly it still lists the objects it had laid out (measured).
- **Isolated roots**: `ZIndex` orders objects only within one LayerCollector.
  Across them `DisplayOrder` decides, later ones on top on a tie, as it does when drawing. `PlayerGui`'s method does not reach CoreGui's, though drawing puts CoreGui over it.
- **Order**: top first, the reverse of drawing.
  Within a root it follows `ZIndexBehavior`: `Sibling` sorts siblings by `ZIndex`, each over what it holds; `Global` sorts everything by `ZIndex`, later in the tree on a tie.
- **Hit**: a point inside the object's turned rectangle and inside what its ancestors' `ClipsDescendants` leave.
  A hidden object or ancestor, or a point outside, is not listed.
- **Errors**: a missing argument is `Argument 1 missing or nil`; a wrong type is `Unable to cast string to int`.
  A GuiObject that is no LayerCollector has no such member.

Code: `rook-lua-interface/src/api/methods/gui/screen.rs` (the method), `rook-gui/src/input/hits.rs` (`objects_at_in`), `rook-gui/src/order.rs` (root order and stacks).

Evidence, recorded 2026-12-20 for BE-522: before, `LayerCollector.Method GetGuiObjectsAtPosition` was `unimplemented` in `out/be227-api.json`, and a ScreenGui call raised `ScreenGui:GetGuiObjectsAtPosition is not implemented in Rook yet`.
After:

- `cargo test --locked -p rook-lua-interface --lib gui::screen::tests` passed 3 tests: top-first order and ZIndex within a ScreenGui, DisplayOrder across ScreenGuis, hidden objects, points outside, a disabled ScreenGui, argument errors, a Frame without the member, and a client searching only the PlayerGui it called.
- `cargo test --locked -p rook-gui --lib` passed 101 tests, including `a_collector_lists_only_its_own_objects_top_first` and `a_collector_leaves_out_hidden_and_outside_objects`.

Limits: no Studio measurement of the order on a LayerCollector root other than a ScreenGui under PlayerGui; SurfaceGui, BillboardGui and PluginGui roots are Inference.
How int arguments round fractions is not pinned.
Whether CoreGui should ever join PlayerGui's list is Inference from the drawing split.
