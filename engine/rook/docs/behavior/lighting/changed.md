# LightingChanged

From Creator Hub's [Lighting](https://create.roblox.com/docs/en-us/reference/engine/classes/Lighting)
page, snapshot 2026-12-18, on 2026-12-19.
Nothing here was measured in Studio.

`Lighting.LightingChanged(skyChanged: boolean)` fires when a Lighting
property changes or a Sky is added to or removed from Lighting.
Its Security is None and its Capabilities are Environment, so an ordinary
game script can connect on the server or the client.
The page gives no execution-context restriction beyond that.

## The flag

- **`true`** when a Sky is added or removed, or when a Sky property other
  than `SkyboxOrientation` changes.
- **`false`** for Lighting property changes, Atmosphere property changes,
  and `SkyboxOrientation` changes.

`GlobalShadows`, `FogColor`, `FogStart` and `FogEnd` never fire it; the
page points to `Object.Changed` and `Object:GetPropertyChangedSignal()`
instead.

## What the page leaves open

- Whether adding or removing an Atmosphere fires.
  Rook fires nothing,
  since the page names only a Sky for the add and remove case
  (Inference).
- Whether a Sky nested below Lighting, rather than parented to it,
  counts.
  Rook counts only a direct child, where the renderer finds the
  Sky (`crates/rook-scene/src/lighting/sky.rs`) (Inference).
- The order against `Changed`.
  Rook fires `LightingChanged` first.
- Whether a write of the value already stored fires.
  Rook does not, as
  `Dom::set_property` records only a differing value.

## In Rook

`lighting_changed` in `crates/rook-lua/src/runtime/signal/expand.rs`
turns a journal entry into a `LightingChanged` firing when Lighting's
signal has connections:

- a property of Lighting other than the four excluded ones, with `false`;
- a property of a Sky or Atmosphere directly under Lighting, with `true`
  for a Sky other than `SkyboxOrientation` and `false` otherwise;
- a Sky moving directly into or out of Lighting, with `true`.

The `Parent` property entry a move records is skipped there, so a move
fires once.
`FireArgs::SkyChanged` carries the boolean, which
`crates/rook-lua/src/runtime/threads/firing.rs` converts to the handler's
argument.

Tests: `cargo test -p rook-lua-space --lib lighting`, the four
`lighting_changed_*` and `deferred_lighting_changed_*` cases, cover the
flag for Lighting, Sky and Atmosphere changes, the excluded properties,
no-op writes, a Sky's destroy, deferred delivery, disconnect (including a
pending invocation) and isolation from a nested Sky, Workspace and each
connection.
