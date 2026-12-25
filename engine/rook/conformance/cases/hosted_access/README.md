# Hosted access conformance

Cases that pin down who may call privileged and hosted Roblox services, and
what an unsupported caller sees instead.
They are headless: no GUI, no input
beyond a bare client context, no network, and no hosted write leaves the
machine.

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

## Cases

| Case | Covers | Baseline |
| --- | --- | --- |
| `context.luau` | The side and run-mode flags, and the service singletons of a server session. | Studio 0.751 |
| `service_creation.luau` | A service is a locked child of the DataModel: `GetService`/`FindService` work, `Instance.new` and reparenting do not. | Studio 0.751 |
| `server_privileged_members.luau` | Members behind a capability, called without arguments from a game server. | Studio 0.751 |
| `client_http_and_privileged.luau` | The local HTTP helpers and the privileged primitives on a local script. | Studio 0.751 |
| `server_http_refused.luau` | `HttpService:GetAsync`, `PostAsync` and `RequestAsync` refused on a server. | None: no HTTP call is recorded here |
| `server_unavailable.luau` | Hosted members Rook does not implement: each raises, never answers nil. | None: each call reaches Roblox |

`RunService:IsStudio()` is true in Studio and false in Rook, so no case records it.

Client refusals of DataStore, MemoryStore, Messaging and Config, and their server answers, are measured by the published-place storage set and held by the tests of `api/methods/web`, so no case repeats them.

A call that could send a request, open a prompt or change anything is made without arguments, and only where its capability refuses it first or it raises for the missing argument.

## Running

```sh
cargo xtask conformance run --filter hosted_access
```
