# Member lookup

Checked against Studio 0.747 on 2026-11-11, in conformance case
`instance/lowercase_members`, on a playtest server and client.

Code: `get_member` and `capitalized_member` in
`rook-lua/src/api/instance/lookup.rs`.

## Lowercase first letters

`inst.key` looks for, in order:

1. a member named `key`, including the deprecated lowercase members the
   API lists (`brickColor`, `findFirstChild`, `keyDown`);
2. a child named `key`;
3. a member named `key` with its first letter capitalized, whatever its
   kind: property (`mouse.x`, `label.textSize`, `part.cFrame`), method
   (`part:isA`) or event (`run.renderStepped`, `part.touched`).

Only the first letter changes: `aNCHORED` and `viewsizeX` are errors, and
`part.foo` doesn't reach a child named `Foo`. A child named `name` beats
`part.name`; a child named `Anchored` doesn't beat `part.Anchored`.

Writes never fall back: `part.anchored = true` errors
`anchored is not a valid member of Part "Part"`, while
`part.brickColor = ...` works because the API lists `brickColor`.

Old game scripts and Roblox's own CoreScripts both rely on the read
fallback (`RunService.renderStepped`, `.name`,
`RbxAnalyticsService:setRBXEventStream`).

## A colon call of what is not a method

`part:Anchored()`, `part:Touched()` or `folder:Kid()` raises
`Anchored is not a valid member of Part "Part"` (and so for any property,
event or child), while `part.Anchored()` is Luau's
`attempt to call a boolean value` (measured in Studio 0.751 Play, probe
`parts-namecall`).

## Calling a member function

A member function read from one instance can be called with another as
`self` only if it is of the class that declares the member. Anything
else, an instance of another class included, raises `Expected ':' not '.'
calling member function <name>`, as a missing `self` does, before the
member casts its arguments. Confirmed in Studio 0.748 on 2026-11-23, on a
playtest server and client: `Player:Kick` and `Player:GetJoinData` called
with Workspace, Players or nil, and `Player:GetRankInGroup` called with
Workspace. Code: `own_class` in `rook-lua/src/api/instance/calls.rs`.

## ServiceAdded

`game.ServiceAdded` fires with a service when `GetService` first makes it
(measured in Studio 0.751 with the probe set `noop-events`).

The services that a script finds with `FindService` before anything asks for
them are there from the start: `FindService` answers with them on the side
that has them and `ServiceAdded` stays silent for them. The list for each side,
with the Studio version it was measured on (probe set `service-start`), is
`rook-reflection/data/services-at-start.json`. `UserSettings` is not measured.

## IsLoaded

On a Studio Play server `game:IsLoaded()` stays false and `Loaded` never fires.
On a client it is already true when a script starts (measured in Studio 0.751
with the probe set `runtime-loaded`).
