# Spawning and teams

Checked against Studio 0.744 on 2026-10-26.

Where characters appear, which team players are on, and respawning:
`rook_lua`'s `characters::spawning` and `rook_engine`'s session host.
Measured in a Baseplate playtest by respawning one player with
`LoadCharacter` under each condition; the conformance cases
`characters/spawn_choice` and `characters/team_properties` record it.

## The spawn

- A player may spawn on enabled SpawnLocations in Workspace that are
  `Neutral`, and, when on a team, on those of its team's `TeamColor`
  (creator-docs). A neutral player never uses a team's spawn (measured:
  with only a team spawn, a neutral player spawned as with none).
  Rook picks one of them at random (creator-docs; its own generator, so
  runs repeat).
- Players appear anywhere on the spawn's top up to 1 stud from its edges
  when what is left after that margin is more than 36 square studs, and
  at its center otherwise: centered on 6x6, 8x8, 10x6, 11x6, 16x4, 14x5,
  17.5x4 and 36x2, scattered on 8.4x8, 7x10, 12x6, 10x10 and larger
  (measured in Studio 0.751, probes `members-spawn*`; 36 is the limit
  that fits every size measured).
- The root part appears 0.01 studs above standing height: the body's
  lowest point 0.01 above the spawn's top (measured: 4.0175 over a top at
  1 for an avatar whose root stands 3.0075 above its feet, then settling
  at 4.0075). One playtest spawned a player on a 6-stud team spawn half a
  stud lower, in the spawn, and it was pushed out; Rook doesn't.
- With no spawn the player may use (none, only disabled ones, or only
  other teams'), feet appear 100 studs above the origin (measured:
  root at (0, 103.0175, 0)), and the character falls.
- A part sitting on the spawn: Studio put the character inside it and
  physics pushed it out on top. Rook raises it clear of colliding parts
  in its box at once (the outcome Studio settled to).
- Spawns anywhere under Workspace count (one inside a Model did), and
  none outside it (one in ReplicatedStorage didn't).
- The character faces the way its spawn does (measured: a spawn turned
  90° turned the character with it). Inference: a tilted spawn's way,
  kept level.
- A spawn with a `Duration` gives the new character a ForceField for that
  many seconds (creator-docs; measured: the default 10 gave one, 0 none).

Each spawned Humanoid takes `StarterPlayer.CharacterBreakJointsOnDeath` as
its `BreakJointsOnDeath`; changing the setting leaves living characters as
they are (measured in Studio Play on 2026-12-25).

## Teams

- A player joins with `Neutral` true and `TeamColor` White (measured in
  Studio 0.747, in a place with no teams).
- A joining player goes on the `AutoAssignable` team with the fewest
  players, the first such team in Teams on a tie (creator-docs for the
  fewest; the tie rule is Inference, as balancing needs several players
  in Studio, M10). With no such team, the player stays neutral.
- A player's team follows its `TeamColor`: unless `Neutral`, it's on the
  first team in Teams of that color. Measured, setting each in turn:
  - `Team` sets `TeamColor` to the team's and `Neutral` false; set to the
    second of two teams of one color, the player is on the first.
  - `TeamColor` joins the first team of that color; a color no team has
    leaves the player on no team with `Neutral` as it was (false).
  - `Neutral` true leaves the team, keeping `TeamColor`; false joins the
    first team of `TeamColor` again.
  - A team recolored loses its players (they keep their color, on no
    team, until a team has it); a team taken out of Teams hands them to
    the next of their color, and a destroyed one leaves them on none.
    Rook moves them once a frame, before scripts resume (Inference: the
    cases read it a frame later).
- `Team.PlayerAdded` fires when a player's `Team` becomes that team with `Neutral` false, and `Team.PlayerRemoved` when the player turns neutral, joins another team or leaves the game (creator-docs, not measured).
  Every way of changing teams above fires them, the old team's `PlayerRemoved` before the new team's `PlayerAdded` (Inference).
- `Team:GetPlayers()` lists the players on it, and errors for a team not
  in Teams. The order of the Changed signals these fire isn't followed
  (Studio fires `TeamColor` twice on joining a team).
- `Teams:RebalanceTeams()` moves nobody, fires nothing, returns nothing and
  ignores extra arguments, with uneven, neutral and non auto assignable
  players on two or three teams (measured in Studio 0.751 with three clients,
  set `multi-client/rebalance`, and with one player, set `rebalance-one`).
- Touching a non-neutral SpawnLocation with `AllowTeamChangeOnTouch`
  puts the character's player on the spawn's team (creator-docs; on the
  server, where touches of a client's character are seen).

## Respawning

When a player's Humanoid's health reaches 0, `Died` fires on the server
and, with `Players.CharacterAutoLoads`, the player respawns
`Players.RespawnTime` later (measured: the new character came 5.3 s
after Died with the default 5; Rook takes exactly `RespawnTime`). The
client fires `Died` when a replicated update takes a Humanoid in Workspace
from positive health to zero.
A second zero does not fire it again.

A client also fires `Died` for a Humanoid it simulates itself.
While that Humanoid's root part is anchored, the client holds the death: the state and collisions stay until the root is unanchored, while the server kills an anchored Humanoid at once (measured, `studio-queue-7/characters`, `anchored_death`).

On 2026-12-21, two Studio 0.751.0.7511598 Play sessions each ran two
server-driven deaths.
Both sides observed one `Died`, `CharacterRemoving`
and `CharacterAdded` in that order for each cycle.
Each new character
had 100 health and the client camera followed its new Humanoid.
Rook repeated those observations in the WASM client and server.
This check does not cover joint breakage on death, regeneration or a
client changing health locally.

A load fires `CharacterRemoving` with the old character still in Workspace and unparents it.
The old character and its Tools are kept until the player's next load, which destroys them before its own `CharacterRemoving`, or until the player leaves (measured in Studio 0.751.0.7511598: `Destroying` does not fire on the replaced character within a second).
`CharacterAdded` is queued before the `Character` changed signal.
A server script's write of `Player.Character` runs the same order: `CharacterRemoving` with the old model current and parented, the old model unparented but not destroyed, `CharacterAdded`, then the changed signal, and writing the current model does nothing (measured in Studio 0.751.0.7511605, two sessions, set `be106-assign`).
A handler that writes `Character` again runs its write in full inside the outer one, which then finishes with its own model.

### Joint release on death

On 2026-12-21, two runs per case in Studio 0.751.0.7511598 showed that
a free classic rig lost its Motor6Ds and Weld by the Died callback.
The WeldConstraint stayed parented with Enabled false.
The head became
collidable.
With BreakJointsOnDeath false, the assembly remained intact.
An anchored root also kept the joints, even though Died fired.
Rook tests these cases with a synthetic NPC and a respawning player.

The Studio player rig used 15 AnimationConstraints.
All 15 were present
inside Died and gone one second later.
Its 14 BallSocketConstraints and
three RigidConstraints remained.
With breaking disabled all 15 survived.
Rook uses classic motors for its generated rigs.
Their release does not
reproduce modern constraint timing or the exact trajectory of each limb.

A dead player's body keeps releasing its joints. A `Weld` or `Motor6D`
made in it after death, also one between two parts that are no limbs, is
gone at the next frame, a `WeldConstraint` is disabled and a
`BallSocketConstraint` stays. So a dead R15 character that equips a Tool
fires `Equipped` and loses the grip at once, and a dead R6 one, without
its `Right Shoulder`, fires nothing (measured 0.751.0.7511598, sets
`be029-deadjoint` and `be029-deadequip`).

An NPC's joints go on the server only while the server simulates its root.
While a player owns it, by `SetNetworkOwner` or automatically, the server
keeps them and that player's client releases its own copy. An `Instance.new`
rig, one from `CreateHumanoidModelFromDescription` and a clone of a player's
character, R6 and R15, and `Health = 0`, `TakeDamage` and `BreakJoints` all
follow the owner (measured 0.751.0.7511598, two sessions, set
`be029-npcdeath`). What other players' clients see is unmeasured. Rook hands
no loose assembly to a nearby player yet ([ownership](../physics/ownership.md)),
so only an explicit owner keeps the joints there.

## Health at zero before the first step

A Humanoid whose `Health` is already 0 or less at the first physics step it is
in Workspace does not die from it: no `Died`, `GetState` reads `Running` and
`Health` reads what was written. Its other states go on as usual (`Freefall` in
the air). A later `Health = 0` or `TakeDamage` changes
nothing either. It can die again once `Health` has been above 0, and
`BreakJoints` or `ChangeState(Dead)` still kill it. A write after one physics
step kills as usual. A player's character follows the same rule, and its
regeneration brings `Health` to 1 a second later, so the next `Health = 0`
kills it (measured 0.751.0.7511598, sets `be029-npcdeath` and
`be029-earlydeath`).

`TakeDamage` does not clamp a Humanoid that has not been alive at a physics
step: before its first step it reads -900 after `TakeDamage(1000)`, and one born
at zero goes further below with each later call. In Studio `ChangeState(Dead)` called in
the frame of parenting kills a moment later, and so does Rook (set `be029-earlydeath`). Whether such a
Humanoid can walk or jump is unmeasured.

## Health regeneration

A player's character gets a server `Script` named `Health`, read from the client packages (`avatar/scripts/humanoidHealthRegenScript.rbxmx`); an NPC gets none.
It adds 1% of `MaxHealth` each second, the first a second after the damage, up to `MaxHealth`.
A child of that name from StarterCharacterScripts takes its place, whatever its class, even an empty one.
It keeps running while the Humanoid is dead: each second `Health` reads 1 and is set back to 0 (measured, set `health-regen`).
Without the packages Rook gives no script and characters don't regenerate.

## RespawnLocation

Measured in Studio 0.751 with the probe set `noop-spawn`. A player spawns at its
`RespawnLocation` every time it may use that spawn. While the spawn is disabled,
belongs to a team the player is not on, or is outside Workspace, the player
spawns as without it. A part that is no SpawnLocation is refused, and destroying
the spawn leaves the property set.

## A character that replaces another

On the server a player's new character that replaces an earlier one fires `StateChanged(Running, FallingDown)` before the simulation of the frame after it arrives and `StateChanged(FallingDown, Running)` 4 to 5 frames later (Rook: 4), with the limbs colliding in between; the client sees only `StateChanged(RunningNoPhysics, Running)` (measured, sets `player-states`, `limb-respawn`, `limb-npc`).

## A death the client causes

A client that sets its character's `Health` to 0, calls `BreakJoints` or `ChangeState(Dead)` dies on the server one frame later: `Health` 0, `Died`, `StateChanged(Running, Dead)` and the usual respawn.
Any other `Health` write by the client stays on the client (measured, set `player-states`).
The server also sees the owner's state changes one frame later, `GetState` reading each; a jump off a `Seat` reaches it without `Jumping` (measured, set `player-states`).
Sitting down is the exception: the server, which makes the weld, reads `Seated` before the client says so (measured, the same set).
Rook sends each change in `ToServer::HumanoidState`, which the server accepts for the sender's own character within the client's action budget; `Dead` is the death above.

## Losing the neck

With `RequiresNeck` on, a Humanoid dies at the end of the frame its head loses its neck (measured, set `neck-break`).
An R15 neck is a `Motor6D` or `AnimationConstraint` between `Head` and `UpperTorso`: destroying it or clearing a `Part0` kills, a `WeldConstraint` put in its place does not save it, and disabling it does not kill.
An R6 neck is any joint between `Head` and `Torso`: disabling it kills, a `WeldConstraint` in its place does not.
Destroying the root joint, replacing the neck within a frame, or moving the model out of Workspace and back kills neither.
