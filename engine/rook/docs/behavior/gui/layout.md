# GUI layout

Checked against Studio 0.743 on 2026-10-22.

[M8](../../roadmap/m8-gui.md) step 1. ScreenGui is in 600 archive files, Frame in 558. Measured in
Studio 0.742–0.743 on 2026-10-21, in a playtest client on Baseplate, a
1561 × 793 window, by reading `Absolute*` properties and
`PlayerGui:GetGuiObjectsAtPosition` (which lists objects top first).
The conformance cases `gui/layout`, `gui/ui_layouts` and
`gui/layout_timing` hold the decisive values; Rook passes all three.

Code: layout and drawing order in `rook-gui`; the script side in
`rook-lua` (`api/instance/access.rs` reads, `api/methods/gui/screen.rs`); the
GUI pass in `rook-render/src/renderer/gui.rs`.

## The screen

- **The top bar** is 58 pixels: `GuiService:GetGuiInset()` gives
  (0, 58) and (0, 0) on a client. A ScreenGui is the window less those 58
  pixels, starting below them (1561 × 735 at (0, 0) in GUI coordinates);
  with `IgnoreGuiInset` it's the whole window, at (0, −58). Inference:
  `ScreenInsets` DeviceSafeInsets and None have no inset on a desktop.
- **IgnoreGuiInset** is a view of `ScreenInsets`: setting it true sets
  DeviceSafeInsets, false CoreUISafeInsets, and it reads true for
  anything but CoreUISafeInsets. Files migrate it to `ScreenInsets`, and
  only that replicates. Rook lays GUI out in these coordinates and moves
  it below the top bar when drawing.
- A client lays out a ScreenGui in Workspace too, though nothing draws it:
  turning a frame in one tells of its `AbsoluteRotation` (measured, BE-101).
- A server has no top bar: its `ScreenPointToRay` and `ViewportPointToRay`
  agree (conformance `physics/queries`).
- On a client only the current camera's `ScreenPointToRay` takes off the
  inset; any other camera's equals its `ViewportPointToRay`. Every ray
  starts on its camera's near plane (measured, set `sweep-rules-camera`).
- **The mouse** in GUI coordinates: `Mouse.X`/`Y`, `Mouse.ViewSizeY` and
  mouse InputObjects' `Position` all exclude the inset;
  `UserInputService:GetMouseLocation()` alone includes it (the same
  point read (500, 350) and (500, 408)).
- **Top bar transparency**: the deprecated `PlayerGui:SetTopbarTransparency`
  still works on a client. It stores the number clamped to 0 to 1
  (`GetTopbarTransparency` is 0.5 at first, 1 after setting 5) and fires
  `TopbarTransparencyChangedSignal` with it; a string errors "Unable to
  cast string to float". Nothing is drawn from it yet. A server's
  `GetTopbarTransparency` errors that only a local script may call it
  (measured, BE-405).
- Rook draws no top bar yet ([CoreGui](../../roadmap/m8-gui.md)), so the strip
  shows the world.

## Layout

- **Position and size**: each `UDim`'s scale is of the parent's size (or,
  inside a UIPadding, of what's left inside it), plus its offset.
  `AnchorPoint` moves the object back by that share of its own size.
  Nothing is rounded: a third of 200 is 66.67. `UDim` offsets are
  integers, so `0.5` offsets read 0; NaN, infinities and offsets past
  an `i32` read -2147483648. Negative sizes stay negative.
- **NaN** (a script's `0/0` scale, a NaN UIScale) spreads to everything
  placed from it, children too, since 0 × NaN is NaN. An `AbsoluteSize`
  with a NaN in it reads (0, 0), an `AbsolutePosition` (0, -58), the
  screen's top left, inset or not; `AbsoluteRotation` and
  `AbsoluteContentSize` read NaN. A NaN-sized ScrollingFrame keeps its
  `CanvasPosition`, and its canvas reads 0 where it is NaN (Studio read
  a 13 × 13 `AbsoluteWindowSize` with a canvas 500 tall, which Rook
  doesn't follow). Setting a property to NaN again fires Changed, as does
  every layout of a NaN `AbsoluteContentSize`.
- **SizeConstraint** RelativeXX or RelativeYY scales both axes of `Size`
  by the parent's width or height; `Position` still uses both.
- **Folders** pass through: a Frame in a Folder is placed in the Folder's
  parent.
- **No GUI ancestor**: an object outside any GUI takes its size from its
  offsets alone and keeps the last place and turn it had in its parent,
  now from the origin: at (110, 70) in a parent at (40, 30) it reads
  (150, 100), and (110, 70) once out. It is (0, 0) and 0 if it never had a
  parent, and neither `Position` nor `Rotation` changes it. Its children
  are placed in it as usual (set `layout-detached`).
- **A ScreenGui outside the DataModel** that was never on a screen is
  800 × 600 at (0, 0), whatever its insets, with no parent or under a loose
  Folder, on client and server alike in a 797 × 661 window (measured, Studio
  0.751, set `members-screen-size`).
  One removed from `PlayerGui` keeps its last size.
  Studio puts a child of a removed one at (0, 58), which Rook leaves at
  (0, 0), and a ScreenGui in `StarterGui` or `ReplicatedStorage` isn't
  measured.
- **Rotation** turns an object about its center, whatever its
  `AnchorPoint`. Children turn with it: their center is turned about the
  parent's center, and `AbsolutePosition` is that center less half the
  size (a 10 × 10 child at the corner of a 100 × 50 frame turned 90°
  read (165, 75) from (100, 100)). `AbsoluteRotation` adds up.
- **Visible** off doesn't stop layout: hidden objects keep reading their
  place, and so does everything under a disabled ScreenGui.
- **UIScale** scales an object about its anchor point, with everything
  in it; under a ScreenGui it scales the ScreenGui's contents from its
  top left, not the ScreenGui's own `AbsoluteSize`. Rook uses the first
  UIScale.
- **UISizeConstraint** clamps the size between `MinSize` and `MaxSize`,
  before `AnchorPoint` moves the object. One with `MinSize` above
  `MaxSize` on either axis does nothing at all.
- **UIAspectRatioConstraint** (width / height = `AspectRatio`), after the
  size constraints: FitWithinMaxSize takes the largest size of that ratio
  inside the object's size, whatever `DominantAxis` says.
  ScaleWithParentSize keeps the dominant axis and fits the result inside
  the parent when it's bigger (ratio 4, Height, a 200 × 150 object in
  400 × 300: 400 × 100). One under a UIGridLayout holds its cells.
- **UIPadding**: left and right scale with the object's width, top and
  bottom with its height, both inside its border (a 0.25 left padding
  in a 120-wide frame with a 4-pixel Inset border is 28; checked in
  Studio 0.744) or [legacy style](styles.md#insets).
- **Borders inside**: an Inset border's width is taken off every side of
  the area an object's children and text are placed in, a Middle border's
  half, as a UIPadding's would be: a 4-pixel Inset border put a child at
  (10, 20) at (14, 24), half its size 96 × 46 in 200 × 100, wrapped text
  that had just fit no longer fit, and `AutomaticSize` grew around it.

### UI layouts

The first UIListLayout or UIGridLayout among an object's children places
its visible GUI children; a second one changes nothing. Children's
`Position` and `AnchorPoint` don't count. **Hidden children** keep the
place the layout last gave them. Children sort by `SortOrder`:
LayoutOrder, or Name by bytes (`Z` before `a`); ties keep child order.
`AbsoluteContentSize` is what was placed.

- **UIListLayout** (flex and `Wraps`: [modern UI objects](modern.md#flex)): items follow each other
  along `FillDirection`, `Padding` apart (its scale of the length that
  way); the run is aligned as a whole along it, each item on its own
  across it. Content is the run's length by the widest item.
- **UIGridLayout**: every child takes `CellSize`; as many cells fit along
  `FillDirection` as the area holds, `CellPadding` apart (at most
  `FillDirectionMaxCells` when it's set); lines follow across. The block
  of cells is aligned as a whole, and `StartCorner` mirrors the order
  inside it. `AbsoluteCellCount` is (columns, rows).
  A grid that has placed nothing reads 100, 100 as its `AbsoluteCellSize`
  (measured).

### AutomaticSize

An object grows on its `AutomaticSize` axes to hold its visible
children, never below `Size`, then its size constraints apply.
Children's offsets count from the padding, plus the right and bottom
padding; a child anchored at (1, 0) at x = 10 reaches only to 10.
Nested automatic sizes add up from the inside.

- **With a UI layout**, children sized by scale are sized against the room
  left in the parent past the object's `Position` on the axes it grows on,
  and against its own size on the others; the object grows to the
  layout's content (a child 1 wide in a list, 45 pixels into a 400 box:
  355). A list's `Padding` by scale is of the object's `Size` while it's
  measured (none below zero). Then it's laid out again at the size
  measured, children sized by scale sized there, and grows again to what
  that holds, its far padding aside: a 40 wide frame with two 50 wide
  children -0.25 apart is 90 wide, 0.1 apart 110.4. Measured with a
  parent that doesn't grow; inside one that does, Rook sizes them across a list against the object's `Size`
  instead (Approximation: Roblox's report menu rows, a label beside a part
  1 tall by scale, in frames that grow, are as tall as the label).
- A child whose size on a growing axis comes from the other axis
  (`SizeConstraint` RelativeYY growing on X, RelativeXX on Y) is measured
  against how far the other children reach that other way, each as far as
  its own children reach (even short of its size) or else its size.
  Studio's prompt GUI is 9 pixels wider than its parts because its label
  sits 9 pixels low.
- **Without one**, Studio's results for children sized by scale depend on
  earlier layouts (a 0.5-wide child with offset 30 gave a 50-wide parent).
  Rook sizes them against the object's `Size` (Approximation); children
  sized by offset, the usual case, are exact. A child sized by scale on
  an axis the object grows on reaches at least as far as its own content,
  measured as if it grew there too, from its offset (Inference: Roblox's
  help and report menus group rows in full-size children of frames that
  grow, and nothing overlaps there). Children that grow themselves on an
  axis they aren't scaled on may grow into the object's room, so wrapping
  lists in them don't break early.
- Text objects grow to their text too ([GUI text](text.md#automaticsize)).

### Custom sort and ApplyLayout

Written on 2026-12-18 from creator-docs UIGridStyleLayout and Rook's tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `uilayout_custom`).

`UIGridStyleLayout:SortOrder = Enum.SortOrder.Custom` orders every
concrete grid-style layout (UIListLayout, UIGridLayout, UITableLayout and
UIPageLayout) by the deprecated `SetCustomSortFunction(function?)`
callback.
The callback receives two visible GUI child instances (Folders
flattened) and returns true when the first comes before the second.
The rows below marked measured without a source come from Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/input-state`, probe `custom_sort`) too.
`SetCustomSortFunction` with nil or no argument always clears the function.
It raises `Empty sort function` only when a function was set and `SortOrder` is Custom, and the children keep their last order (measured).
With no function set, `ApplyLayout` raises `Empty sort function` under Custom (measured).
Setting a function under Custom sorts at once.
A callback that raises makes that call raise `Custom sort callback generated an error: <message>` (measured).
The children keep the last custom order, a child added meanwhile goes last, and `ApplyLayout` raises the same text (measured, `studio-queue-5/input/custom_sort_errors`).
With no earlier order Rook sorts by Name (Inference).
The children are merged in neighbouring runs from `GetChildren` order, asking
whether the later one goes first, which gives Studio's orders for callbacks
that are not consistent: always true reverses them, always false keeps them
(measured 2026-12-24, BE-283).
Under `Custom` the function is called again only when the layout gains a GUI child, one destroyed in the same step included (measured 2026-12-24, BE-283).
Switching `SortOrder` to `Custom`, and renaming, reordering, hiding, showing or removing a child, call nothing, and the children keep their last order.
Before the first sort Studio's order differs between runs, and Rook keeps child order.
The stored order is sorted before
layout in `rook-gui` (`layout/sorts.rs`), with the same arrangement code
as Name and LayoutOrder sorting.

`UIGridStyleLayout:ApplyLayout()` forces the layout's tree to lay out
now and fires Changed for the absolute bounds that moved, even if the
input is unchanged; this is what observes a sort callback whose captured
state changed.
Its callback runs synchronously during the call.
Calling
`SetCustomSortFunction` with a non-function, non-nil value raises
`Unable to cast <kind> to Function`; calling either method as a dotted function raises
`Expected ':' not '.' calling member function <name>`; calling
`ApplyLayout` on a non-layout raises `ApplyLayout is not a valid member
of Frame "Frame"`.
A destroyed layout's callback is dropped when the
instance is collected.

Code: `rook-gui`'s `layout/sorts.rs` (`CustomSortInput`,
`Gui::set_custom_order`, `Gui::relayout`) and `layout/list.rs`'s
`SortOrder.Custom` ranking; `rook-lua`'s
`api/methods/gui/layouts.rs` (methods, callback state, sorted-order
refresh) and `api/methods/gui.rs`; refresh hooks in `calls/frame.rs`,
`api/instance/access.rs`, `api/methods/gui/layout_nodes.rs`,
`api/methods/gui/screen.rs` and `api/globals.rs`.

Evidence, recorded 2026-12-18 for BE-283: before the change the probe
raised `UIGridLayout:SetCustomSortFunction is not implemented in Rook
yet` (`out/be283-before.log`).
After the change:

- `cargo test -p rook-engine tests::gui::grid_style_layout` passed 1
  test on two viewports (320x600 and 1920x1080): scaled cell bounds
  matched each viewport, the callback received GuiObject children,
  ApplyLayout re-sorted changed captured state synchronously and fired
  Changed, an idle frame did not call the callback, renaming and adding
  children re-sorted automatically, a hidden child kept its previous
  place, clearing restored child order, and TextBox focus stayed on the
  focused box.
- `cargo test -p rook-lua-interface tests::gui::layouts` passed 2 tests: valid
  calls and clearing, deterministic fallback on an always-true or
  erroring comparator, invalid argument/class/dotted errors, and both
  methods inherited by UIListLayout, UIGridLayout, UITableLayout and
  UIPageLayout.
- Strict Clippy (`cargo clippy -p rook-gui -p rook-lua -p rook-engine
  --lib -- -D warnings`) and rustfmt passed for the changed files.

Limits: behavior and error timing are from creator-docs and Rook's
tests, not Studio measurements; how many times Studio calls the
callback during one sort is not specified and Rook caches comparisons
then validates them; callback errors are swallowed to the Name-order
fallback (Inference).
Compare callback call order, error output and
ApplyLayout signal timing against Studio before claiming parity.

### When layout runs

- **Reading** an `Absolute*` property lays out at once: `AbsoluteSize`
  right after setting `Size` gives the new size.
- Otherwise the frame lays out **after RenderStepped**.
- **Changed** fires only for values that moved since the last layout:
  setting a size and setting it back between frames fires nothing; a
  read that moves a value fires it as a frame's layout would.

## Drawing

- **Order**: ScreenGuis by `DisplayOrder`, later ones on top on a tie.
  ZIndexBehavior Sibling sorts siblings by `ZIndex` (later on top on a
  tie), each drawn with all it holds over it; Global sorts every object in
  the ScreenGui by `ZIndex` alone, later in the tree on top on a tie. A
  ScreenGui made with `Instance.new` is Global.
- **ClipsDescendants** clips what an object holds to its rectangle,
  unless it or an ancestor is turned, which turns clipping off
  (creator-docs; a turned clipper's child was still found outside it).
- **Backgrounds** fill `BackgroundColor3` at `BackgroundTransparency`;
  the border is `BorderSizePixel` of `BorderColor3` outside the
  rectangle (`BorderMode` Outline), across its edge (Middle) or inside it
  (Inset). Inference: the border takes the background's transparency and
  doesn't overlap it, and UIScales thicken it.
- **Blending**: GUI blends over the finished screen's sRGB pixels
  (Inference, as Highlights measurably do): Rook draws GUI premultiplied
  into an 8-bit layer the tone pass lays over the frame.
- Text: [GUI text](text.md); SurfaceGui and BillboardGui:
  [world GUI](world.md); images: [GUI images](images.md); ScrollingFrame:
  [ScrollingFrame](scrolling.md); UICorner, UIStroke, UIGradient and
  CanvasGroup: [modern UI objects](modern.md).

## Layout node tree

Written on 2026-12-18 from creator-docs LayerCollector:GetLayoutNodeTree and
Rook's tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `layout_tree`).

Game scripts are denied it with `Internal Permission is required for this
feature.` (measured on a client; the server is Inference).
For Roblox's own scripts (Inference), `LayerCollector:GetLayoutNodeTree()`
(deprecated) returns a Dictionary.
Creator-docs declare no shape for it, so Rook returns its laid-out tree
rooted at the collector with its own keys (Inference):
`Instance`, `ClassName`, `Name`, `AbsolutePosition`, `AbsoluteSize`,
`AbsoluteRotation`, `Visible` (this node's own `Visible` or `Enabled` and
every ancestor's) and `Children`, an array of child nodes in child order
with Folders flattened as in layout.
Reading the method lays the
collector's tree out first (`Gui::sync_for`), so changed size, position,
visibility and content are reflected immediately; a collector with no
layout gives an empty Dictionary.
Calling the method on another class is
`GetLayoutNodeTree is not a valid member of Frame "Frame"`, and a dotted
call is `Expected ':' not '.' calling member function
GetLayoutNodeTree`.

Code: `rook-gui`'s `layout/nodes.rs` (`LayoutNode`) and `rook-lua`'s
`api/methods/gui/layout_nodes.rs`.

Evidence, recorded 2026-12-18 for BE-204: before the change it raised
`ScreenGui:GetLayoutNodeTree is not implemented in Rook yet`
(`out/be204-before.log`).
After the change,
`cargo test -p rook-engine tests::gui::layout_nodes` passed 2 tests:
bounds, inherited visibility through a Folder, re-layout after moving and
hiding on two viewport sizes (320x600 and 1920x1080), TextBox focus kept,
invalid calls rejected, and a server LayerCollector's own tree returned.
Strict Clippy passed for `rook-gui`, `rook-lua` and `rook-engine`.
Limit: the dictionary schema is Rook's own because the deprecated method's
Studio return shape is undocumented; compare its exact keys and values
with Studio before relying on compatibility.

### Nested scales and clipping

Checked against Rook's own tests, not Studio: 2026-12-20, BE-028.

- **UIScales multiply** down the tree: a ScrollingFrame in a frame scaled 2, itself scaled 1.5, is placed and clipped in 3 times its pixels.
  At a 400 x 400 window it is 100 x 85.5, with `AbsoluteSize` 300 x 256.5, `AbsoluteWindowSize` 264 x 220.5 and a 200 x 300 canvas reading `AbsoluteCanvasSize` 600 x 900; its children sit at 3 times their offsets and sizes.
- **Hit targets follow the clip**: a child scrolled past the window is not under the cursor even inside the frame's rectangle, and a child in the window is.
- **ScrollingFrames nest**: a 100 x 100 one at (50, 50) in a 200 x 100 one, scaled 2, clips what it holds to [50, 50, 188, 88], both windows.
  Either `CanvasPosition` moves the inner window, and the intersection is still the outer's. `ClipsDescendants` off on the inner leaves only the outer's window, and a turned outer turns clipping off entirely.
- **A scaled ScrollingFrame's thumb** is grabbed where it draws, and [`CanvasPosition` is in screen pixels](scrolling.md).

Code: `rook-gui`'s `layout/pass.rs` (`Placed`, `screen_point`, `local_point`), `layout/scrolling.rs`, `order.rs` (`inside`) and `input/hits.rs`; tests `nested_ui_scales_clip_a_scrolling_frame_at_two_viewports`, `nested_scrolling_frames_clip_to_both_windows` and `canvas_position_is_in_screen_pixels_under_a_ui_scale` in `rook-gui/src/tests/scrolling.rs`.

Evidence: `cargo test -p rook-gui tests::scrolling` passed 13 tests on 2026-12-20, at 400 x 400 and 800 x 600 windows.
It ran in a private copy of the checkout, sharing the target directory, because concurrent sessions' edits to `rook-lua` did not compile in the shared one; the same test code is in the shared checkout.
No defect was found in this focus.

Limits: these are Rook's model values, not Studio measurements.
The clip of a scaled ScrollingFrame and hit targets at other window sizes are Inference until compared in Studio.
Studio comparison stays open.
