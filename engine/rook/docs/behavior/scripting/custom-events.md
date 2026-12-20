# Custom events

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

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

`CustomEvent:SetValue(newValue)` stores a 32-bit float on that DataModel and
fires `SourceValueChanged(newValue)` on every attached receiver.
It returns
no values.
A missing argument raises `Argument 1 missing or nil`; a value
that isn't a number raises `invalid argument #1 to 'SetValue' (number
expected, got ...)`. `GetCurrentValue` reads the stored float, defaulting to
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

The ReadWrite `Source` property takes any Instance.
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
Instance detaches without connecting anywhere.

`CustomEventReceiver:GetCurrentValue()` returns the attached event's current
float, or 0 when `Source` is nil, not a CustomEvent, destroyed, or otherwise
not actively attached.

Destroying a receiver removes it from its event and fires that surviving
event's `ReceiverDisconnected(receiver)`.
Destroying an event clears its
value and all attachments, firing `EventDisconnected(event)` on each
surviving receiver.
Destroyed instances don't receive these cleanup events;
their connections are disconnected by dispatch. `SetValue` after destruction
notifies nobody.

## Limits and inference

The following are `Inference`, not Studio measurements: exact error wording,
connection-event ordering and ordering before `Source.Changed`, the
creation-order array from `GetAttachedReceivers`, accepting non-CustomEvent
`Source` instances, returning 0 from `GetCurrentValue` without an attached
event, 32-bit float rounding, and firing only the surviving side's cleanup
event on destruction.
Receivers that arrive by replication after a
DataModel starts are recorded from their first journaled state; a replicated
`Source` change that replaces an untracked old source cannot name that old
event for a disconnect event.
Rook has no parallel execution, so callbacks
run on the serial Luau VM.
