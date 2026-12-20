# Controller

Not yet checked against Studio: written from the local Creator Hub
snapshot (2026-12-18) and Rook's offline tests on 2026-12-19.

`Controller` is the non-creatable base of `HumanoidController`,
`VehicleController` and `SkateboardController` (creator-docs Controller,
HumanoidController, VehicleController and SkateboardController).
`ControllerService` is a container service; its
`FindFirstChildOfClass("HumanoidController")` returns the humanoid
controller Rook creates when a script first calls
`game:GetService("ControllerService")` (Inference from the documented
example; `HumanoidController` is creatable and named `HumanoidController`
there).
Each DataModel, server or client, has its own service and
controller state.

Documented members implemented:

- `Controller:BindButton(button, caption)` binds `button` (an
  `Enum.Button` item) and keeps `caption` (a string) for a later bind of
  the same button.
  Rebinding replaces the caption.
  No members read the
  caption yet, and the controller touch UI doesn't draw it.
- `Controller:UnbindButton(button)` removes the bind and is idempotent;
  called with a button that isn't bound, it does nothing.
  It doesn't
  change the button's held state.
- `Controller:GetButton(button)` returns whether the button is held now.
  It reads the DataModel's input state regardless of whether the button
  is bound.
  Servers never receive local input, so it reads false there.
- `Controller:bindButton` and `Controller:getButton` are the deprecated
  spellings of the two methods above (creator-docs deprecated list);
  both call the same implementation.
- `Controller.ButtonChanged(button)` fires on a Controller that has bound
  `button` whenever its held state changes, passing the `Enum.Button`
  item.

Input mapping (Inference from the documented defaults and example):
`Space` and gamepad `ButtonA` hold `Jump`; `Backspace` and gamepad
`ButtonB` hold `Dismount`.
Keyboard and gamepad presses update the
client's state after UserInputService hears the event.
Repeating a down
event while held doesn't fire again, and a release for a button that
isn't held does nothing.
Unbinding while held keeps `GetButton` true and
stops `ButtonChanged` until it is bound again.

Invalid calls use the normal member checks: a missing or wrong-typed
button raises `Argument 1 missing or nil` or
`Unable to cast <Enum> to Button`; a missing caption raises
`Argument 2 missing or nil`, and a non-string caption raises
`invalid argument #2 to 'BindButton' (string expected, got table)`.
Calling the methods on a class that isn't a Controller fails at member
lookup, and `Instance.new("Controller")` raises
`Unable to create an Instance of type "Controller"`.

Automated coverage: `rook-lua` tests `controller` (binding, aliases,
argument errors, per-instance and per-DataModel state) and `rook-engine`
tests `input::controller` (keyboard and gamepad presses on one client,
two clients and the server staying separate, unbinding while held).
Limits and next checks: no Studio run has confirmed the input mapping,
the per-side controller presence, or the event timing relative to
UserInputService; captions and the controller's touch controls have no
drawing path yet.
