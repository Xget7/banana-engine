# Legacy Dialog conversations

The desktop observations below compare Studio 0.751.0.7511605 and Rook batches 96 through 98.
Other claims come from Creator Hub and Rook's tests.

A `Dialog` sits under a part and holds `DialogChoice` children for the
legacy NPC conversation UI.
In Rook its stored properties already read
their documented defaults (`BehaviorType` SinglePlayer,
`ConversationDistance` 25, `GoodbyeChoiceActive` true, `GoodbyeDialog`
and `InitialPrompt` empty, `InUse` false, `Purpose` Help, `Tone`
Neutral, `TriggerDistance` 0, `TriggerOffset` (0, 0, 0)) and are
ReadWrite for scripts.
`Dialog:SetGuiObject` stays unimplemented (counted for Roblox's own code,
denied to game scripts).

## Bubble and choices

Roblox's own scripts draw and run the conversation; Rook has none of its
own, so without the CoreScripts there is no bubble.

- A client runs `CoreScripts/MainBotChatScript2`, which hangs a bubble
  (a BillboardGui in `CoreGui`) over each dialog's part and lists the
  choices at the bottom left once it is pressed.
- A server runs `ServerCoreScripts/ServerDialog`, which makes the
  `SetDialogInUse` remote the client script waits for. Studio's
  `ServerStarterScript` starts it; Rook runs none of the rest of that
  script.
- The client script waits for `RobloxGui.ControlFrame.BottomLeftControl`,
  which neither it nor the CoreScript files make, so Rook makes both as
  empty transparent frames (Inference: the engine makes them in Roblox).
  `BottomLeftControl` is 130 x 46 in Studio and sits 46 pixels above the bottom left corner.
  Measured in Studio 0.751.0.7511605 with a mouse and an inset of 58, at 812 x 663, 692 x 562 and 912 x 622: the first choice is 206 pixels above the bottom edge.
  Rook gives the frame no size.
  Unmeasured: touch layouts.
- It learns of dialogs from `CollectionService.ItemAdded`
  ([tags](../scripting/tags.md#collections)).

In two mouse trials per host at 812 x 663, the local character blocked presses at (406, 63) and (406, 90).
After moving the character ten studs sideways, pressing (406, 63) opened the conversation on both hosts.
We held the camera in place on `PreRender` and measured its position at each press.
The part projected to (406, 331) in Studio and (406, 332) in Rook.

The older `dialog-click` capture from Studio 0.751.0.7511598 lacks press coordinates.
Its projection differs from Rook by 11 pixels and only Studio shows `InUse` turning true.
In a separate Studio run without the camera lock, the camera moved 10.512 studs before the press.
That run cannot establish where the original press landed.

## Public method and event

`Dialog:GetCurrentPlayers()` (game identity, security None) returns a list of players engaged in the local DataModel.

In two mouse sessions each on Studio and Rook at 812 x 663, the server listed the one player during the conversation and none after the choice.
The client saw `InUse` turn true and then false, but its list stayed empty before, during and after the conversation.
Only the client received `DialogChoiceSelected`, once.
Rook relayed the server counts through a part attribute for this measurement.
In two more trials per host at the same size, pressing Goodbye at (106, 509) ended the conversation without firing `DialogChoiceSelected`.
The server count fell from one to zero and the client list stayed empty.

It is valid on an unparented Dialog and after repeated calls;
calling it on another class is `GetCurrentPlayers is not a valid member
of Frame "Frame"` (or Part, etc.) and a dotted call is `Expected ':' not
'.' calling member function GetCurrentPlayers`.

`Dialog.DialogChoiceSelected(player, dialogChoice)` is a client-side
event: connecting it from a game script succeeds on a client, and it
fails on the server only when fired (the server never fires it).

## Core-only hooks and lifecycle

RobloxScriptSecurity keeps these methods away from game scripts with
`The current thread cannot call '<name>' (lacking capability
RobloxScript)`, while Roblox's compiled CoreScripts reach them (the
member list's security is unchanged):

- `Dialog:SetPlayerIsUsing(player, isUsing)` requires a live `Player`
  and a boolean, marking that player engaged (`true`) or finished
  (`false`).
  While the first player is engaged in SinglePlayer mode a
  second player is ignored; in MultiplePlayers mode several players stay
  listed in engagement order. `InUse` is true while any player is
  listed, false again after the last leaves, and its property-changed
  signal fires when that changes.
  Invalid arguments raise
  `SetPlayerIsUsing expects a Player` (or the boolean cast error).
- `Dialog:SignalDialogChoiceSelected(player, dialogChoice)` requires a
  live `Player` and `DialogChoice` and, on a client, fires
  `DialogChoiceSelected(player, dialogChoice)`.
  On a server it validates
  and does nothing, matching the event's client-only rule.
  Bad arguments
  raise `SignalDialogChoiceSelected expects a Player and DialogChoice`.

State lives per DataModel in `World.dialogs` (`Dialogs`, keyed by Dialog).
When a Player or Dialog is forgotten (destroyed and collected, or a
player removed), its entries are dropped; if that leaves a Dialog with
no players the live Dialog's `InUse` is set false.

Code: `rook-lua`'s `api/methods/gui/dialog.rs` (methods, `Dialogs`),
wired in `api/methods/gui.rs` and `runtime/world.rs` (`World.dialogs`,
cleanup in `forget_keeping_scripts`).

Evidence, recorded 2026-12-18 for BE-172: before the change the probe
raised `Dialog:GetCurrentPlayers is not implemented in Rook yet`
(`out/be172-before.log`).
After the change:

- `cargo test -p rook-lua-interface --lib tests::gui::dialog` passed 4 tests:
  public empty/array result with invalid class and dotted-call errors and
  denied CoreScript-only methods; a compiled client CoreScript tracking
  SinglePlayer vs MultiplePlayers players, InUse changes,
  `DialogChoiceSelected` payload, bad-argument errors and clearing; a
  server never firing the choice event; and state cleanup with a player
  or Dialog forget restoring InUse false.
- `cargo test -p rook-engine tests::gui::dialog` passed 1 test on two
  viewports (320x600 and 1920x1080): the Dialog under a part starts with
  no current players and documented defaults, accepts property changes
  and an event connection, and leaves the client HUD's scaled bounds,
  resized layout, visibility and TextBox focus intact.
- Strict Clippy for `rook-gui`, `rook-lua` and `rook-engine` libraries
  and rustfmt passed.

Limits: creator-docs describe the public method and event but not the
CoreScript-only hooks' error text or SinglePlayer hook behavior, so
those details are Inference.

## Focus and layout

Opening the conversation took focus from a visible `TextBox` once.
The box stayed visible and unfocused through selection, and the client received one choice event.
Its size stayed at 120 x 32 and its top left moved from (680, 30) to (560, 30) when Studio resized from 812 x 663 to 692 x 562.
The reverse resize also worked during a conversation.
Rook batch 98 matched both layouts in two fixed-size runs per viewport.
These desktop trials did not measure a live resize in Rook, touch, simultaneous players or disconnects.
