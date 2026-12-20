# 2D particle emitters

Checked against the local Creator Hub snapshot (2026-12-18) and Rook's reflection
database 0.744.0.7441077.

## What Roblox documents

**ParticleEmitter2D draws 2D particles for a `GuiObject`** (creator-docs): it
must be parented to one, such as a ScreenGui, SurfaceGui or BillboardGui, and
its particles spawn from the parent's top layer, above its strokes and inset
shadows.
It emits on its own while `Enabled` with a non-zero `Rate`, or on
demand through `Emit`.

| Member | Signature | Notes |
|---|---|---|
| `Emit` | `(particleCount?: int): ()` | `16` when not given; emits that many particles at once |
| `Clear` | `(): ()` | Removes the particles emitted so far, by `Rate` or `Emit` |

Both are `Security: None`, `Thread Safety: Unsafe` and `Capabilities: Basic`.

**Its units are offset units**, the pixel part of a `UDim2` (creator-docs):
`Size`, `Speed` and `Acceleration` use them, while `EmissionOffset` and
`EmissionSpread` are fractions of the parent's size.

**`LightInfluence` is a float from 0 to 1** (creator-docs): 0 keeps a
particle's full brightness, 1 lets the environment's light reach it.
It only
shows in world space, on a SurfaceGui or BillboardGui that isn't always on
top; in a ScreenGui or an always-on-top GUI it has no visible effect.

## Rook's fit

`ParticleEmitter2D` is a data-only class: it is created and its listed
properties are stored and read like any other instance's.

`Emit(count)` and `Clear()` are native, and append the same `EffectCall` a
`ParticleEmitter` does (`crates/rook-lua/src/api/methods/effects.rs`):
`Emit(u32)` with 16 by default, fractions rounded down and a negative count
emitting nothing (Inference, from ParticleEmitter's behavior), and `Clear`.
A count that isn't a number is refused with
`invalid argument #1 to 'Emit' (number expected, got boolean)`.
A server
script's calls reach each client the way other effect calls do.

**Nothing draws them yet**: the GUI renderer has no 2D particle pass and the
effect cache has no `ParticleEmitter2D` slot, so the recorded calls change no
pixels.
This is a limit of the current renderer, not a render standing in for
one.

**`LightInfluence` is not available**: the 0.744 reflection database has no
such property on `ParticleEmitter2D`, so a script that reads or writes it gets
`LightInfluence is not a valid member of ParticleEmitter2D`.
The property is in
the Creator Hub documentation but not in the pinned API data; implementing it
needs a reflection update from a newer Full-API-Dump (`cargo xtask gen-api`)
and no binding was fabricated for it.

## Method

- Grounded with `node scripts/roblox-docs/app.mjs ground ParticleEmitter2D:Clear ParticleEmitter2D:Emit ParticleEmitter2D.LightInfluence`
  from `engine-api/classes/ParticleEmitter2D.md` (sha256 `4e8e4c70…1a246b8`).
- The member table came from the `game_api_inventory` test in `rook-lua`
  (reflection `0.744.0.7441077`, identity `game`).
- Behavior is tested in `rook-lua/src/tests/effects.rs` (calls and argument
  errors) and `rook-engine/src/tests/effects/calls.rs` (replication to a
  client).
