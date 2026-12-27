# Terrain material slots

Checked against Studio 0.751 on 2026-12-22.
Get's reads and index casts were compared on build 0.751.0.7511598, captured twice in the harness at `out/relay-coverage/cycle8/run1` and `run2` (`cases/probes/terrain.luau`, `cases/probes/rounding.luau`, `studio/*.txt`).
Set, Reset, their errors and replication were compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/member-rows-2`, probe `terrain_slots`).
Declarations come from the Creator Hub snapshot of 2026-12-18 (`engine-api/classes/Terrain.md`, SHA-256 `532974d7...`) and pinned reflection 0.744.0.7441077 (`members.json` SHA-256 `27cc3751...`).

`Terrain:GetMaterialSlot(slotIndex: int): Tuple`, `Terrain:SetMaterialSlot(slotIndex: int, baseMaterial: Material, materialVariant: string, color: Color3): ()` and `Terrain:ResetMaterialSlot(slotIndex: int): ()` have `Security: None`, `Capabilities: Environment` and thread safety Unsafe. `Terrain:IsMaterialSlotInvalid(slotIndex: int): bool` is `RobloxScriptSecurity`, so a game script is denied it.

- **Slots** (creator-docs): 0 is Air and 1 is Water, neither configurable.
  2 to 22 hold the default terrain materials.
  23 to 63 are free for custom materials.
- **Get**: returns the slot's base Material, MaterialVariant name (empty when none) and Color3 tint.
  For a slot that was never set or was cleared it returns no values at all, not one nil, so `select('#', ...)` is 0 (measured).
  Outside 0 to 63 it raises `slotIndex is out of range` (measured).
- **Set** (measured errors): outside 0 to 63 is `slotIndex is out of range`, slots 0 and 1 are `Air and water slots cannot be set`, Air or Water as the base is `Custom air and water slots cannot be set`, any other material the terrain has no texture for is `baseMaterial is not a terrain material`, and a non-empty variant name no `MaterialVariant` of that base material has in `MaterialService` is `MaterialVariant '<name>' not found for the specified base material`.
- **Reset** (measured errors): outside 0 to 63 is `slotIndex is out of range`, and slots 0 and 1 are `Air and water slots cannot be reset`.
  Afterwards Get returns no values, and voxels that still name the slot render an invalid-material indicator.

## What Rook does

Slots live per Terrain in the Lua runtime (`rook-lua-space/src/api/methods/terrain/slots.rs`), not in the voxel grid or the DOM.

- Slots 0 to 22 read from what the engine already has: the grid's material list (`TerrainMaterial`) and the Terrain's `MaterialColors` property.
  Slot 2 is Grass with the current Grass color, and `SetMaterialColor` changes what Get reports.
- Slots 23 to 63 return no values until a script sets them.
- `slotIndex` is cast as Roblox casts `int`: numbers and numeric strings round to nearest with ties away from zero (`0.49` is 0, `0.5` is 1, `2.5` is 3, `63.49` is 63, `-0.5` and `63.5` are out of range), booleans become 1 and 0, and a non-numeric string or a table raises `Unable to cast ... to int` (all measured for Get).
- Set keeps the Material, variant name and color for that Terrain, and Get returns a fresh copy.
  Reset drops the entry and marks the slot freed.
- A variant name is looked up exactly as `MaterialService:GetMaterialVariant` does: the first MaterialVariant among the service's descendants with that name and base material (Inference: the creator-docs page says "exists for baseMaterial in MaterialService" without saying descendants).
- Two Terrain instances have separate slots.
- A server sends its clients each slot a script sets or frees, and a client that joins later gets all of them.
  A client's own Set or Reset stays on that client (Inference).

## Limits

- **No custom voxel storage**: `SmoothGrid` holds only the 23 grid materials, so `WriteVoxelChannels` with a `SolidMaterialIndex` of 23 to 63 still fails even after `SetMaterialSlot` configures it.
  A script can configure and read such a slot, but no voxel can use it.
- **No restyle**: changing a default slot (2 to 22) with Set changes what Get reports but not what the renderer draws or what `ReadVoxels` reports, because voxels store the grid's material, not the slot.
- **No paint-back**: Reset of a default slot does not turn its terrain purple; the grid still holds the material.
- **Not saved**: a saved place does not hold the slot table, because Roblox's own storage format for it is unknown.
- **Order of checks**: a call with several faults at once was not measured, so which error comes first is Inference.

## Evidence

For BE-541, a follow-up of BE-110, whose scope listed `Terrain:GetMaterialSlot`, `Terrain:SetMaterialSlot` and `Terrain:ResetMaterialSlot` as unimplemented before this change.
BE-543 then replayed the two Studio 0.751.0.7511598 captures and corrected Get's empty-slot arity, index casts and range error.

`cargo test --offline --locked -j 3 -p rook-engine --lib terrain` passed 15 tests, including the six in `crates/rook-engine/src/tests/terrain/slots.rs`:

- defaults for slots 0, 1, 2 and 22 from the grid and `MaterialColors`, a color change seen by Get, a Set/Get/Reset round trip on slot 23, a MaterialVariant on slot 24, and a restyled then reset slot 2.
- refusals for index -1, 64, a missing index and a table on Get; for slots 0, 1 and 64, Air, Water, a non-terrain material, an unknown variant, a variant of another base material and a non-Color3 tint on Set; and for slots 0, 1 and 64 on Reset, with the earlier state unchanged.
- two Terrain instances keeping independent slots and colors.
- `material_slots_report_studio_errors` replays the captured Set and Reset errors, and `material_slots_replicate_from_the_server` checks a present and a late client.
- a replay of `probes/terrain`: 0 to 22 return three values, 23 to 63 return none, -1 and 64 raise `slotIndex is out of range`, 2.5 reads Slate, 3.9 reads Concrete, `"bad"` raises `Unable to cast string to int`, false reads Air and a missing index raises `Argument 1 missing or nil`.
- a replay of `probes/rounding`: the rounding, range and string/boolean cases above.
- `IsMaterialSlotInvalid` and `FillBlockSlot` still denied to game scripts.
