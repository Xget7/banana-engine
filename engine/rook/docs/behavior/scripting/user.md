# User

Checked against Studio 0.751 on 2026-12-21.

`User` names an account within one experience.
The value lives in `crates/rook-lua/src/types/user.rs`.
The Creator Hub pages are
[User](https://create.roblox.com/docs/en-us/reference/engine/datatypes/User)
(local copy SHA-256
`c87eb930aaeea1748da38faa904c64ccfcfd508df6bdfc3b6fff65d05d1f66f8`) and
[Player.User](https://create.roblox.com/docs/en-us/reference/engine/classes/Player)
(local copy SHA-256
`96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`),
both from the 2026-12-18 snapshot.

## What Studio measured

Two local Play sessions in Studio 0.751.0.7511598 gave the same rows on the server and the client.
Banana Harness keeps them in `out/relay-coverage/qual21-logs/studio1` and `studio2`, and the comparison in `qual22-user`.

- `typeof(User)` is `table` and `typeof(player.User)` is `User`.
- `User.fromId` accepts 0, the local player's ID and 123.
- `LogService:GetLogHistoryAsync` answers each of those values, and `player.User`, with `RemoteLogsUnavailable` and does not yield.

Two further pairs of Play sessions in Join13 on the same build exercised
synthetic values on both sides.
The harness stores the traces under
`out/relay-coverage/qual22-user/local` and `extra`.
Each probe repeated
exactly.
An unpublished place gave domain ID 0.
IDs 0, 1, 42, 256, 65537
and -1 round-tripped.
Equal IDs in the same domain compared equal.

`tostring(user)` and `user:ToString()` produced the same reversible string.
Treat it as identifying data.
The inferred layout is `U1.` followed by
unpadded URL-safe Base64 of a domain byte and two big-endian 64-bit
integers, domain ID then user ID.
Studio accepted a synthetic experience
with domain ID 7001, accepted a padded sample and rejected malformed
inputs.
It listed Experience, Group, OAuth and Global in that order.
Of the four tags, only Experience and OAuth decoded for the test payloads.
This checks local values only.
No account lookup or authorization occurs.

## Members

| Member | Rook | Source |
| --- | --- | --- |
| `User.fromId(id)` | A User in the current experience | Creator Hub |
| `Id` | The effective user ID, equal to `Player.UserId` | Creator Hub |
| `DomainType` | The `Enum.DomainType` item with value 1 | Creator Hub |
| `DomainId` | `game.GameId`, 0 in a place with no universe | Creator Hub and local Play |
| `==` | Same ID, domain type and domain ID | Same-domain Play checks, cross-domain inference |
| `tostring` | Same as `User:ToString()` | Play |
| Any other key | `Name is not a valid member of User` | Inference |

`User.fromId` drops a fraction and accepts negative numbers, as the measured numeric arguments of `GetLogHistoryAsync` do (Inference for `fromId` itself).
A missing or non-numeric argument raises Rook's usual argument errors.
NaN, infinities and numbers outside int64 raise `User.fromId expects a finite int64 user ID`, which is Rook's own wording.
The Creator Hub asks for an ID above the global range, but its example passes 1 and Studio accepted 0 and 123, so Rook checks no lower bound.

A User is built from local values only.
Making one contacts no service, checks no account and grants no access.
The effective ID and domain are available to the caller.

## Player.User

Each read builds the value from the player's `UserId`, on the server and on every client.
It comes before a child named `User`, and `player.user` reads it too ([member lookup](member-lookup.md)).
Assigning it raises `The current thread cannot write 'User' (lacking capability RobloxEngine)`, from the pinned reflection's write security.
The pinned reflection lists that security but not the property itself, so Rook adds the property in `api/instance`.

## Remotes

A User crosses a RemoteEvent or RemoteFunction in both directions, alone or inside a table, and a bindable event passes it too.
Local two-player Play sessions in Studio delivered it equal, with the same domain; the saved captures do not record the Studio version.
Rook also keeps the domain ID.
A User is data: the server's `player` argument, not a User the client sends, says who called.
Rook counts 18 bytes of a remote's payload for each User (Studio's size was not measured).

## Not implemented

- A User as the user ID argument of other methods, such as `Players:GetPlayerByUserId(player.User)`.
  The Creator Hub says they accept one, and Rook's still raise an argument error.
- A User as a dictionary key of a remote's table: Rook drops the entry.
  Studio's answer was not measured.
- `GetPropertyChangedSignal("User")`, which raises `User is not a valid property name.`
- Hosted domain operations and Group or Global string decoding.

## Tests

- `rook-lua`: `tests::scripting::user` and `tests::scripting::logging::user_values_keep_the_measured_remote_denials`.
- `rook-engine`: `tests::characters::player_user`.
