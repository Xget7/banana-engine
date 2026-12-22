# Controller

On 2026-12-20 two Studio 0.751.0.7511598 Play sessions in Glasswake-API
ran server and client probes.
The original server fixture accessed
`ClassName` on nil.
The corrected fixture in the harness under
`out/relay-coverage/world-batches/controller-detail` records service
availability separately from vehicle controller behavior.

`Controller` is the non-creatable base of `HumanoidController`,
`VehicleController` and `SkateboardController` (creator-docs Controller,
HumanoidController, VehicleController and SkateboardController).
On the client, `game:GetService("ControllerService")` returned a service
containing a HumanoidController.
On the server the call returned nil.
Both sides could create a VehicleController.

Documented members implemented:

- `Controller:BindButton(button, caption)` binds `button` (an
  `Enum.Button` item) and keeps a caption string for a later bind of
  the same button.
  Rebinding replaces the caption.
  No members read the
  caption yet, and the controller touch UI doesn't draw it.
- `Controller:UnbindButton(button)` removes the bind and is idempotent;
  called with a button that isn't bound, it does nothing.
  It doesn't
  change the button's held state.
- `Controller:GetButton(button)` returns whether the button is held now.
  An unbound button raises `Button has not been bound. Call BindButton first.`
  Servers never receive local input, so it reads false there.
- `Controller:bindButton` and `Controller:getButton` are the deprecated
  spellings of the two methods above (creator-docs deprecated list);
  both call the same implementation.
- `Controller.ButtonChanged(button)` fires on a Controller that has bound
  `button` whenever its held state changes, passing the `Enum.Button`
  item.
  Controllers that share a button hear it in the order they bound it, and binding it again with another caption keeps the place (Inference).

Input mapping (Inference from the documented defaults and example):
`Space` and gamepad `ButtonA` hold `Jump`; `Backspace` and gamepad
`ButtonB` hold `Dismount`.
Keys sent through a `VirtualInput` hold neither (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/controller-dialog`, probe `button_input`).
Keyboard and gamepad presses update the
client's state after UserInputService hears the event.
Repeating a down
event while held doesn't fire again, and a release for a button that
isn't held does nothing.
Unbinding stops `ButtonChanged` and makes `GetButton` fail until rebinding.

Invalid calls use the normal member checks: a missing or wrong-typed
button raises `Argument 1 missing or nil` or
`Unable to cast <Enum> to Button`; a missing caption raises
`Argument 2 missing or nil`, and both table and numeric captions were accepted.
Calling the methods on a class that isn't a Controller fails at member
lookup, and `Instance.new("Controller")` raises
`Unable to create an Instance of type "Controller"`.

Automated coverage: `rook-lua` tests `controller` (binding, aliases,
argument errors, per-instance and per-DataModel state) and `rook-engine`
tests `input::controller` (keyboard and gamepad presses on one client,
two clients and the server staying separate, unbinding while held).
Limits and next checks: no Studio run has confirmed the input mapping,
or the event timing relative to
UserInputService; captions and the controller's touch controls have no
drawing path yet.
