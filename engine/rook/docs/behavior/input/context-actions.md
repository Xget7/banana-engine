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
  BindAction; Inference for the overlap rule when priorities differ).
- Binding a held action's name again cancels it twice, and
  `UnbindAllActions` sends no Cancel (measured 2026-12-24,
  `interface-input/devices`).

## Customization and local tool icons

Not yet checked against Studio (2026-12-18, implemented from creator-docs
ContextActionService and verified by Rook tests only).

- `SetDescription`, `SetImage` and `SetTitle` keep their values on a bound
  action, and `GetBoundActionInfo` / `GetAllBoundActionInfo` include
  `description`, `title` and `image` once set (nil before).
  Calling them
  for an unbound action does nothing and raises no error; non-string
  arguments raise the usual argument error.
- Touch buttons are made by `BindAction` when `createTouchButton` is true
  and `UserInputService.TouchEnabled` is true: a ScreenGui
  `ContextActionGui` in PlayerGui holds a Frame `ContextButtonFrame`, and
  up to seven ImageButtons named after their actions live in it.
  Each has
  ImageLabel and TextLabel children. `SetImage` writes the ImageLabel's
  `Image`, `SetTitle` its TextLabel's `Text`, and `SetPosition` the
  ImageButton's `Position` (all Inference; no touch device was measured).
  Unbinding destroys its button and frees a slot; `GetButton` returns the
  ImageButton or nil.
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

Code: `rook-lua/src/api/luau/context_action.luau` keeps the bindings,
customization fields and touch buttons; the six native methods in
`rook-lua/src/api/methods/context_actions.rs` validate arguments and call
into it, while `rook-engine/src/bridges/input.rs` offers each InputObject
to the bindings (`DataModel::deliver`) before firing UserInputService's
event.

- The menu's Cancel isn't sent yet: Rook's menu is Roblox's CoreScripts',
  and the Cancel belongs to M19 step 4 with the rest of
  ContextActionService.
  Streaming/gesture touches aren't implemented, so
  touch buttons exist only when the property is enabled by the host.

`GetBoundActionInfo` and `GetAllBoundActionInfo` carry `createTouchButton`
only for an action bound with a touch button (measured, `audit-members`).
