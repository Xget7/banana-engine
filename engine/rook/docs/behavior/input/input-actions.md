# Input objects and actions

Not yet checked against Studio: 2026-12-18, written from the local Creator Hub
declarations and Rook's engine tests.

## InputObject modifiers

[M19](../../roadmap/m19-input-and-platforms.md) step 4.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/paired`, probe `input_modifier_state`).
`InputObject:IsModifierKeyDown(modifierKey)` tells whether either key mapped to
`Enum.ModifierKey` was held at the input's own last event:

- `Shift`: `LeftShift` or `RightShift`.
- `Ctrl`: `LeftControl` or `RightControl`.
- `Alt`: `LeftAlt` or `RightAlt`.
- `Meta`: `LeftMeta`, `RightMeta`, `LeftSuper` or `RightSuper` (the Super
  keys are the Windows and Command keys; Inference for treating them as
  Meta).

A key's InputObject keeps the modifiers held when that key was last pressed, itself included, or last released, itself excluded (measured).
Later changes to other keys don't alter it (measured).
Each key has one InputObject, which every later press and release updates and passes again (measured).
A script that destroys it gets a new one at the next press (Inference).
Each mouse button has one InputObject too, which every later press and release updates and passes again.
It keeps the modifiers held at its last press or release (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/input-state`, probe `mouse_modifier`).
Touch and gamepad InputObjects answer with the modifiers held when the call runs (Inference).
Missing, non-ModifierKey and non-enum arguments fail with the usual
argument errors (`Argument 1 missing or nil`, `Unable to cast ... to
ModifierKey`).
On a server no keyboard modifiers are held, so the query is
false.

Code: `rook-lua-interface/src/api/methods/input/input_object.rs`.

## UserInputService devices, VR and virtual input

Dated 2026-12-18, from creator-docs UserInputService and Rook tests.
The server rows were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/member-rows-2`, probe `user_input`).

- Rook runs on desktops with no accelerometer, gyroscope or headset, so
  `AccelerometerEnabled`, `GyroscopeEnabled` and `VREnabled` are false.
  `GetDeviceAcceleration` and `GetDeviceGravity` return persistent zero
  InputObjects of type `Accelerometer`, and `GetDeviceRotation` returns a
  persistent zero `Gyro` InputObject with the identity CFrame; all are
  `UserInputState.Change` with `KeyCode.None`.
- On the server, connecting `DeviceAccelerationChanged`,
  `DeviceGravityChanged` or `DeviceRotationChanged` raises
  `<name> event can only be used from local scripts` (measured in Studio
  0.751 Play).
  Calling a getter again
  returns the same object (Inference: one sensor object per device, as
  gamepads keep theirs).
  On a server each raises `<Method> data can only be used from local
  scripts`, such as `GetDeviceGravity data can only be used from local
  scripts` (measured).
- `RecenterUserHeadCFrame` does nothing without a headset.
  `UserInputService:GetUserCFrame(type)` validates `Enum.UserCFrame` and
  returns the identity CFrame, matching `VRService:GetUserCFrame`;
  missing or non-UserCFrame arguments raise the usual argument errors.
- `CreateVirtualInput()` returns an object on both server and client.
  Rook registers an input target only on the client.
- Rook's `Enum.UserInputType` now also names `Accelerometer` and `Gyro`
  so sensor InputObjects print their Roblox names.

Code: `rook-lua-interface/src/api/methods/input/devices.rs`, `virtual_input.rs` and
`vr.rs`; the sensor objects and VirtualInput target map live in
`InputState` (`rook-lua/src/runtime/world.rs`).

## InputAction state and Fire

Dated 2026-12-18, from creator-docs InputAction and Rook tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/paired`, probe `input_action_state`).

- A new `InputAction` has `Type` Bool and `Enabled` true. `GetState()`
  returns the value for its current `Enum.InputActionType`: false for Bool,
  0 for Direction1D, `Vector2.zero` for Direction2D, `Vector2.new(-1, -1)` for
  ViewportPosition and `Vector3.zero` for Direction3D (measured).
- `InputAction:Fire(state)` (deprecated but callable) accepts a state
  matching the action's Type and raises the usual argument error for a
  missing or mismatched value.
  It updates the state and fires
  `StateChanged(value)`; a Bool false-to-true transition also fires
  `Pressed()` and true-to-false fires `Released()`, each before
  `StateChanged` (measured).
  Consecutive calls with the
  same state change nothing and fire nothing.
- An action with no `InputContext` above it ignores `Fire`, whatever the
  value's type, though a missing argument still raises (measured).
- Changing `Type` resets the state and fires `StateChanged` with the new
  Type's default, even when nothing was pressed (measured).
  No `Released` comes with it (Inference).
- Setting `Enabled` to false on a pressed action or on its context resets
  the state and fires `Released` and then `StateChanged` (measured).
  So do parenting any `InputBinding` to a pressed action, changing the `Type` of one it has, and moving the action out of its `InputContext` (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/input-state`, probe `action_order`).
  Removing or destroying a binding doesn't (measured).
- These signals fire before the property's own `Changed` (measured, same probe).
- `Fire` with a mismatched value inside an enabled context raises `Action:Fire() on InputActionType.Bool should be called with a bool state`, with the type's own names: `number` for Direction1D, `Vector2` for Direction2D and ViewportPosition, `Vector3` for Direction3D (same set, probe `direction_states`).
- The RobloxScriptSecurity state properties (`BoolState`,
  `Direction1DState`, `Direction2DState`, `Direction3DState`,
  `ViewportPositionState`) stay hidden from game scripts: reading one
  raises the usual unknown-member error.

Code: `rook-lua-interface/src/api/methods/input_actions.rs`, with the resets decided and
fired from `dispatch` in `runtime/threads/firing.rs`.

## InputBinding Fire

Dated 2026-12-18, from creator-docs InputBinding and Rook tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/paired`, probe `input_action_state`).

- A new `InputBinding` has `Type` Automatic. `InputBinding:Fire(state)`
  raises `InputBinding:Fire() can only be called when Type is Scriptable` on an
  Automatic binding, and does nothing when its parent isn't an `InputAction`
  (measured).
  A Scriptable binding applies its state to the parent
  action with the same deduplication and signals as `InputAction:Fire`.
  A mismatched value raises `InputBinding:Fire() on InputActionType.Bool should
  be called with a bool state`, with the same names per type as `InputAction:Fire` (measured).
- `Fire` is silently ignored while the parent action's `Enabled` is false
  or its first ancestor `InputContext` has `Enabled` false.
  Disabling a
  context resets the state of every descendant action.

Code: `InputBinding:Fire` in
`rook-lua-interface/src/api/methods/input_actions.rs`; InputContext resets live in
the same file.

## VRService touchpads, navigation and recentering

Dated 2026-12-18, from creator-docs VRService and Rook tests; no headset or
VR runtime was available to measure.

- Touchpad modes start as `VRTouchpadMode.VirtualThumbstick` for both
  `VRTouchpad.Left` and `VRTouchpad.Right` (measured 2026-12-22, harness probe `instance-services/vr_service`).
  `SetTouchpadMode(pad, mode)` stores the mode and fires
  `TouchpadModeChanged(pad, mode)` only when the mode changes;
  `GetTouchpadMode(pad)` reads it back.
  Both validate their enum
  arguments.
- `RequestNavigation(cframe, inputUserCFrame)` validates a CFrame then a
  UserCFrame and fires `NavigationRequested(cframe, inputUserCFrame)` with
  the same values (the declaration's order; the creator-docs sample swaps
  the arguments).
- `RecenterUserHeadCFrame` does nothing without a headset, like the
  UserInputService method.
- `GetUserCFrame` returns the identity CFrame and `GetUserCFrameEnabled`
  false for every UserCFrame, rejecting missing or non-UserCFrame values.

Code: `rook-lua-interface/src/api/methods/input/vr.rs`; the two touchpad modes are
kept in `InputState.vr_touchpad_modes`.

## VirtualInput

On 2026-12-20 two Studio 0.751.0.7511598 Play captures and two native
replays agreed on construction, `typeof` returning `Object` and five missing
argument failures on each side.
The harness evidence is in
`out/relay-coverage/world-batches/levels-play/pass8/argument-play`.
Valid sends and target restrictions below have only offline coverage.

- Rook has the seven send methods creator-docs list; `SendTouch` is newer than the pinned reflection.
- `ScreenInsets` sets where the positions of `SendMousePosition`, `SendMouseButton`, `SendPointerAction` and `SendTouch` are measured from, and defaults to `None`, the full screen (creator-docs, not measured).
  `CoreUISafeInsets` starts below the top bar, so an `AbsolutePosition` can be passed directly.
  `DeviceSafeInsets` equals the full screen, because Rook has no device cutouts.
  `TopbarSafeInsets` does too, because Rook's `GuiService.TopbarInset` is the whole top bar (Approximation).
  The limit of 1,000,000 pixels applies after the conversion.
  With a target, the three methods fail unless it is `None`; the wording of that error is Inference.
- Every send method checks the VirtualInput is still available on a client
  DataModel and a target (when one was given) still exists and is
  parented.
  Arguments are validated: vectors finite and within ±1,000,000
  pixels for positions, `UserInputType` restricted to MouseButton1-3 for
  buttons, and `isRepeatedKey` only allowed for
  Backspace/Delete/Left/Right/Up/Down.
  A repeated send begins and ends no input: a repeated press of a held key only edits the focused TextBox (measured, `studio-queue-5/input/virtual_keys`; the TextBox edit is Inference).
  Any other key raises `VirtualInput::SendKey: isRepeatedKey is only valid for text manipulation keys.` (measured).
- Main-viewport keys bound to core actions are refused: Escape, F9, F11, F12 and PrintScreen from the creator-docs reserved-input table (Inference), and `ButtonB`, `ButtonStart`, `DPadUp`, `Tab` and `F7` (measured, `studio-queue-5/input/virtual_keys`), `ButtonB` also (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/controller-dialog`, probe `button_input`).
- `SendKey` doesn't hold a `Controller`'s buttons, while UserInputService still hears the key (measured, same probe).
- On the server a send raises `VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.` (measured, same set).
- `SendKey` queues a key press or release; `SendTextInput` queues text for
  the focused TextBox; `SendMousePosition` queues a move; `SendMouseButton`
  queues a move to its position and a press or release, refusing a button
  already in that state (including earlier presses still queued);
  `SendMouseDelta` requires `LockCenter` or `LockCurrentPosition` and the
  main viewport, and is refused while a `Modal` button is shown or the emotes or inspect
  menu is open, but not while a TextBox has focus (measured,
  `members-lock-modal`; that the window cursor is freed with it is Inference); `SendPointerAction` reads `Wheel`, `Pan` and `Pinch`,
  returns without injecting when all are zero, whatever `ScreenInsets` is, and otherwise injects a
  wheel change and/or `UserInputService.PointerAction`.
- Queued events are drained at the start of the client's next frame
  through the same pipeline as window input, so UserInputService,
  ContextActionService, GUI, ClickDetectors and TextBoxes see them exactly
  as hardware input (ClickDetector events are then forwarded to the
  server).
  A target LayerCollector is validated and kept, but injection
  still goes through the main viewport pipeline (Approximation: Rook has
  no plugin windows; positions are not offset for a target window).
- `SendTouch(touchId, state, position)` puts a finger down, moves it or lifts it (creator-docs).
  One VirtualInput holds at most 32 fingers, and freeing it lifts them.
  The finger keeps one InputObject from `Begin` to `End`.
  The elements under it when it goes down get `InputBegan`, `InputChanged` and `InputEnded`, then UserInputService fires its own event followed by `TouchStarted`, `TouchMoved` or `TouchEnded`.
  A button it goes down on raises `MouseButton1Down` before its `InputBegan`.
  Lifting it over a button raises `MouseButton1Up`; over the button it went down on, `Activated` and `MouseButton1Click` follow (measured, `interface-input/touch-gestures`).
  A TextBox takes focus, and a ClickDetector is clicked when the finger lifts over it.
  The last input type and the preferred input become Touch.
  The error texts for a bad id, state, position or finger are Studio's, and a server gives them too.
  A finger that lifts within 0.2 seconds, no more than 4 pixels from where it went down, raises `TouchTap` on the elements under it and on UserInputService (measured with Studio 0.751.0.7511605 and `SendTouch`, `touchgesture103`).
  Inference: the event order, `Delta` and the processed flags; the harness probe `interface-chat/send_touch` covers them.
  A finger that moves onto an element gives it `InputBegan`, and `MouseButton1Up` alone if it lifts there.
  One finger makes three gestures, on the elements under it and on UserInputService (measured with Studio 0.751.0.7511598's emulated phone, `interface-input/touch-gestures`):
  `TouchTapInWorld` follows a tap's `TouchTap`, at the window position, top inset included;
  `InputEnded` for a finger lifted outside the GUI it went down on is not processed;
  A long press ends after `InputEnded` when its finger lifts, and takes the tap's place while `Activated` still fires.
  Its velocity is the movement since the position before the pan began, divided by the seconds since it began, and 0 when no time has passed (`touchgesture103`, exact on jumps and slow drags; Studio's readings on fast drags differ between sessions).
  Studio's emulated phone began a pan at 13 pixels and Rook begins it at 11 for the same input (`interface-input/touch-gestures`).
  One finger also raises `UserInputService.TouchDrag` while it moves, and `TouchSwipe` on the elements under it and on UserInputService when it lifts, after `TouchEnded` (measured with Studio 0.751.0.7511605 and `SendTouch` over a button).
  Both name one touch and a `SwipeDirection` from the dominant axis, and an 80 by 80 move is `Down`.
  A swipe that leaves the GUI it started on stays processed.
  Horizontal moves in four steps gave no `TouchDrag` at 12 pixels and one at 16.
  `TouchSwipe` needs a release velocity, as `TouchPan` gives it, above 220 pixels per second, whatever the distance (`touchgesture103`: none at 209 and below, one at 225 and above; the exact limit is Inference).
  Inference: the limit of more than 12 pixels, that `TouchDrag` fires once per finger, that a cancelled touch does not swipe, and every gesture outside a GUI.
  The rest of this item is measured with Studio 0.751.0.7511605 and `SendTouch` (`touchgesture103` and `twofinger643`).
  Fingers that are down together share one gesture of each kind, and the moves of one frame count once.
  `TouchPan` carries every finger's position and the total of their average movement, begins above 10 pixels of it, and ends when the last finger lifts.
  A finger that joins or lifts is one `Change` of the pan.
  Its velocity is how far the average position is from where it was before the pan began, per second since it began, and `TouchSwipe` takes its direction from it and always reports one touch.
  Two fingers raise `TouchPinch` once the distance between them has changed by more than 10 pixels, with the distance over the first one as the scale.
  They raise `TouchRotate` once the angle of the line from the second to the first has changed by more than 5 degrees, with that change in radians.
  The angle is not unwrapped, so a change across the back of the circle begins at once near a full turn, as Studio does.
  Inference: the velocity of the rotation is that of the pinch, over the shortest angle, because Studio's rows follow no rule we found.
  The events of one frame come in the order long press, pinch, pan, rotation.
  `TouchTap` is one event for the fingers that tapped, sent when the last finger lifts, and `TouchTapInWorld` takes the first of them.
  Studio sends two taps when both fingers go down and up within one frame, which Rook does not.
  `TouchLongPress` belongs to the finger that has been down longest, begins when it has been held 0.5 seconds and is within 4 pixels of where it went down, even after leaving, and sends `Change` on every later touch input.
  When that finger lifts, the next one takes the long press.
  An element hears `TouchPan`, `TouchPinch` and `TouchRotate` only while every finger is over it.
  An element's touch gesture events give window positions, and UserInputService's give positions below the top bar.
  Studio sometimes delivers `TouchDrag` after `TouchEnded`, which Rook does not.
  Not simulated: scrolling and dragging by touch, and `TouchEnabled`, which does not change.
- `SendTextInput` only reaches the focused TextBox because Rook has no
  experience text-input handler yet.

Code: `rook-lua-interface/src/api/methods/input/virtual_input.rs` and
`rook-lua/src/virtual_input.rs` (queued events); the engine drains them in
`rook-engine/src/bridges/input/events.rs`, handles fingers in
`bridges/input/touch.rs` and delivers ClickDetectors in
`session/host/client.rs`.

## HapticService

Dated 2026-12-18, from creator-docs HapticService and Rook tests; Rook has
no vibration output hardware.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/member-rows-2`, probe `haptics`).

- `IsVibrationSupported(inputType)` and
  `IsMotorSupported(inputType, vibrationMotor)` validate their enum
  arguments and return false on Rook's desktop hosts (Inference: no haptic
  device backend exists).
- `SetMotor(inputType, vibrationMotor, values...)` keeps whatever values it
  is given, without checking them, and `GetMotor` returns them again.
  A string is accepted, and so is no value at all (measured).
  Before any SetMotor, `GetMotor` returns no values (measured).
  Several values coming back in order is Inference from the documented tuple.
  Server and client DataModels
  store it separately.

Code: `rook-lua-interface/src/api/methods/input/haptic.rs`.

## HapticEffect

Dated 2026-12-20, from creator-docs HapticEffect and FloatCurveKey and Rook
tests; no haptic hardware.
Errors on a non-Custom effect were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (the `haptics` probe above).

- Rook has no haptic output backend: `Play` and `Stop` never vibrate and
  never touch a device. `Position` and `Radius` are stored properties only.
- `Instance.new("HapticEffect")` starts as `Type` UIClick with `Looped`
  false (the pinned API data's defaults); `Type`, `Looped`, `Position` and
  `Radius` are ordinary read-write properties.
- `WaveformData` is a RobloxSecurity property, so a game script sees it as
  not a valid member, like other members only Roblox reaches.
- `SetWaveformKeys(keys)` takes an array of FloatCurveKey values, keeps a
  copy sorted by `Time` (stable, duplicate times kept) and replaces the
  earlier array.
  A non-table argument is an argument error, then an effect whose `Type` is
  not Custom raises `Cannot modify non-custom haptic effect!` whatever the
  array holds (measured), and any other
  element fails with `Unable to cast value to FloatCurveKey`.
- `GetWaveformKeys()` returns a new array of new FloatCurveKey copies on
  each call, sorted by time; editing it changes nothing until it is passed
  back to `SetWaveformKeys`.
  It fails with `HapticEffect.Type is not
  Custom` for any other `Type`, and a Custom effect with no keys returns an
  empty array.
  Creator Hub documents it, but Rook's 0.744 member snapshot
  omits it, so the member table adds it.
- `Play` and `Stop` do nothing and `Ended` never fires: Studio on a machine
  whose `IsVibrationSupported` is false fired no `Ended` for `UIClick`,
  `UINotification` or a Custom waveform ending at 0.3, 1, 50, 300 or 2000
  (measured, set `input-api-fire`). What a machine with a haptic device does
  is not measured.

Code: `rook-lua-interface/src/api/methods/input/haptic.rs`.

## GamepadService virtual cursor

Dated 2026-12-18, from creator-docs GamepadService and Rook tests; no
cursor is drawn yet (GUI gamepad navigation is separate M19 work).

- `GamepadCursorEnabled` starts false and stays read-only to scripts
  (writing raises the lacking-capability error). `EnableGamepadCursor()`
  sets it true while a gamepad is connected and `DisableGamepadCursor()` sets it false, firing
  `GetPropertyChangedSignal` only on a change.
- `EnableGamepadCursor(guiObject?)` takes any Instance or nil without an
  error; a value that is not an Instance is `Unable to cast value to Object`
  (measured in Studio 0.751.0.7511598 Play on 2026-12-22, harness `out/relay-coverage/member-rows-2`,
  probe `gamepad_cursor`).
- With no gamepad connected `GamepadCursorEnabled` stays false after every
  Enable call, on the client and the server, also for a Frame on screen
  (measured in Studio 0.751.0.7511598 Play on 2026-12-22, harness
  `out/relay-coverage/gamepad-play`).
- With a gamepad connected Rook turns the cursor on, except for an Instance
  that is not a GuiObject under a BasePlayerGui/LayerCollector (Inference:
  no capture had a gamepad connected).
  Visibility, ScreenGui
  Enabled, scrolling clipping and on-screen checks are recorded as not
  implemented until the cursor has a renderer (Inference from the
  creator-docs behavior table).

Code: `rook-lua-interface/src/api/methods/input/gamepad_service.rs`.
