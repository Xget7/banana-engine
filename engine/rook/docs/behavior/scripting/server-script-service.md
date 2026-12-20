# ServerScriptService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

## Identity and access

Creator-docs mark `ServerScriptService` NotCreatable, Service and
NotReplicated.
Rook creates it as a default DataModel service:

- `game:GetService("ServerScriptService")` and `game.ServerScriptService`
  return the same instance named `ServerScriptService`; `ClassName`,
  `IsA("Instance")` and `IsA("ServerScriptService")` match.
- `Instance.new("ServerScriptService")` raises
  `Unable to create an Instance of type "ServerScriptService"`.
- Its `Parent` is locked to the DataModel; assigning another parent raises
  the locked-Parent error.
- Children live on the server only. `rook-net`'s replication visibility skips
  classes whose reflection flags say NotReplicated, so clients do not receive
  the service's contents.
  Scripts under it run when enabled and not
  disabled, the normal running-scripts rule.

## LoadStringEnabled

Creator-docs list `ServerScriptService.LoadStringEnabled` as boolean,
ReadWrite, security None, capability Basic, serialized with the place, and
default false.
The pinned 0.744 reflection database marks it non-scriptable;
Rook treats it as a documented late scriptable property like three StarterGui
switches, so scripts can read and write it.

- Reads return a boolean defaulting to `false`.
  Writes use the normal boolean
  coercion (truthiness: nil and false are false; strings, tables and numbers
  are true); assigning the current value fires no signal.
- `GetPropertyChangedSignal("LoadStringEnabled")` and `Changed` fire on a
  real change; the signal handlers see the updated `loadstring` availability.
- `ResetPropertyToDefault("LoadStringEnabled")` returns it to false and
  turns `loadstring` off.

## The loadstring global

Creator-docs say `loadstring` is disabled by default, toggled by
`ServerScriptService.LoadStringEnabled`, and available only on the server.
Rook keeps the original Luau function in the Lua registry and installs or
removes the global from that setting:

- A fresh DataModel has no `loadstring` global (it reads as nil), and a
  client DataModel never enables it, even if a local script writes the
  property true.
- A server script setting the property true makes `loadstring` callable
  immediately; setting it false makes it nil again.
  Engine host writes,
  `DataModel:set_property` on that property, and `DataModel::start` also sync
  the global; a place loaded with `LoadStringEnabled = true` passes it
  through DataModel construction.
- `loadstring(source, chunkname?)` returns the compiled function on success.
  On a syntax error it returns `nil` followed by the error message string,
  following the Creator Hub LuaGlobals contract instead of letting raw Luau
  raise.
- Offline tests cover default false, scripted enable/disable, ResetProperty
  and host-set enable in the engine, client denial, argument/return shapes
  and the server DataModel script path.

## Limits and inference

The following are `Inference`, not Studio measurements: exact Studio error
wording, whether Studio lets `Existing` scripts capture loadstring before it
is disabled, and the environment a loaded chunk inherits (Rook's wrapper
calls Luau's original `loadstring`).
Per-script `Capabilities`/`Sandboxed`
restrictions (for example `LoadString`) are not modeled here, so every server
script sees `loadstring` when the service property is true.
Direct DOM writes
made outside scripts sync at `DataModel::start` or `DataModel::set_property`,
not on the raw DOM call itself.
WASM builds were not tested for this slice.
