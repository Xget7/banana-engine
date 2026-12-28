# Context actions

Checked against Studio 0.747 on 2026-11-10.

[M19](../../roadmap/m19-input-and-platforms.md) step 1. Measured in
Studio 0.747 on 2026-11-10 in a playtest client on Baseplate, with a
binding on a DualShock's ButtonX and the PlayerModule's own bindings,
every UserInputService and ContextActionService event logged by a client
script. Earlier rules (priority, the stack, `Pass`) follow creator-docs.

## Order

- A binding hears an input before UserInputService does: the binding's
  function ran, then `InputBegan`, at the same instant.
- An input a binding sinks reaches `InputBegan`, `InputChanged` and
  `InputEnded` with `gameProcessedEvent` true. ButtonX bound and sunk
  gave true; ButtonA's `InputEnded` was true once the PlayerModule's jump
  binding held it, while its `InputBegan`, before the binding existed,
  was false.
- Changes reach bindings too: the PlayerModule's thumbstick bindings sink
  `InputChanged`, which then arrives processed.
- `BindActivate` doesn't sink: ButtonR2, bound by the PlayerModule's
  `BindActivate`, arrived unprocessed.

## Cancel

- Opening Roblox's menu (Escape) called the ButtonX binding with
  `UserInputState.Cancel` seven times in a row, each with a fresh
  InputObject of type None, KeyCode None and Position zero. Why seven,
  for a binding of one input, isn't known yet.
- A binding whose input is in progress receives Cancel with a fresh
  `UserInputState.Cancel` InputObject (KeyCode Unknown/None, UserInputType
  None, Position zero) when it is unbound or replaced, or when another
  action is bound over the same input (creator-docs ContextActionService:
  BindAction).
- Binding cancels the action on top of that input's stack whatever the two
  priorities, so a binding at 1000 cancels one at 3000 (measured in Studio
  0.751.0.7511605 on 2026-12-26, probe `cas_mouse`, on a mouse button).
  With three or more bindings on one input, which of them are cancelled
  isn't measured.
- A core binding covers a game binding of the same input whatever their
  priorities. That is how Roblox's menu cancels game actions: its script
  binds core actions as it opens, and Rook's does too when it runs
  Roblox's CoreScripts.
- Binding a held action's name again cancels it twice, and
  `UnbindAllActions` sends no Cancel (measured 2026-12-24,
  `interface-input/devices`).

## Touch buttons

Measured in Studio 0.751.0.7511598 on 2026-12-25 with the device
emulator's phone (viewport 801x413), in `interface-input/cas-touch` and
`interface-input/touch-button`.

- A `ScreenGui` `ContextActionGui` (`ResetOnSpawn` false, `ZIndexBehavior`
  Global) holds the `Frame` `ContextButtonFrame`, size (0.3, 0.5) at
  (0.7, 0.5). Its buttons are `ImageButton`s named `ContextActionButton`,
  45x45 on this screen, each with the children `ActionIcon` and
  `ActionTitle`. The size on a large screen isn't measured.
- There are seven positions, and a new button takes the lowest free one.
- A press raises the button's `MouseButton1Down` and `InputBegan`, then
  calls the action with `Begin` and the touch's `InputObject`, then raises
  the service's `InputBegan`, processed.
- A release raises `MouseButton1Up`, `Activated`, `InputEnded`, the
  action's `End`, the service's `InputEnded` and then `TouchTap`.
- A press held 0.6 s and the driver's own delay raised no `TouchTap`; the
  rest of its release was the same.
- The button shows image 97166444, and 97166756 from after its
  `InputBegan` listeners until after its `InputEnded` listeners.
- Binding over a key or a held input calls the covered action with
  `Cancel`, and `UnbindAction` calls the unbound action with `Cancel`.

## Stack order

Measured in Studio 0.751.0.7511598 on 2026-12-25, `interface-input/cas-order`.

- `stackOrder` is a binding's place among the ones bound now, from the
  lowest priority to the highest, and by the time it was bound within one
  priority (measured in Studio 0.751.0.7511605 on 2026-12-27, probe
  `stack_priority`).
  At the default priority a game's first is 14, after
  13 of Roblox's PlayerModule and core ones.
- Binding a name again moves it to the end of its priority, and unbinding
  closes the gap.
- `BindActivate` takes a place too, and `UnbindAllActions` starts again
  from 1. Binding an activation again keeps its place, and unbinding it
  gives the place up.
  Rook sorts that place at the default priority.
  None of these three is measured.

## When the emotes binding appears

- The CoreScripts bind `EmotesMenuToggleAction` some frames after they
  start, from a React commit, so a probe can't expect it at its first
  line.
- It is unbound while the character has no `Animate.PlayEmote`, and bound
  again when that returns (measured in Studio 0.751.0.7511605 on
  2026-12-27, probe `emotes_prerequisite`).
- The diagnostic copies `cas-touch-fixed`, `touch-fixed` and
  `desktop-fixed` wait for it, with a time limit; the shared `cas-touch`
  set is unchanged and doesn't wait.

Two fresh iPhone XR simulations in Studio 0.751.0.7511605 placed `One` at 8 when it bound before `EmotesMenuToggleAction`.
The emotes action then took 9 and the thumbstick moved to 10.
Waiting for the emotes action before binding `One` gave 9 for `One`.
Rook matched both orders.

## Customization and local tool icons

Measured in Studio 0.751.0.7511605 on 2026-12-27 with `touch_button` and `tool_icon`.
With one tool, the local icon changed from an empty string to the tool's texture when equipped and back to an empty string when unequipped.
The argument checks below also have native tests.

- `SetDescription`, `SetImage` and `SetTitle` keep their values on a bound
  action, and `GetBoundActionInfo` / `GetAllBoundActionInfo` include
  `description`, `title` and `image` once set (nil before).
  Calling them
  for an unbound action does nothing and raises no error; non-string
  arguments raise the usual argument error.
- Touch buttons are made by `BindAction` when `createTouchButton` is true
  and `UserInputService.TouchEnabled` is true: a ScreenGui
  `ContextActionGui`, as above. `SetImage` writes `ActionIcon`'s `Image`,
  `SetTitle` `ActionTitle`'s `Text`, and `SetPosition` the button's
  `Position`. Unbinding destroys its button and frees a slot; `GetButton`
  returns the button or nil.
- `GetCurrentLocalToolIcon` returns the `TextureId` of the first Tool the
  local player's character holds.
  A client with no Tool held gets an empty string (measured in Studio
  0.751.0.7511598 Play on 2026-12-22, harness
  `out/relay-coverage/world-batches/ui-runtime-play`, probe `cas_controls`).
  The server gets an empty string as well (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/interface-server`, same probe).
- `BindAction` on the server raises `ContextActionService:BindAction can only be called from a local script` (measured, same probe).
  `BindActionAtPriority` and `BindActionToInputTypes` raise the same text there, and `BindActivate` and `UnbindActivate` their own (measured, harness `studio-queue-5/input/context_action_server`).
  A bind with no arguments raises `Argument 1 missing or nil` on either side.

## How Rook does it

Code: `rook-lua-interface/src/api/luau/context_action.luau` keeps the bindings,
customization fields and touch buttons; the six native methods in
`rook-lua-interface/src/api/methods/context_actions.rs` validate arguments and call
into it, while `rook-engine/src/bridges/input.rs` offers each InputObject
to the bindings (`DataModel::deliver`) before firing UserInputService's
event.

- A menu drawn by the host, without the CoreScripts, cancels nothing and
  leaves `MenuIsOpen` false: the engine has no event for it.
  A finger on the web page's canvas reaches a touch button; the desktop
  window sends no touches yet.

`GetBoundActionInfo` and `GetAllBoundActionInfo` carry `createTouchButton`
only for an action bound with a touch button (measured, `audit-members`).
