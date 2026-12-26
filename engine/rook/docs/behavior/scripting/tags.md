# Tags and locked members

Checked against Studio 0.746 on 2026-11-06, in conformance cases
`signals/tag_signals` and `instance/locked_member_children`. The Studio
runs were in Edit mode at plugin identity, because playtests wouldn't
start, with the deferred signal behavior the expected files name.

Code: the `TagPresence` journal entry in `rook-dom`, `SignalKind::Tag` in
`rook-lua`.

## Tag signals

`CollectionService:GetInstanceAddedSignal(tag)` and
`GetInstanceRemovedSignal(tag)`:

- Fire when a tagged instance enters or leaves the DataModel, or its tag
  changes while it's inside. Tagging outside the game fires nothing, nor
  does moving within it, nor adding a tag it has or removing one it lacks.
- A subtree entering or leaving fires for each tagged instance, in
  pre-order. `Destroy` fires removed.
- Print as `Signal <tag>InstanceAdded` and `Signal <tag>InstanceRemoved`.
- A number converts to its text; no argument errors
  `Argument 1 missing or nil`; an empty tag errors
  `Empty tag string provided to GetInstanceAddedSignal` (or Removed).

Two reads of one signal compare equal, for these and for `ChildAdded`,
`GetPropertyChangedSignal` and `GetAttributeChangedSignal`.

## Collections

Two Studio 0.751.0.7511598 Play sessions measured `CollectionService:CreateCollection` handles (harness `out/relay-coverage/world-batches`, probes `collection_lifecycle` in `paired` and `collection` in the `detail` set).

- `typeof` reads `CollectionHandle`.
- The legacy `ItemAdded` and `ItemRemoved` fire as a `Configuration`,
  `CustomEvent`, `CustomEventReceiver`, `Dialog` or `VehicleSeat` enters or
  leaves the game, the classes `GetCollection` returns (Inference; Roblox's
  dialog script relies on `ItemAdded`).
- What a game script sees of these under CoreGui is inference: Rook's
  `GetCollection`, `ItemAdded` and `ItemRemoved` include what CoreGui holds.
  Only `GetTagged` was measured to leave it out
  ([core scripts](../gui/core-scripts.md)).
- `GetCollections` answers at once after a tag or tree change.
- `GetCount` and `ForEach` lose a member at once, and gain one when the deferred queue settles (Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/studio-queue/signals`, probes `collection_callbacks` and `collection_events`; the rows below too).
- Callbacks run when the queue settles, members in tree order: `OnRemoved` first, then `OnAdded`, then property changes and events with their arguments.
- An instance that leaves and returns within one step gives no callback.
- For a RunService event, a collection's callbacks run before connected handlers.
- `GetCount` and `ForEach` on a destroyed collection raise `Collection does not exist`.
- Inside `OnAdded`, `GetCount` includes the member being announced (probe `collection_settling`, harness `out/relay-coverage/world-batches`, set `uncaptured-meshes-collections-fluid`).
- A collection whose root is destroyed counts 0 at once, then on the next deferred step raises `Collection does not exist` from `GetCount` and `Destroy`, with no `OnRemoved` (same probe).

`Instance:QueryDescendants("Part[")` raises `Expected identifier for a property name` (measured in the same `paired` set, probe `query_tags`).
Rook gives that text for any `[` without a property name after it, and from `CreateCollection` too (Inference).
Other selector errors read `Invalid selector: <reason>`, which is Rook's own text.

## Locked members

A property only the engine reaches (RobloxSecurity or NotAccessibleSecurity to
read) that is also tagged Hidden or NotScriptable isn't a member to a script, so a child of that name is found, and
with no child the error is `X is not a valid member of Folder "Holder"`.
That covers `Tags`, `Attributes`, `HistoryId` and others a place's child
might be named. A write fails the same way.

Without either tag it is a member that nobody may use.
Reading raises `The current thread cannot read 'X' (lacking capability RobloxEngine)` and writing raises `cannot write`, before the value's type is looked at.
Measured for `AudioEmitter` and `AudioListener` `AngleAttenuation` and `DistanceAttenuation`, and `Decal` and `Texture` `TexturePackContent`, in Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/member-rows`, probes `audio_attenuation` and `decal_content`).

RobloxScriptSecurity members are still members, and beat a child:

- Reading errors `The current thread cannot read 'X' (lacking capability
  RobloxScript)`.
- Writing errors `cannot write`, naming the capability reading takes when
  it can't be read, whatever writing takes (`UniqueId`).

`Instance.Capabilities` is a property, so a child of that name is not found by indexing (see [Member access](member-access.md)).
