# Input objects and actions

Not yet checked against Studio: 2026-12-18, written from the local Creator Hub
declarations and Rook's engine tests.

## InputObject modifiers

[M19](../../roadmap/m19-input-and-platforms.md) step 4.
`InputObject:IsModifierKeyDown(modifierKey)` returns true while either key
mapped to `Enum.ModifierKey` is held (creator-docs InputObject and
ModifierKey):

- `Shift`: `LeftShift` or `RightShift`.
- `Ctrl`: `LeftControl` or `RightControl`.
- `Alt`: `LeftAlt` or `RightAlt`.
- `Meta`: `LeftMeta`, `RightMeta`, `LeftSuper` or `RightSuper` (the Super
  keys are the Windows and Command keys; Inference for treating them as
  Meta).

The key must be held when the call runs: releasing it makes the next call
false.
Missing, non-ModifierKey and non-enum arguments fail with the usual
argument errors (`Argument 1 missing or nil`, `Unable to cast ... to
ModifierKey`).
On a server no keyboard modifiers are held, so the query is
false.

Code: `rook-lua/src/api/methods/input/input_object.rs`.

## UserInputService devices, VR and virtual input

Dated 2026-12-18, from creator-docs UserInputService and Rook tests; not
measured in Studio.

- Rook runs on desktops with no accelerometer, gyroscope or headset, so
  `AccelerometerEnabled`, `GyroscopeEnabled` and `VREnabled` are false.
  `GetDeviceAcceleration` and `GetDeviceGravity` return persistent zero
  InputObjects of type `Accelerometer`, and `GetDeviceRotation` returns a
  persistent zero `Gyro` InputObject with the identity CFrame; all are
  `UserInputState.Change` with `KeyCode.None`.
  Calling a getter again
  returns the same object (Inference: one sensor object per device, as
  gamepads keep theirs).
- `RecenterUserHeadCFrame` does nothing without a headset.
  `UserInputService:GetUserCFrame(type)` validates `Enum.UserCFrame` and
  returns the identity CFrame, matching `VRService:GetUserCFrame`;
  missing or non-UserCFrame arguments raise the usual argument errors.
- `CreateVirtualInput(target?)` makes a `VirtualInput` object on a client
  (`Class.Name` VirtualInput; the main viewport when target is nil or left
  out).
  A target must be an existing LayerCollector parented in the
  DataModel; otherwise it raises a runtime error, as does calling the
  method on a server DataModel. `VirtualInput`'s send methods are separate
  input work.
- Rook's `Enum.UserInputType` now also names `Accelerometer` and `Gyro`
  so sensor InputObjects print their Roblox names.

Code: `rook-lua/src/api/methods/input/devices.rs`, `virtual_input.rs` and
`vr.rs`; the sensor objects and VirtualInput target map live in
`InputState` (`rook-lua/src/runtime/world.rs`).

## InputAction state and Fire

Dated 2026-12-18, from creator-docs InputAction and Rook tests; not measured
in Studio.

- A new `InputAction` has `Type` Bool and `Enabled` true. `GetState()`
  returns the value for its current `Enum.InputActionType`: false for Bool,
  0 for Direction1D, `Vector2.zero` for Direction2D and ViewportPosition,
  `Vector3.zero` for Direction3D.
- `InputAction:Fire(state)` (deprecated but callable) accepts a state
  matching the action's Type and raises the usual argument error for a
  missing or mismatched value.
  It updates the state and fires
  `StateChanged(value)`; a Bool false-to-true transition also fires
  `Pressed()` and true-to-false fires `Released()` (StateChanged first,
  Inference: creator-docs do not give an order).
  Consecutive calls with the
  same state change nothing and fire nothing.
- Changing `Type` resets all five state slots; setting `Enabled` to false
  resets the action's state, and fires nothing while disabled or while its
  first ancestor `InputContext` has `Enabled` false (Inference from the
  property descriptions; reset signals on disabling aren't sent yet).
- The RobloxScriptSecurity state properties (`BoolState`,
  `Direction1DState`, `Direction2DState`, `Direction3DState`,
  `ViewportPositionState`) stay hidden from game scripts: reading one
  raises the usual unknown-member error.

Code: `rook-lua/src/api/methods/input_actions.rs`, with the property side
effects called from `api/properties.rs`.

## InputBinding Fire

Dated 2026-12-18, from creator-docs InputBinding and Rook tests; not
measured in Studio.

- A new `InputBinding` has `Type` Automatic. `InputBinding:Fire(state)`
  raises a runtime error on an Automatic binding, and requires its parent
  to be an `InputAction` (an unparented binding or one under another class
  also raises).
  A Scriptable binding applies its state to the parent
  action using the same Type matching, argument errors, deduplication and
  `StateChanged` / `Pressed` / `Released` signals as `InputAction:Fire`.
- `Fire` is silently ignored while the parent action's `Enabled` is false
  or its first ancestor `InputContext` has `Enabled` false.
  Disabling a
  context resets the state of every descendant action.

Code: `InputBinding:Fire` in
`rook-lua/src/api/methods/input_actions.rs`; InputContext resets live in
the same file's property hook.

## VRService touchpads, navigation and recentering

Dated 2026-12-18, from creator-docs VRService and Rook tests; no headset or
VR runtime was available to measure.

- Touchpad modes start as `VRTouchpadMode.Touch` for both
  `VRTouchpad.Left` and `VRTouchpad.Right` (Inference: first enum item).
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

Code: `rook-lua/src/api/methods/input/vr.rs`; the two touchpad modes are
kept in `InputState.vr_touchpad_modes`.

## VirtualInput

Dated 2026-12-18, from creator-docs VirtualInput and Rook tests; not
measured in Studio.

- `UserInputService:CreateVirtualInput(target?)` makes a `VirtualInput`
  on a client; its six methods listed in the reflection snapshot are
  implemented (creator-docs also lists a `ScreenInsets` property and
  `SendTouch`, which the older reflection member table does not declare
  and so game scripts cannot reach yet).
- Every send method checks the VirtualInput is still available on a client
  DataModel and a target (when one was given) still exists and is
  parented.
  Arguments are validated: vectors finite and within ±1,000,000
  pixels for positions, `UserInputType` restricted to MouseButton1-3 for
  buttons, `isRepeatedKey` only allowed for an unfolded press of
  Backspace/Delete/Left/Right/Up/Down, and main-viewport keys permanently
  bound to core actions (Escape, F9, F11, F12, PrintScreen) refused
  (Inference: the list is from the creator-docs reserved-input table).
- `SendKey` queues a key press or release; `SendTextInput` queues text for
  the focused TextBox; `SendMousePosition` queues a move; `SendMouseButton`
  queues a move to its position and a press or release, refusing a button
  already in that state (including earlier presses still queued);
  `SendMouseDelta` requires `LockCenter` or `LockCurrentPosition` and the
  main viewport; `SendPointerAction` reads `Wheel`, `Pan` and `Pinch`,
  returns without injecting when all are zero, and otherwise injects a
  wheel change and/or `UserInputService.PointerAction`.
- Queued events are drained at the start of the client's next frame
  through the same pipeline as window input, so UserInputService,
  ContextActionService, GUI, ClickDetectors and TextBoxes see them exactly
  as hardware input (ClickDetector events are then forwarded to the
  server).
  A target LayerCollector is validated and kept, but injection
  still goes through the main viewport pipeline (Approximation: Rook has
  no plugin windows; positions are not offset for a target window).
- `SendTextInput` only reaches the focused TextBox because Rook has no
  experience text-input handler yet.

Code: `rook-lua/src/api/methods/input/virtual_input.rs` and
`rook-lua/src/virtual_input.rs` (queued events); the engine drains them in
`rook-engine/src/bridges/input/events.rs` and delivers ClickDetectors in
`session/host/client.rs`.

## HapticService

Dated 2026-12-18, from creator-docs HapticService and Rook tests; Rook has
no vibration output hardware.

- `IsVibrationSupported(inputType)` and
  `IsMotorSupported(inputType, vibrationMotor)` validate their enum
  arguments and return false on Rook's desktop hosts (Inference: no haptic
  device backend exists).
- `SetMotor(inputType, vibrationMotor, values...)` takes the first value
  as a finite number and stores the intensity by `(UserInputType,
  VibrationMotor)` in `InputState.haptic_motors`; `GetMotor` reads it back
  or returns nil before SetMotor was called.
  Server and client DataModels
  store it separately.

Code: `rook-lua/src/api/methods/input/haptic.rs`.

## HapticEffect

Dated 2026-12-20, from creator-docs HapticEffect and FloatCurveKey and Rook
tests; no haptic hardware and no Studio comparison.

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
  A non-table argument is an argument error, and any other
  element fails with `Unable to cast value to FloatCurveKey`.
- `GetWaveformKeys()` returns a new array of new FloatCurveKey copies on
  each call, sorted by time; editing it changes nothing until it is passed
  back to `SetWaveformKeys`.
  It fails with `HapticEffect.Type is not
  Custom` for any other `Type`, and a Custom effect with no keys returns an
  empty array.
  Creator Hub documents it, but Rook's 0.744 member snapshot
  omits it, so the member table adds it.
- `Play` starts a playback and `Stop` ends it without firing `Ended`, as
  creator-docs says for a haptic stopped before completion.
  A non-looped
  Custom waveform schedules `Ended` for its last key's `Time` in
  milliseconds (Inference: the page gives no duration for the built-in
  types, so those never end offline). `Looped` effects never fire `Ended`.
  A new `Play` replaces the earlier playback, and destroying the effect
  drops it.

Code: `rook-lua/src/api/methods/input/haptic.rs` and
`rook-lua/src/haptics.rs`.

## GamepadService virtual cursor

Dated 2026-12-18, from creator-docs GamepadService and Rook tests; no
cursor is drawn yet (GUI gamepad navigation is separate M19 work).

- `GamepadCursorEnabled` starts false and stays read-only to scripts
  (writing raises the lacking-capability error). `EnableGamepadCursor()`
  sets it true and `DisableGamepadCursor()` sets it false, firing
  `GetPropertyChangedSignal` only on a change.
- `EnableGamepadCursor(guiObject?)` accepts nil or a GuiObject parented
  under a BasePlayerGui/LayerCollector; non-instances, non-GuiObjects and
  unparented GuiObjects raise runtime errors.
  Visibility, ScreenGui
  Enabled, scrolling clipping and on-screen checks are recorded as not
  implemented until the cursor has a renderer (Inference from the
  creator-docs behavior table).

Code: `rook-lua/src/api/methods/input/gamepad_service.rs`.
