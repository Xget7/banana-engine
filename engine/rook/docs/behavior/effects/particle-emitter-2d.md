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
`ParticleEmitter` does (`crates/rook-lua-space/src/api/methods/effects.rs`):
`Emit(u32)` with 16 by default, fractions rounded down and a negative count
emitting nothing (Inference, from ParticleEmitter's behavior), and `Clear`.
A boolean counts as 0 or 1 and any other kind is refused with `Unable to cast string to int`.
A server
script's calls reach each client the way other effect calls do.

## What draws

`rook-gui` simulates and draws them (`crates/rook-gui/src/emitters.rs`),
as quads in the parent GuiObject's own GUI piece: over its background,
image, text and stroke, clipped as its children are, as creator-docs says
they spawn from its top layer.

- The engine hands the GUI the `ParticleEmitter2D` calls of a frame's
  `RenderChanges` (`crates/rook-scene/src/gui.rs`, `emitter_calls`), and
  `Runtime::sync_gui` gives it the DataModel clock before each layout.
- `Emit(n)` births `n` particles at once (at most 10,000 a call), even
  while `Enabled` is false; `Clear` drops them all.
  Calls apply in the
  order they were made: `Emit` then `Clear` in one frame leaves none,
  `Clear` then `Emit` leaves the burst.
- A particle's `Lifetime` is its own, chosen at birth (0 emits nothing).
  Each frame it ages by the frame time times `TimeScale` (0 to 1),
  moves by `v dt + ½ a dt²` with `Acceleration` on the parent's local
  axes, then its velocity takes the acceleration and `Drag`'s damping
  (halving every 1 / Drag seconds), and its `Rotation` turns by
  `RotSpeed`.
- Birth: `EmissionMode` BoundingBox spreads them anywhere in the parent's
  box plus `EmissionSpread` of its size; Point puts them in an ellipse of
  `EmissionSpread` of its size (Inference: evenly by area).
  Both sit
  `EmissionOffset` of the size from the parent's center.
  Speed is random
  between `Speed`'s two, along the parent's turned canvas up, turned by
  `EmissionAngle` plus a random `SpreadAngle` either way (Inference, as
  ParticleEmitter's).
- Drawing: a particle's square is 2 × `Size` across (`Size` is the half
  size), its width divided and height multiplied by 2^`Squash`, its color
  `Color` times `Brightness`, its opacity 1 − `Transparency`, all read at
  its share of its lifetime with `NumberSequence` envelopes chosen per
  particle. `TextureContent` is its image; with a texture that hasn't
  loaded it draws nothing, and with none it is a solid square. `ZIndex`
  orders the emitters under one parent.
- `LockedToParent` carries live particles with the parent's position and
  rotation; unlocked ones stay where they were born.
- An emitter destroyed or taken away drops its particles on the next
  frame and repaints its parent once.

## Checks

`crates/rook-gui/src/tests/emitters.rs` (12 tests, headless draw lists, no
GPU): a 3-particle burst draws 3 quads at the parent's center, 10 across
from a half size of 5, and nothing draws before `Emit`; particles live to
their lifetime and then stop repainting; `Clear` empties them; call order;
destroying the emitter takes its particles; `EmissionOffset` (1, 0) moves
birth 100 px right on a 100 px parent; Speed 10 carries a particle 5 px up
in 0.5 s; a Size sequence 2 to 6 draws 8 across at half life; Color and
Transparency at half life; `LockedToParent` follows a parent moved by
(20, 30); and negative controls (a call on a non-emitter, `Emit(0)`,
Lifetime 0, a texture that isn't loaded) draw nothing.
`crates/rook-scene/src/gui.rs` has a test that only a ParticleEmitter2D's
Emit/Clear calls are taken, and
`crates/rook-engine/src/tests/effects/calls.rs` one that a server script's
calls reach a client's render changes.

Run with `cargo test --offline --locked -j 3 -p rook-gui --lib`,
`-p rook-scene --lib`, `-p rook-engine --lib tests::effects` and
`-p rook-lua --lib tests::effects`.

## Limits

- Automatic emission from `Rate` while `Enabled` is not simulated: only
  `Emit` and `Clear` birth and drop particles.
- `Blend`'s additive mode is not represented: GUI quads blend in sRGB with
  alpha in the GUI pass.
  Flipbook properties are ignored for 2D particles.
- Direction and spread conventions (canvas up, clockwise, ±SpreadAngle)
  are Inferences with no Studio capture behind them.
- One `Emit` births at most 10,000 particles, with no frame-wide budget.
- There is no Studio comparison for the drawing (no GUI session was run).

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
- The member table came from the `game_api_inventory` test in `rook-engine`
  (reflection `0.744.0.7441077`, identity `game`).
- Behavior is tested in `rook-lua-space/src/tests/effects.rs` (calls and argument
  errors), `rook-engine/src/tests/effects/calls.rs` (replication to a
  client) and `rook-gui/src/tests/emitters.rs` (the draw list: burst,
  lifetime, cleanup, order, placement, motion, sequences and negative
  controls).
- The 2D simulation conventions are Inferences from the property
  descriptions, not Studio measurements: no GUI session was run, so the
  pixel result is unverified against Roblox.
