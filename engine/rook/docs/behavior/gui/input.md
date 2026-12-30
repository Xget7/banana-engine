# GUI input

Checked against Studio 0.743 on 2026-10-22.

[M8](../../roadmap/m8-gui.md) step 5. Measured in Studio 0.743 on 2026-10-22 in a
playtest client on Baseplate (Deferred signals), with clicks, the wheel
and keys sent through the MCP's `user_mouse_input` and
`user_keyboard_input`, and every event logged by a client script. The
conformance cases `input/gui_buttons`, `input/gui_overlap`,
`input/gui_wheel`, `input/textbox` and `input/textbox_removal` hold the
decisive orders; Rook passes all five. `input/world_gui_overlap`, the
screen over a SurfaceGui, was recorded the same way in Studio 0.747 on
2026-11-13, and Rook passes it too.

Code: hit-testing in `rook-gui` (`input/hits.rs`, walking `order.rs`, the
draw order), the wheel and bar drags in `input/scrolling.rs`, tints and
hover images in `draw/objects/frame.rs` and `draw/objects/image.rs`, the caret in
`draw/objects/caret.rs`; the events in `rook-engine/src/bridges/input/`
(`gui.rs`, `textbox.rs`); TextBox focus in
`rook-lua-interface/src/api/methods/gui/textbox.rs`, lost to a move in
`rook-lua/src/runtime/threads/firing.rs` (`dispatch`).

## Coordinates

- The MCP's mouse points, mouse InputObjects' `Position` and
  `GetGuiObjectsAtPosition` are in GUI coordinates, below the top bar.
- The x and y that `MouseEnter`, `MouseLeave`, `MouseMoved`,
  `MouseButton1Down`/`Up` (and button 2's) and the wheel events pass
  include the top bar: a press at GUI (150, 67) passed (150, 125).

## What the cursor is over

- **Hit-testing** follows the drawing order ([layout](layout.md#drawing)),
  top first, as `GetGuiObjectsAtPosition` lists it. That uses the last
  frame's layout: a Frame parented just before isn't listed. An object is hit
  where it's drawn: inside its turned rectangle (a button turned 45° took
  a click inside its turned shape and not one inside its unturned
  corner), and only in the part its ancestors' `ClipsDescendants` leave.
- **Not hit**: objects in a disabled ScreenGui, under an ancestor with
  `Visible` off, or with `Interactable` off (no events at all, and
  `gameProcessedEvent` false).
- **Hover** reaches every object under the cursor, not just the top one:
  two stacked buttons both got `MouseEnter`, and a button under an
  `Active` Frame still did.
- **Defaults** of `Active`: true for TextButton, ImageButton and TextBox;
  false for Frame, TextLabel, ImageLabel, ScrollingFrame, ViewportFrame,
  VideoFrame and CanvasGroup.

## Buttons

- **Which button**: the topmost GuiButton under the cursor that is
  `Interactable` takes the press, whatever is over it (a Frame, `Active`
  or not, opaque or fully transparent, or a TextLabel) and whatever its
  own `Active`. A non-interactable button over another lets the lower one
  take it.
- **Press** fires, in order: `MouseButton1Down`, then `InputBegan`
  (MouseButton1, Begin) on each object under the cursor, top first, then
  `GuiState` Press, then UserInputService's `InputBegan`.
- **Release** over the pressed button: `MouseButton1Click`,
  `MouseButton1Up`, `Activated` (the InputObject and a click count:
  0, 1, 2 for quick repeats), `InputEnded`, `GuiState` Hover, then
  UserInputService's `InputEnded`.
- **Dragging off** a pressed button: `MouseLeave` and `GuiState` Idle;
  back on it, `MouseEnter` and Press again, and releasing there still
  clicks and activates. `Activated`'s click count goes up while
  activations come within about half a second of each other (0.465 s
  counted, 0.534 s didn't). Released over another button: that one fires
  `MouseButton1Up` only, the pressed one `InputEnded`; no Click or
  `Activated` anywhere. A button that was not pressed hears
  `MouseButton1Up` from such a release, never `MouseButton2Up` (measured
  2026-12-25, probe set `be036-causes`).
- **Button 2** does the same with `MouseButton2Down`, `Up` and `Click`,
  and its own Press state; it never fires `Activated`.
  A click released over the pressed button also fires `SecondaryActivated`
  with the InputObject, after `MouseButton2Click` and before
  `MouseButton2Up`, with `Active` off too (measured in Studio Play on
  2026-12-25).
- **A cancelled press** (`InputEvent::MouseCancel`, or a finger's `Cancel`, which the browser page sends for a cancelled pointer and for lost focus) releases the input without a click.
  It gives no `Click`, `Activated`, `TouchTap`, `TouchSwipe` or ClickDetector click, while `MouseButton1Up` and `InputEnded` still fire.
  Inference: Studio is not measured here.
- **GuiState** is Idle, Hover or Press on every GuiObject, Frames too
  (a Frame went Hover, Press, Hover, Idle under a click), and
  NonInteractable with `Interactable` off.
- **AutoButtonColor** never shows in `BackgroundColor3`: it's a tint
  applied when drawing. Hovered, the background is multiplied by 0.7;
  pressed, it's mixed 30% towards white (white stays white), in sRGB.
  Measured from `screen_capture` shots of buttons on a SurfaceGui,
  hovered and pressed through the world, read against a strip of known
  grays: white hovered read 179, (200, 100, 50) hovered (140, 70, 35)
  and pressed (216, 147, 110), gray 30 hovered 21 and pressed 98.
- **Mouse movement**: entering an object fires `MouseEnter`, `InputBegan`
  (MouseMovement, state Change) and `GuiState` Hover; leaving fires
  `MouseLeave`, `InputEnded` (MouseMovement) and Idle; moving over it
  fires `MouseMoved` and `InputChanged`.

`Mouse.TargetSurface` is the face of the target under the cursor, in the part's own axes, and `Right` when there is no target (measured in Studio 0.751 Play on blocks, probe `members-mouse`).
On slopes and curved surfaces Rook takes the face nearest the point hit (not measured).

## Virtual input

Measured with `UserInputService:CreateVirtualInput` in Studio
0.751.0.7511598 Play on 2026-12-24 (probe set `interface-input/input2`).
Real-mouse hover was not measured, so the pointer above keeps it.

- `SendMousePosition` fires `MouseEnter` and `MouseLeave` as a real mouse does
  (measured 2026-12-25, probe set `virtual-hover`).
- A GUI object that appears, moves or goes under a still virtual cursor hears
  nothing until the cursor moves (measured, `interface-input/pointer-clean`).
- Taking `MouseBehavior.LockCenter` and leaving it each report one `InputChanged`
  `MouseMovement` at the center with no `Delta`; a virtual delta while locked
  reports no second move, and `LockCurrentPosition` reports none (measured,
  `interface-input/pointer-clean` and `scripts-lock`).
- A button sent where the cursor is makes no movement, and a second press
  or release of a button raises
  `VirtualInput::SendMouseButton: duplicate button state.` (measured,
  `interface-input/devices`).
- A touch leaves `PreferredInput` as it was, and
  `GetMouseButtonsPressed` lists `MouseButton1` while it is down (measured,
  `interface-input/devices`).
- A button type that isn't one of the three raises
  `VirtualInput::SendMouseButton: unsupported button type.` (measured there).
- A button sent away from the cursor jumps there: nothing hears
  `InputChanged`, and the button's InputObject carries the way from the
  last virtual button (from the cursor, for the first) as its `Delta`.
- Nor do GUI objects: one a button jumps onto gets no `InputBegan` for
  the mouse's movement, and one a `UIDragDetector` drags gets none again
  while it follows the pointer (measured, BE-282).
- The hover stays as it was until the next `SendMousePosition`, which fires the
  `MouseEnter` and `MouseLeave` the jump left out, also at the same position.
  Only the pressed button changes `GuiState`: Press, then Hover on a release
  over it or Idle elsewhere (measured, `virtual-hover`).
- An object hidden under a still virtual cursor goes to `GuiState` Idle at once
  and hears `MouseLeave` on the next move off it (measured, `virtual-hover`).
- A release sent over no button fires the pressed button's
  `MouseButton1Click`, also after `SendMousePosition` took the cursor there
  (measured, `interface-input/input2`). It fires nothing when
  `SendMousePosition` had put the cursor over the button and then took it off
  while pressed, which fires `MouseLeave` (measured, `be036-causes`).
- A button hidden while pressed leaves the release unprocessed.
- A key's InputObject is at the mouse in window coordinates, the top bar
  included, unlike the mouse's own. Inference: a real keyboard does the
  same.

With a TextBox focused, `SendTextInput` fires `InputChanged` with a processed
`TextInput` object, and a single-line box takes a newline as a space.
`SendPointerAction` scrolls the wheel by `Wheel` plus `Pan.Y`, or by `Pinch`
alone, and `PointerAction` hears the pan 2.5 times as long. A Mouse fires
`WheelForward` or `WheelBackward` once for each unit of that amount, rounded
up, and `Idle` once every frame (measured, set `input-api-fire`; Rook stops at
1000 wheel events). A `Wheel`
or `Pinch` that is not a number is taken as zero, and a `Pan` that is not a
Vector2 is `Variant cast failed` (measured, BE-297).

## The world behind

- **gameProcessedEvent** is true for a mouse event when a button (even
  with `Active` off) or an `Active` object is under the cursor (an Active
  TextLabel, a fully transparent Active Frame), false over only inactive
  ones (a plain TextLabel or Frame).
- **ClickDetectors** behind an `Active` object (Frame, transparent or
  not, or a button) don't get the click; behind inactive ones they do.
  Their hover kept going while the cursor was over an Active Frame (no
  `MouseHoverLeave`). Nor did one start: with the cursor moved straight
  onto a button or an `Active` Frame, the part behind got no
  `MouseHoverEnter` (BE-408).
- A part that appears under a still cursor is hovered at once, but not one
  that appears in the frame the cursor moves off it (BE-408).
- **World GUI** behind the screen's GUI takes the mouse by the same
  rule: a SurfaceGui button under an inactive Frame or TextLabel, or a
  non-interactable button, got `InputBegan` after the screen object and
  took the click; under an `Active` Frame (transparent or not), an
  Active TextLabel or a button with `Active` off, it got nothing. Only a
  world GUI with its own `Active` on takes the mouse (SurfaceGui's
  default is on, BillboardGui's off); with it off, the click went to the
  ClickDetector behind.

## The wheel

- Over an object the wheel fires `MouseWheelForward` or `Backward` on
  it, with `InputChanged` (MouseWheel, `Position.Z` ±1); the first wheel
  step on a button came as `InputBegan` instead (Observed once).
- **ScrollingFrames** move 100 pixels per notch, eased: e^(−25 t) of the
  way is left after t seconds (97.7 of 100 pixels after 0.15 s). The
  wheel goes to the innermost ScrollingFrame under the cursor that can
  still move that way, then to its ancestors: an inner frame at its end
  passed the notch to the outer one, but one still easing towards its end
  took the next notch itself. A frame whose canvas is only wider scrolls
  sideways (its vertical bar doesn't show, though the horizontal bar
  leaves the window a little shorter than the canvas). With
  `ScrollingEnabled` off a frame takes no wheel.
- `gameProcessedEvent` for the wheel is true when it scrolled something
  or an `Active` object is under the cursor (false over a frame with
  `ScrollingEnabled` off).
- **Dragging a bar's thumb** moves the canvas by canvas ÷ window along
  the bar per pixel the mouse moves (16.04 for a 3,000 canvas in a 187
  window; 50 pixels down a 200 window over 1,000 moved it 250), and keeps
  going when the cursor leaves the bar. Clicking the track beside the
  thumb does nothing.

## TextBox

- **Focus** by clicking: with `ClearTextOnFocus` (the default) `Text`
  empties first, then `CursorPosition` becomes 1, then `Focused`, then
  UserInputService's `TextBoxFocused`. Without it the caret goes to the
  end (`CursorPosition` = length + 1) and `SelectionStart` is −1.
- **CaptureFocus** takes effect at once (`Text` empty and `IsFocused`
  true when it returns), with the same events. A box losing focus to it
  keeps its `CursorPosition` and fires `FocusLost(false, nil)` but no
  `TextBoxFocusReleased`. A new TextBox's `CursorPosition` is 1 and its
  `SelectionStart` −1.
- **Typing** comes from the platform's text input only: a key press of C
  typed nothing. Each character moves `CursorPosition` first, then
  changes `Text`. Backspace and Left edit and move the caret.
  Keyboard events still reach UserInputService, with
  `gameProcessedEvent` true.
- **Losing focus**: `CursorPosition` becomes −1, then `FocusLost`, then
  `TextBoxFocusReleased`. Enter passes (true, the Return InputObject),
  Escape (false, the Escape InputObject), clicking elsewhere (false, the
  MouseButton1 InputObject), `ReleaseFocus(true)` (true, nil) and
  `ReleaseFocus()` (false, nil). The text stays as typed. Enter's own
  `InputBegan` comes after, with `gameProcessedEvent` true; its
  `InputEnded`, with no box focused, false. Escape's `InputEnded` is
  still processed.
- **A virtual key takes focus back** (measured 2026-12-26 with
  `CreateVirtualInput`; a real keyboard is unmeasured). A box that
  `ReleaseFocus` left before any key reached it is focused again by the
  next `SendKey` press, whether or not a key was held, or release of a
  held key: `Focused` and `TextBoxFocused` fire first, `ClearTextOnFocus`
  applies, and the key is processed, so no bound action runs. That key
  has reached the box, so releasing focus again ends it. A box captured
  and released since is the one focused, and a box holding focus keeps
  it.
  Releasing a key that isn't held and has been sent before, a click
  that took the focus away and a destroyed box bring nothing back.
- **The first virtual release of a key never pressed** (measured
  2026-12-26) is delivered as a release of a held key: `InputEnded` with
  state `End`, the bound action's `End`, processed by a focused box, and
  focus taken back as above.
  It happens once for each key, whichever `VirtualInput` sends it, and a later press reuses its InputObject.
  A release of a key already sent and not held does nothing.
- **The legacy Mouse and virtual keys** (measured 2026-12-26): `Mouse.KeyDown` and `KeyUp` fire after bound actions run and before UserInputService's event.
  They do not fire for an event a binding sinks or a box takes.
  Each event is decided on its own: a handler returning `Pass` lets the Mouse hear it, and a release after unbinding fires `KeyUp`.
  Hardware keys are unmeasured; Rook fires their Mouse event after UserInputService's, bound or not.
- **Moving the box** loses focus at once: destroying it or an ancestor,
  unparenting it, or reparenting it or an ancestor anywhere, even to a
  sibling Frame in the same ScreenGui (measured 2026-10-30). Right after
  the change `GetFocusedTextBox()` is nil and `CursorPosition` −1, and
  the box fires what `ReleaseFocus()` fires: the `CursorPosition`
  change, `FocusLost(false, nil)` and `TextBoxFocusReleased`. Leaving the
  DataModel (destroyed, or `Parent` nil on it or an ancestor), that comes
  before its `AncestryChanged`; moving within it (to ReplicatedStorage,
  Workspace or another GUI object), after. Setting `Parent` to the parent
  it has changes nothing.
- **Hiding the box** keeps focus: `Visible` off on it or an ancestor,
  its ScreenGui's `Enabled` off, `Active`, `Interactable` or
  `TextEditable` off, or moving it off screen. Typed text still goes into
  a hidden focused box.
- **Tab** does nothing: the box stays focused. In a `MultiLine` box,
  Enter types a newline and keeps focus.
- **Ctrl shortcuts** (select all, copy, cut, paste) type nothing: the
  platform's text for Ctrl with a letter is a control character.
- **The caret** (measured 2026-11-16) is one pixel column of opaque mid
  gray (128, 128, 128) whatever `TextColor3` or the background, just right
  of its stop, as tall as the line: `TextSize`, half as big again for
  Legacy, whatever `LineHeight`. It blinks: shown 0.3 s, hidden 0.3 s,
  each turn ending on the first frame at or past 0.3 s (18 or 19 frames
  at 60 Hz, a 0.62 s blink). Moving the caret, by keys or by script, and
  typing don't restart it. Inference: it shows as the box gains focus.

## The cursor

- **Roblox's own cursors** are images in the install's
  `content/textures/Cursors/KeyboardMouse`: `ArrowFarCursor.png` is the
  arrow, `ArrowCursor.png` a pointing hand and `IBeamCursor.png` an
  I-beam. Each is 64 by 64 with its point at the center (Observed), so
  they are drawn centered, like a script's icon. The gray
  and black arrows directly in `textures/` are the 2009 client's.
- **Which one** (Observed live on 2026-10-22 by eye; Studio's
  `screen_capture` leaves the cursor out): Roblox's arrow, Roblox's hand
  over a GUI button, and a different hand over a ClickDetector the player
  can reach: within its `MaxActivationDistance` of the character's root
  part (creator-docs), or of the camera without a character. An I-beam
  over a TextBox is Inference (the install has one). `Mouse.Icon` or
  `UserInputService.MouseIcon` replaces them all, and `MouseIconEnabled`
  off hides the cursor.
- **`Mouse.Icon` sets `MouseIcon`** (Confirmed in Studio 0.747,
  conformance case `input/mouse_icon`): a script changing the Mouse's
  `Icon` or `IconContent` gives `UserInputService.MouseIcon` the same
  image, whose Changed fires before the Mouse's. Setting the icon the
  Mouse already has copies nothing, and setting `MouseIcon` leaves the
  Mouse's `Icon` as it was. Both read `""` until something sets them.
  The default camera's shift lock cursor is set through the Mouse, so
  `MouseIcon` reads `rbxasset://textures/MouseLockedCursor.png` while
  it's on. Which one the cursor shows after `MouseIcon` is cleared while
  the Mouse keeps one isn't known (captures leave the cursor out); Rook
  shows the Mouse's (Inference). The client also names DragDetector cursors
  (`Cursors/DragDetector/HoverCursor.png` and `ActivatedCursor.png`),
  which come with DragDetectors.
- **The ClickDetector hand** is in no data file of the install (Observed:
  `ArrowCursor.png` is the GUI button's hand). In a capture at 96 DPI
  with a 32-pixel system cursor it is the classic pointing hand (white,
  black outline, index finger up, thumb out to the left: Windows'
  "Link Select" in its Standard scheme, not the system's own, which
  here was Aero's), about 30 by 41 pixels with soft edges on every side.
  Fitting the capture shows a hand of 17 by 22 cells drawn 1.82 times
  bigger with its pixels blended (bilinear): rebuilt that way it
  differs from the capture by 9 levels of 255 on average, mostly where
  the capture's background shows through. Rook keeps those cells
  (`crates/rook-scene/src/cursor.rs`) and draws them the same way.
  That it points from the fingertip's top is Inference. How it looks on
  macOS isn't known: no capture of a Mac player over a ClickDetector
  was found.
- **Drawn into the frame**: Roblox hides the system's cursor over the
  window and draws its own into the frame. Every Roblox cursor shows in
  window captures that leave the system's cursor out (Observed), and a
  2020 DevForum report from macOS shows Roblox's cursor and the system's
  at once in screenshots where macOS failed to hide its own
  ("System mouse cursor shows up in screenshots on macOS Catalina"). So
  Rook draws the cursor over everything, GUI included, at the mouse, with
  the window's own hidden; outside the window the system's shows, and
  `rbxasset://SystemCursors` icons show the system's own cursor
  (Inference: the creator docs say their look depends on the platform).
  A drawn cursor trails the mouse by the frame's latency, about a frame
  more than the system's; that is Roblox's trade too. A 2026 DevForum
  report says Roblox's cursor nearly doubles in size in exclusive
  fullscreen ("Cursor in Roblox client doubles in size in
  F11/Fullscreen mode"); Rook draws it at its image's size.
- **`rbxasset://SystemCursors/<name>`** as an icon names one of the
  system's cursors: `Arrow`, `PointingHand`, `IBeam`, `OpenHand` and
  `ClosedHand` (Inference from the client's strings and scripts that use
  them).

## UI drag detectors

Measured 2026-12-24 in Studio with a virtual mouse (BE-282).
Studio's default chat window, at the top left, takes a press under it;
Rook draws none, so probes turn `Enum.CoreGuiType.Chat` off.

`UIDragDetector:GetReferencePosition()` returns the `Position` of the live
`ReferenceUIInstance` when it is set to a GuiObject, otherwise that of the
GuiObject holding the dragged one, otherwise that of the dragged one.
`UIDragDetector:GetReferenceRotation()` returns that same element's `Rotation`
(0 when absent).
`UIDragDetector:SetDragStyleFunction(function)` stores the scriptable drag
function, rejecting a missing or non-function argument with the standard
`Argument 1 missing or nil` or `Unable to cast <kind> to Function` errors.
A thread counts as nil and removes the function (measured only as accepted). `UIDragDetector:AddConstraintFunction(priority, function)`
stores the function with the integer priority and returns an
`RBXScriptConnection` whose `Connected` and `Disconnect()` work like other
signal connections (disconnecting removes the constraint, and destroying the
detector disconnects it); a missing or wrong priority/function reports
`Argument 1 missing or nil`, `Unable to cast <kind> to int`, `Argument 2 missing or nil` or `Unable to cast <kind> to Function`.
Calling any of them on another class is `<name> is not a valid member of Frame
"Frame"` and a dotted call is `Expected ':' not '.' calling member function
<name>`.

On a left press over a hit GuiObject with a direct enabled `UIDragDetector`
child, the client starts a drag: it resets the detector's `DragUDim2` to zero
and `DragRotation` to 0 and fires `DragStart`. The three events give the
pointer in the ScreenGui's own space, under the top bar's inset unless
`IgnoreGuiInset`. A move proposes the drag by `DragStyle`: `TranslatePlane`
follows the pointer, `TranslateLine` its projection on `DragAxis`, `Rotate`
turns by the angle around the object's center, and `Scriptable` calls the
function set by `SetDragStyleFunction` with the window pointer position.

Under the default `DragRelativity`, `Absolute`, what `TranslatePlane` and
`TranslateLine` propose, what the style function returns and what constraints
receive and return is the object's top left in its parent. Under `Relative`
they are the change since the drag started (unmeasured). Constraints run in
ascending priority order (ties in registration order), then the translation
limits apply when a max component is greater than its min, and the angle
limits when `MaxDragAngle > MinDragAngle`. `DragUDim2` is the translation,
in scale of the parent under `Scale` and `CustomScale`, and `Position` moves
from where the drag started by it; `CustomOffset` and `CustomScale` leave
the object still. Each move fires `DragContinue`; releasing fires `DragEnd`
alone. Clicks over a drag detector mark the input processed and release an
unfocused TextBox as a click elsewhere does.

Code: `rook-lua`'s `api/methods/gui/drag.rs` (methods, callbacks and drag
state), `calls/gui_drag.rs` (Runtime entry points),
`runtime/world.rs`/`api/signal.rs` (state and disconnect cleanup), and
`rook-engine`'s `bridges/input/gui.rs` (press/move/release routing).

Evidence, recorded 2026-12-19 for BE-282: before the change
`out/be282-before.log` showed `UIDragDetector:GetReferencePosition is not
implemented in Rook yet`, the same for `GetReferenceRotation`,
`AddConstraintFunction` and `SetDragStyleFunction`.
After the change:

- `cargo test --locked -p rook-lua-interface --lib tests::gui::drag_detectors` passed 1
  test: parent and ReferenceUIInstance position/rotation getters, constraint
  connections and disconnection/repeat disconnection, destroying the parent
  disconnecting a live connection, scriptable function registration, and
  missing/wrong-type/wrong-class/dotted errors.
- `cargo test --locked -p rook-engine tests::gui::drag_detectors` passed 1
  test on 320x600 and 1920x1080: a scriptable relative drag with two
  constraints ran in ascending priority order, fired start/continue/end with
  the window positions, moved the panel from (50,50) to (100,60) with
  AbsolutePosition/Changed hits, wrote DragUDim2 (0,50),(0,10) and
  DragRotation 0, compared reference getters, released TextBox focus on the
  click, re-focused and kept bounds/focus when hidden.
- `rustfmt --edition 2024 --check` on the changed files and `npm run check`
  passed.

Limits: behavior and error wording are from creator-docs and Rook's tests,
not Studio measurements; drag start/continue positions are window pixels
rather than a Studio comparison, constraint priority ascending follows the
UI guide (the method's parameter text says higher values take precedence);
the third/fourth return overrides (relativity and drag space), `BoundingUI`
clamping, automatic `DragUDim2`/`DragRotation` property changes during
scripted drags, touch/gamepad drag input, drag cursors and Studio's exact
clamping/rounding are not implemented or are Inference.
Concurrent edits in
`rook-dom` briefly broke shared crate builds during reruns.
Next tests: compare drag event positions, style/constraint call order and
override returns, bounding and limits, cursor changes and touch/gamepad
input against Studio 0.749+.
