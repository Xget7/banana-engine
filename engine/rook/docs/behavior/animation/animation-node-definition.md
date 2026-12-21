# AnimationNodeDefinition input pins

Not yet checked against Studio: written on 2026-12-20 from creator-docs and the local Creator Hub snapshot (updated 2026-12-18), with everything else marked Inference.

`AnimationNodeDefinition` is a creatable `Instance` representing one node of an animation graph.
Creator Hub documents four pin methods, the `InputPinsChanged` event, and the `NodeId` and `NodeType` properties.
The pinned reflection also declares a hidden `InputPinData` property.
The implementation lives in `rook_lua`'s `methods::animation::node_definition`.

## Members and pinned access

| Member | Pinned declaration | Rook |
| --- | --- | --- |
| `AddInputPin(pin: string): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `GetOrderedInputPinNames(): Array` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `RemoveInputPin(pin: string): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `SetOrderedInputPinNames(pins: Array): ()` | Security None, Thread Safety Unsafe, Capabilities Animation | Implemented |
| `InputPinsChanged()` | Security None, Capabilities Animation | Fires from the four methods |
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
- `InputPinsChanged` fires after a change: every `AddInputPin`, a `RemoveInputPin` that found a pin, and a `SetOrderedInputPinNames` whose list differs from the stored one (Inference: Creator Hub says it fires whenever the list is modified).
- `pin` accepts a string or a number, as other string arguments do, and a missing or nil pin is `Argument 1 missing or nil` (Inference: the declarations say `string`).
- `SetOrderedInputPinNames` requires a table; each element is converted like a string argument, and another type is `invalid argument #1 to 'SetOrderedInputPinNames' (string expected, got table)` (Inference).

## Not implemented

- Creator Hub says changing `NodeType` resets the pin list to that type's default set.
  Rook stores `NodeType` but does not reset the list, because the exact default pins for every `AnimationNodeType` are not given as data and this work adds no property-write hook.
  The list therefore stays as it was across a type change (Limit).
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

Five inline tests in `node_definition.rs` cover ordering and duplicates, result copies, event counts and disconnection, per-instance isolation and clone and destroy, the pinned property denials, and argument and caller errors.
The focused run is `cargo test --offline --locked -p rook-lua --lib node_definition -j 3`.

## Limits

- No Studio comparison was made, so the encoding, the exact error text and the event timing are unmeasured there.
- Default pin sets for the node types, the graph evaluator and `NodeType` reset are not implemented.
- Capability enforcement is the existing identity check only.
- A pin name that is not valid UTF-8 is not preserved.
