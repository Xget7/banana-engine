# Custom events

On 2026-12-20, two Studio 0.751.0.7511598 sessions and two native
runs agreed on the server and client for the attached receiver in
`out/relay-coverage/world-batches/levels-play/pass1/levels-play` in Banana Harness.

`CustomEvent` and `CustomEventReceiver` are deprecated legacy classes that
attach receivers to named events on the same DataModel.
The pinned reflection
lists both classes and all their members with no security exception: the
methods and events have `None` security and `Source` is ReadWrite `Instance`.
Their behavior lives in `rook_lua::api::methods::instances::custom_events`,
with runtime state in `World.custom_events`; attachment state follows the
DOM journal, so script assignments, engine writes, style resets and
replicated property changes take the same path.

## CustomEvent

`CustomEvent:SetValue(newValue)` clamps the input to [0, 1] and stores a
32-bit float.
It fires `SourceValueChanged` only when the stored level changes.
The measured sequence -1, 0, 0.25, 0.5, 1, 1.5, 2.5, 2.5, -1.25 yielded
notifications 0.25, 0.5, 1, 0.
A missing argument raised
`Argument 1 missing or nil` and the string `bad` raised
`Unable to cast string to float`. `GetCurrentValue` reads the stored float, defaulting to
0 before the first `SetValue`.

`CustomEvent:GetAttachedReceivers()` returns an `Instances` array of the live
`CustomEventReceiver` instances whose `Source` is this event, in instance id
(creation) order.
A receiver whose `Source` changes away or that is destroyed
leaves the list; changing `Source` to an event that was destroyed does not
attach.

`ReceiverConnected(receiver)` fires when a receiver attaches to the event;
`ReceiverDisconnected(receiver)` fires when it detaches, moves to another
event, or is destroyed.

## CustomEventReceiver

The ReadWrite `Source` property takes a `CustomEvent`; any other Instance leaves it nil, without an error (measured in Studio 0.751).
Assigning a live
`CustomEvent` attaches the receiver and fires the new event's
`ReceiverConnected(receiver)` followed by the receiver's
`EventConnected(event)`.
Assigning away from an attached event fires the old
event's `ReceiverDisconnected(receiver)` followed by the receiver's
`EventDisconnected(event)`, before any connection to a new event.
Assigning
the same source again fires nothing.
Assigning nil or a non-CustomEvent
Instance detaches without connecting anywhere, and `Source` reads nil.

A receiver holds a value of its own, which
`CustomEventReceiver:GetCurrentValue()` returns.
Attaching takes the event's value and assigning nil takes 0; either fires
`SourceValueChanged` with it, only if it changed.
An Instance that is not a CustomEvent detaches and leaves the held value,
firing no `SourceValueChanged`, and so does destroying the event.
Assigning nil after such a refusal changes nothing, as `Source` already
reads nil (measured on the server, Studio 0.751.0.7511598).

Destroying a receiver removes it from its event and fires that surviving
event's `ReceiverDisconnected(receiver)`.
Destroying an event clears its
value and all attachments, leaving each receiver the value it held, firing `EventDisconnected(event)` on each
surviving receiver.
Destroyed instances don't receive these cleanup events;
their connections are disconnected by dispatch. `SetValue` after destruction
notifies nobody.

## Limits and inference

The following are `Inference`, not Studio measurements: untested error messages,
connection-event ordering and ordering before `Source.Changed`, the
creation-order array from `GetAttachedReceivers`, accepting non-CustomEvent
`Source` instances, a replicated refusal reading as nil, the
order of `SourceValueChanged` after the connection events, 32-bit float rounding, and firing only the surviving side's cleanup
event on destruction.
Receivers that arrive by replication after a
DataModel starts are recorded from their first journaled state; a replicated
`Source` change that replaces an untracked old source cannot name that old
event for a disconnect event.
Rook has no parallel execution, so callbacks
run on the serial Luau VM.
