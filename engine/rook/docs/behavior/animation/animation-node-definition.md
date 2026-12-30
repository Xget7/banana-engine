# AnimationNodeDefinition input pins

Checked against Studio 0.751 on 2026-12-20.
Argument errors, event counts and two `NodeType` changes were compared in Play on build 0.751.0.7511598 (harness `out/relay-coverage/world-batches/motion-play`, probe `animation_node_pins`).
The rest is written from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`AnimationNodeDefinition` is a creatable `Instance` representing one node of an animation graph.
Creator Hub documents four pin methods, the `InputPinsChanged` event, and the `NodeId` and `NodeType` properties.
The pinned reflection also declares a hidden `InputPinData` property.
The implementation lives in `rook_lua_characters`'s `methods::animation::node_definition`.

## Members and pinned access

| Member | Pinned declaration | Rook |
| --- | --- | --- |
| `AddInputPin(pin: string): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `GetOrderedInputPinNames(): Array` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `RemoveInputPin(pin: string): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `SetOrderedInputPinNames(pins: Array): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `InputPinsChanged()` | Security None, Capabilities Animation | Fires from the pin methods and from a `NodeType` change that resets the pins |
| `NodeId` | ReadWrite, but RobloxScriptSecurity on read and write | Kept denied to game scripts |
| `NodeType` | ReadWrite, Security None | The stored enum property |
| `InputPinData` | Hidden, NotScriptable, BinaryString | Internal storage only |

A game script reads and writes `NodeId` as `The current thread cannot read 'NodeId' (lacking capability RobloxScript)` and `The current thread cannot write 'NodeId' (lacking capability RobloxScript)`.
`InputPinData` is `InputPinData is not a valid member of AnimationNodeDefinition "Instance"` for both read and write.
The methods themselves are open to game scripts, and Rook does not separately enforce the sandbox Animation capability.

## Stored pin list

- The ordered list is kept in the hidden `InputPinData` BinaryString, so it belongs to the instance and replicates and serializes with it.
  It is not a Lua-side side table and needs no extra lifecycle bookkeeping.
- Studio's encoding of that property is not documented.
  Rook writes its own: the ASCII bytes `RNP1`, a little-endian `u64` pin count, then each pin as a little-endian `u32` byte length and its UTF-8 bytes (Approximation).
  Anything else, including the pinned default eight bytes, reads as an empty list.
- The pin names are Rust strings, so a Lua string that is not valid UTF-8 is replaced during conversion (Approximation).
- `Instance:Clone` copies stored properties, so a clone starts with the source's pin list (Inference from the property being serialized).

## Method behavior

- `AddInputPin` appends to the end, even when the name is already present (Confirmed: Creator Hub says it appends).
- `RemoveInputPin` removes only the first pin with that name and does nothing when none matches (Confirmed: Creator Hub says only the first match is removed).
- `SetOrderedInputPinNames` replaces the whole list, preserving the given order and duplicates; an empty array clears it (Confirmed: Creator Hub says it bulk-replaces the list).
- `GetOrderedInputPinNames` returns a new array each call, so changing the result does not change the node.
- `InputPinsChanged` fires for every `AddInputPin`, `RemoveInputPin` and `SetOrderedInputPinNames` call, even when no pin matched or the new list equals the stored one (measured).
- Changing `NodeType` from `ClipNode` to `SequenceNode` fires `InputPinsChanged` once, and changing a new node to `ClipNode` fires nothing (measured, probe `animation_node_pins`, rows `type-sequence` and `type-clip`).
  Rook fires it once for a change to any type but `ClipNode`, after the property's own signals, with the pins already cleared (Inference).
- `pin` accepts every kind of value [as text](../scripting/argument-casts.md#conversions), as other string arguments do, and a missing or nil pin is `Argument 1 missing or nil` (Inference: the declarations say `string`).
- `SetOrderedInputPinNames` requires a table; a table with entries but none at 1 is `Unable to cast Dictionary to Array` (measured).
  A list holding an empty table is accepted but changes nothing and fires no event (measured on a node with no pins).
  Other elements are converted like a string argument, and another type is `invalid argument #1 to 'SetOrderedInputPinNames' (string expected, got table)` (Inference).

## Not implemented

- Changing `NodeType` to `ClipNode` keeps the pin list and changing it to `SequenceNode` clears it (measured).
  Rook clears the list for every other type too (Inference).
  Creator Hub says the list resets to the type's default set, so a type with default pins would show them here.
- The graph itself is not evaluated: no node connections, poses or blending are computed from these pins.
  Only the pin list and its event are implemented.

## Evidence

**20 December 2026, BE-127, headless Rook, shared `engine/rook/target`.**

Creator Hub's [AnimationNodeDefinition](https://create.roblox.com/docs/en-us/reference/engine/classes/AnimationNodeDefinition) page (snapshot 2026-12-18T21:25:37Z, `engine-api/classes/AnimationNodeDefinition.md`, SHA-256 `a35ce918407643db6bbc40186f46a5879efdb2694d9a832125b479db1e671f39`) documents the four methods, the event and the two properties.
Pinned reflection is Roblox 0.744.0.7441077 (`members.json` SHA-256 `27cc3751...`).

Before the change, each method reached the dispatcher fallback:

```
AddInputPin false AnimationNodeDefinition:AddInputPin is not implemented in Rook yet
GetOrderedInputPinNames false AnimationNodeDefinition:GetOrderedInputPinNames is not implemented in Rook yet
RemoveInputPin false AnimationNodeDefinition:RemoveInputPin is not implemented in Rook yet
SetOrderedInputPinNames false AnimationNodeDefinition:SetOrderedInputPinNames is not implemented in Rook yet
```

Inline tests in `node_definition.rs` cover ordering and duplicates, result copies, event counts and disconnection, the event of a type change, per-instance isolation and clone and destroy, the pinned property denials, and argument and caller errors.
The focused run is `cargo test --offline --locked -p rook-lua-characters --lib node_definition -j 3`.

## Limits

- The encoding and the error text for other element types are unmeasured in Studio.
- Default pin sets for the node types and the graph evaluator are not implemented.
  A Studio probe that prints a new node's `NodeType` and its pins after changing to each `AnimationNodeType` would give both.
- Capability enforcement is the existing identity check only.
- A pin name that is not valid UTF-8 is not preserved.
