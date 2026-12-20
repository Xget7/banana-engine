# SerializationService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

## Identity, reflection and access

Creator-docs mark `SerializationService` NotCreatable and Service.
Rook's
`game:GetService("SerializationService")` returns it; `Instance.new` denies
the class.

The pinned 0.744 reflection lists two members, `SerializeInstancesAsync`
and `DeserializeInstancesAsync`, both security None with the
`PluginOrOpenCloud` capability.
Like ScriptContext coverage and
Animator:StepAnimations, Rook grants that capability to its command bar and
compiled Roblox code; ordinary game scripts raise
`The current thread cannot call 'SerializeInstancesAsync' (lacking capability PluginOrOpenCloud)`
or the same for `DeserializeInstancesAsync`.

`SerializeValue`/`DeserializeValue` and the `SerializationFormat` enum are
newer than the pinned reflection and are not in it.
They stay unbound:
scripts see `SerializeValue is not a valid member of SerializationService`
rather than a placeholder handler.
No binding is invented for them here.

## SerializeInstancesAsync

`SerializeInstancesAsync(inputInstances)` takes a table sequence of
Instances and returns a `buffer` holding Rook's binary `.rbxm` model
content (through `rook-formats`).
The input list must be a table, and each
item must be an Instance; missing or malformed arguments use the standard
argument errors (`table expected, got nil/number`, `Unable to cast value
to Object`).

Every listed instance and descendant must be a creatable class: services,
non-creatable classes and unknown classes throw
`SerializationService: cannot serialize non-creatable class "<Class>"`.
Destroyed or missing instances also throw.
An empty list returns a valid
empty model buffer that deserializes to an empty list.
Serialization does
not change the original instances or their parents, and multiple roots
come back in the same order.

## DeserializeInstancesAsync

`DeserializeInstancesAsync(buffer)` takes a `buffer` and returns an
`Instances` array of fresh, detached copies (each `Parent` is nil) with
names, properties, attributes and descendants restored.
It raises
`Argument 1 missing or nil` when the buffer is absent, a standard
`buffer expected` error for other types, and
`SerializationService: buffer is empty` for an empty buffer.
Invalid or
truncated `.rbxm` content raises a `SerializationService:` decoding error.
Any service, non-creatable or unknown class in the buffer raises
`SerializationService: cannot deserialize non-creatable class "<Class>"`.

The returned copies are new instances (not the serialized ones); their
creation is not journaled, so no creation or property signals fire during
the call.
The binary content is portable bytes; server and client
DataModels keep independent instance trees and buffers can move between
them.
Both methods perform their work synchronously in the call rather than
yielding despite the API's `Yields` tag.

## Limits and inference

Creator-docs describe the two Async methods as yielding and available only
to Studio plugins or Open Cloud Luau Execution sessions; Rook's capability
check stands in for that context and the file work is synchronous.
Exact
Studio error wording, binary byte-for-byte compatibility with Roblox's
`.rbxm` output, attribute/property coverage beyond the tested Part/Model/
Folder cases, and `SerializeValue`/`DeserializeValue` behavior remain
unverified until Studio or a newer reflection snapshot is available.
WASM
builds were not tested for this slice.
