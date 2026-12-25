# ServerScriptService

The local Creator Hub snapshot and reflection 0.744.0.7441077 disagree
on script visibility.
Studio 0.751.0.7511598 supplied the read control.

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
  `Cannot change Parent of type ServerScriptService`.
- Children live on the server only. `rook-net`'s replication visibility skips
  classes whose reflection flags say NotReplicated, so clients do not receive
  the service's contents.
  Scripts under it run when enabled and not
  disabled, the normal running-scripts rule.

## LoadStringEnabled

Creator-docs list `ServerScriptService.LoadStringEnabled` as boolean,
ReadWrite, security None, capability Basic, serialized with the place, and
default false.
Two Glasswake-API Play runs on 2026-12-20 rejected reads by both
server and client game scripts with the invalid-member diagnostic.
The captures are in Banana Harness under
`out/relay-coverage/world-batches/local-denials` in the runtime probe.
Rook follows the pinned non-scriptable flag.
Its offline tests also
cover denied writes, reset and signal access.
Those diagnostics have
not been measured in Studio.

## The loadstring global

Creator-docs say `loadstring` is disabled by default, toggled by
`ServerScriptService.LoadStringEnabled`, and available only on the server.
Rook keeps the original Luau function in the Lua registry and picks the
global from that setting:

- While it is disabled the global is a function whose call raises
  `loadstring() is not available`, on server and client (measured in
  Studio 0.751.0.7511598 Play on 2026-12-22, harness `out/relay-coverage/member-rows`, probe
  `load_string`).
  A client DataModel never enables it.
- Engine host writes and DataModel startup synchronize the server global.
  Game scripts cannot enable it by assigning the property.
- `loadstring(source, chunkname?)` returns the compiled function on success.
  On a syntax error it returns `nil` followed by the error message string,
  following the Creator Hub LuaGlobals contract instead of letting raw Luau
  raise.
- Offline tests cover default false, script access denial
  and host-set enable in the engine, client denial, argument/return shapes
  and the server DataModel script path.

## Limits and inference

The following are `Inference`, not Studio measurements: untested error
wording, whether Studio lets `Existing` scripts capture loadstring before it
is disabled, and the environment a loaded chunk inherits (Rook's wrapper
calls Luau's original `loadstring`).
A sandboxed script also needs the `LoadString` capability to call `loadstring` (Inference, see [sandboxed scripts](member-access.md#sandboxed-scripts)).
Direct DOM writes
made outside scripts sync at `DataModel::start` or `DataModel::set_property`,
not on the raw DOM call itself.
WASM builds were not tested for this slice.
