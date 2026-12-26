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
| Studio plugin | Not reachable: a case runs only as a `Script` or a `LocalScript`. | No trace. See [plugin context](#plugin-context). |
| External platform call | A hosted member with a web endpoint configured. These cases never configure one. | The member either answers from the session or raises; no request is sent. |

## Cases

Cases with a Studio expectation in `conformance/expected/hosted_access/`:

| Case | Covers | Baseline |
| --- | --- | --- |
| `context.luau` | The side and run-mode flags, and the service singletons of a server session. | Studio 0.751 |
| `service_creation.luau` | A service is a locked child of the DataModel: `GetService`/`FindService` work, `Instance.new` and reparenting do not. | Studio 0.751 |
| `server_privileged_members.luau` | Members behind a capability, and `HttpService:GetSecret`, from a game server. | Studio 0.751 |
| `client_http_and_privileged.luau` | The local HTTP helpers, `GetSecret` and the privileged primitives on a local script. | Studio 0.751 |

Cases that hold Rook's own refusals. No Studio session has recorded them, so their outcomes say nothing about Studio.
Each asserts the kind of denial (not available offline, not implemented, requests not enabled, game server only), not the whole message:

| Case | Covers |
| --- | --- |
| `server_unavailable.luau` | Hosted members Rook does not implement: each raises on a game server. |
| `client_unavailable.luau` | The same on a local script, where `AwardBadge` and `AwardBadgeAsync` return `false` instead. |
| `server_http_refused.luau` | `HttpService:GetAsync`, `PostAsync` and `RequestAsync` refused on a server. |
| `client_http_refused.luau` | The same three calls refused on a local script. |

`conformance run` compares only cases with an expectation, so it cannot fail on these four.
`check.sh` runs them, prints what each call answered, and fails on any other outcome, on a case that ran fewer or more calls than it lists, and on a case with neither an expectation nor an entry in its list:

```sh
conformance/cases/hosted_access/check.sh <path to a built xtask> [ROBLOX_PACKAGES]
```

It needs `bwrap` and runs the xtask with no network, an empty home directory, a cleared environment and write access to its own temporary folder only.
Without `bwrap` it runs nothing.

`UserHasBadgeAsync` raising for a positive user ID outside the session, and its answers for session players, are held by the tests of `api/methods/web`, so no case repeats them.

## Plugin context

A game script is refused plugin access: `GetService` gives nil for `PluginDebugService`, `PluginService`, `ScriptDebuggerService` and `Studio`, and `settings()` raises for lack of the `Plugin` capability.
Studio 0.751 measured this ([member access](../../../docs/behavior/scripting/member-access.md#studio-only-members)), and `rook-lua`'s `studio_only` tests hold Rook to it, so no case repeats it.

What a member does when a plugin calls it is not covered.
No case can run with plugin identity, and nothing here shows how Studio or Rook answers one.

`RunService:IsStudio()` is true in Studio and false in Rook, so no case records it.

Client refusals of DataStore, MemoryStore, Messaging and Config, and their server answers, are measured by the published-place storage set and held by the tests of `api/methods/web`, so no case repeats them.

In the cases with a Studio expectation, a call that could send a request, open a prompt or change anything is made without arguments, and only where its capability refuses it first or it raises for the missing argument.
The four Rook cases pass arguments, so run them with `check.sh`, which gives them no network.

## Running

The cases with a Studio expectation:

```sh
cargo xtask conformance run --filter hosted_access
```
