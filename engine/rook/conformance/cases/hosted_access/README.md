# Hosted access conformance

Cases that pin down who may call privileged and hosted Roblox services, and
what an unsupported caller sees instead.
They are headless: no GUI, no input
beyond a bare client context, no network, and no hosted write leaves the
machine.
None of them has an expected baseline yet; each records an
`observed/` trace until someone records it in Studio.

## Contexts

A feature can be inaccessible for four different reasons.
Each case names the
one it exercises, and the trace says which one answered.

| Context | How a case reaches it | How the trace shows it |
| --- | --- | --- |
| Game server | Any case without a directive runs on the server DataModel. | `context.luau`: `server true`, `client false` |
| Local script | `--! client` runs the case on the first player's client DataModel. | `client true`, `server false` |
| Studio plugin | Not reachable from a conformance case: a playtest script never has plugin identity. | Unresolved here; a plugin run in Studio is the only evidence. |
| External platform call | A hosted member with a web endpoint configured. These cases never configure one. | The member either answers from the session or raises; no request is sent. |

`RunService:IsStudio()` is false in a Rook session and true when the same case
is recorded in Studio. `IsRunMode()` and `IsEdit()` are both false in Rook, so
they do not distinguish a playtest from an edit session here.

## Cases

| Case | Covers |
| --- | --- |
| `context.luau` | The identity flags and the service singletons that exist in a server session. |
| `service_creation.luau` | A service is a locked child of the DataModel: `GetService`/`FindService` work, `Instance.new` and reparenting do not. |
| `client_hosted_denied.luau` | DataStore, MemoryStore, Messaging and Config service-level members on a local script; each must be refused with the service's own text. |
| `client_http_and_privileged.luau` | HTTP helpers versus script HTTP, the privileged HTTP primitives, and hosted members that answer locally on a client. |
| `server_http_refused.luau` | `HttpService:GetAsync`, `PostAsync` and `RequestAsync` refused on a server; JSON, GUID and URL encoding still work. |
| `server_privileged_members.luau` | RobloxScript, Plugin and LocalUser members across services, denied by capability on a game server. |
| `server_hosted_local.luau` | DataStore, MemoryStore, Messaging and Config answering from the session on a server, with no external write. |
| `server_unavailable.luau` | Hosted members Rook does not implement: each must raise explicitly, never answer nil. |

## Reading a trace

Each line is `label OK ...` or `label ERR <message>`.
A **silent success** is an
`OK` for a member the pinned member database marks restricted (any security
other than `None`), or an `OK` for a hosted member in a client context, or a
nil or empty answer where an unavailable-service error is required.
The
member database is `crates/rook-reflection/data/members.json`; the engine's
web-backed members and their local answers are listed in
[web endpoints](../../../docs/design/web-endpoints.md).

Error text keeps the engine's message after dropping the `file:line:` prefix.
Do not add expectations by copying an observed trace.

## Running

With a built xtask that has `--observe`:

```sh
cargo xtask conformance run --filter hosted_access --observe
```

An older xtask without `--observe` skips cases that have no expectation.
To
run them anyway, point `--dir` at a private copy of `cases/` plus placeholder
`expected/` files, then delete the copy; never commit the placeholders.

Recording in Studio would need a real playtest and is not part of this set.

## Measured results

On 2026-12-20, with the xtask built on 2026-12-19, no web endpoints and the
pinned 0.744 member database:

- Every privileged member probed was denied by capability, for example
  `HttpRbxApiService:GetAsync` and `HttpService:RequestInternal` with
  `RobloxScript`, and `ScriptContext:SetTimeout` and `Players:Chat` with
  `Plugin`.
- Every hosted service member probed on a client raised
  `InvalidClientAccess: <Service> must be called from server.`
- Script HTTP on both sides raised `Http requests are not enabled.` and the
  local JSON, GUID and URL helpers still worked.
- DataStore, MemoryStore, Messaging and Config round-tripped values inside the
  server session only.
  Messaging delivered a published payload locally.
- Unimplemented hosted members raised `<Class>:<Member> is not implemented in
  Rook yet`.
- No silent success appeared in this set.

Since 2026-12-22 the GroupService, BadgeService and MarketplaceService rows of
`server_unavailable.luau` raise `<Class>:<Member> requires Roblox web services
and is not available offline`.

## Unresolved

- Studio plugin identity: which members a plugin reaches, and the denial a
  game script sees for the same member, need a Studio plugin run.
- The client wording for script HTTP: Rook reports the same "not enabled"
  refusal on a client as on a server, not a client-access error.
- Local defaults for users, marketplace, badges and policy on a client have
  no Studio baseline.
- `MemoryStoreHashMap:SetAsync` and `RemoveAsync` returned `false` where the
  published signature is `()`.
  This is a return-value mismatch, not a
  permission boundary, and needs Studio evidence.
