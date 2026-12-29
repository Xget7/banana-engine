# Network ownership: who simulates an assembly

Checked against Studio 0.747 on 2026-11-15.

On Roblox each unanchored assembly is simulated by one machine, its network
owner: a player's client steps its physics and sends the result to the
server, or the server does (creator-docs "Network ownership"). A player's
client owns its character, and server scripts can hand any other assembly
to a player with `BasePart:SetNetworkOwner`, as games' draggers do so that
a force the client puts on the part moves it. `rook_lua`'s
`methods::ownership`, `rook_physics::ownership` and
`rook_physics::Authority`, and the session host's `Owned` and `Pose`
messages.

## In Studio

Measured in a Baseplate playtest (one player; server and client in one
process, so no real network delay).

The character:

- `HumanoidRootPart:GetNetworkOwner()` is the player, and
  `GetNetworkOwnershipAuto()` is true.
- A client moving its character with `CFrame` each Heartbeat: the server
  saw each position about 0.28 s later, and about one in four of the
  client's frames never reached it (the server got the moves at a lower
  rate, in order).
- The server's `Touched` fires for the character's parts against an
  anchored part, with the server's view of their positions at the time.
- A server script setting the character's root `CFrame` moves it on the
  owning client (it saw the move 35 ms later) and the client goes on
  simulating from there.

The API (Studio 0.747, 2026-11-15):

- `SetNetworkOwner(player)` makes that player the owner of the part's
  whole assembly: every part of it answers the player, and
  `GetNetworkOwnershipAuto()` turns false. `SetNetworkOwner(nil)`,
  `SetNetworkOwner()` and an Instance that isn't a Player (`workspace`)
  all give it to the server, also with automatic ownership off; a value
  that isn't an Instance is `Unable to cast value to Object`.
- `SetNetworkOwnershipAuto()` turns automatic ownership back on.
  Automatic ownership gives an unanchored assembly near a player's
  character to that player: one 6 studs away was the player's within half
  a second, one 400 studs away stayed the server's. A character's root set
  to the server and then back to automatic answered nil at once and the
  player half a second later.
- The setting belongs to the assembly as it was: welding another part on,
  breaking one of its welds, or anchoring a part of it and unanchoring it
  again puts the whole of it back to automatic at once. Moving the part
  out of Workspace and back keeps it.
- Errors, checked in this order: outside Workspace, on either side,
  `Can only call Network Ownership API on a part that is descendent of
  Workspace` (set `sweep-remotes`); on a client
  `Network Ownership API can only be called from the Server.`; for an anchored part or one welded to one,
  `Network Ownership API cannot be called on Anchored parts or parts
  welded to Anchored parts.`, `GetNetworkOwner` and
  `GetNetworkOwnershipAuto` included. `CanSetNetworkOwnership()` returns
  true, or false and that message, without raising.

## Mechanisms

Measured on Roblox's servers on 2026-12-13 (Open Cloud Luau execution, no players): an unanchored part A, and parts joined to it by a `Weld`, a `Motor`, a `Motor6D`, a `Rotate`, a `HingeConstraint` (and one hinged to that one), a `SpringConstraint`, a `RopeConstraint` and a `NoCollisionConstraint`, one beyond an anchored part hinged to A, and one alone.

- The welded part and those on the `Motor` and the `Motor6D` are in A's assembly.
  Those on the `Rotate`, the hinge, the spring and the rope are assemblies of their own.
- `A:SetNetworkOwner(owner)` sets all of them at once, the part hinged to the hinged one too: each answers the owner, with automatic ownership off.
  A setting is for the mechanism, every assembly that constraints and moving joints tie together.
- An `AlignPosition` between two attachments passes no setting: a setting stays on the part it was made on, and each side keeps its own (Studio 0.751, 2026-12-27).
  Unmeasured: the other mover constraints (Rook takes them to tie), and whether one joins a part to a character for automatic ownership (Rook takes it to).
- For automatic ownership an `AlignPosition` in `TwoAttachment` mode, not rigid and with a `Magnitude` limit, does not join a part to a character: at `MaxForce` 0, 1, 100 and 10000 the part went to the player it rested by, where a slack rope gave it to the character's (Studio 0.751, two players, 2026-12-27).
  No part moved, and the row at 10000 had its target at the part.
  Unmeasured: `RigidityEnabled`, `PerAxis` limits and `OneAttachment` mode (Rook joins all three).
- A `NoCollisionConstraint` ties nothing, and neither does an anchored part: the part beyond it kept automatic ownership.
- `SetNetworkOwnershipAuto()` on any part of the mechanism turns all of it back to automatic, and `SetNetworkOwner` on any part sets all of it.
- A new constraint from a set mechanism to a part that has no setting puts the whole of it back to automatic at once.
  Destroying a constraint keeps the setting on both sides, the part that was cut off included.
- A `BallSocketConstraint` or `RopeConstraint` that comes to tie two parts with the same setting, both one player's or both the server's, keeps it, and so does turning off and on again a `BallSocketConstraint` between parts already tied (Studio 0.751, 2026-12-27).
  Where one side has a setting and the other another or none, both go back to automatic, two players' settings in either order among them.
  A third part with another setting tied to either of two such parts puts all three back to automatic.
  Unmeasured: other constraint classes (Rook treats them alike).
- Parts separated by destroying or disabling their constraint keep the setting and are separate from then on, whether one call or two set it (Studio 0.751, two players, 2026-12-27).
  A conflicting tie on one, `SetNetworkOwner` or `SetNetworkOwnershipAuto` on one changes only what is still tied to it.
  Unmeasured: anchoring one of two separated parts (Rook keeps its setting).

Not measured there (no player): who owns a mechanism automatically.
Roblox documents that the engine picks one owner for a whole mechanism, and that a player's character joined to it (a driver welded to a seat) makes it that player's (creator-docs "Network ownership").

## In Rook

- A script's setting and the automatic rule are both for the mechanism.
  A client simulates its character with everything joined to it, so a car is its driver's while the seat weld holds, and the server's again when the driver gets up.
  With two characters in one mechanism it is the player's who joined the game first (Approximation: on Roblox it stays with who got in first).
  A passenger's client then doesn't simulate its own character, but still runs its seated state, so a jump gets it out.

- Who owns what is physics' to keep, as the owner of assemblies
  (`rook_physics::ownership`): a script's setting holds the assembly's
  parts as they were when it was made. The journal entries that change
  assemblies (a joint's `Part0`, `Part1` or `Enabled`, a joint added or
  removed, `Anchored`) put the assembly back to automatic, read before
  every question about ownership, so a script sees the reset at once. A
  player that leaves loses what it owned, and automatic ownership decides
  again.
  A destroyed part drops out of its setting, and the rest of the mechanism keeps it, as after a destroyed constraint (Inference).
- Automatic ownership gives a character to its player, and a loose assembly (a mechanism, taken as one) to the nearest player who reaches it.
  A player reaches 24 studs on joining, 5% more each second, up to 1000 (Studio 0.751, sets `be633-radius` and `be633-clock`; a respawn doesn't start it again).
  The reach is a box along the world's axes: the gap is the largest of the three distances from the character's root to the mechanism's centre of mass, so a part 40 studs away on all three axes is taken at the same moment as one 40 studs away on one (set `be633-reach`).
  A part 100 studs up stays with the server until the reach gets there (set `be633-height`).
  The largest part's half diagonal across the ground has to fit inside it too, so a large part is reached later (set `be029-ownauto-size`).
  It goes back to the server as soon as no player reaches it, with no margin (set `be633-shape`).
  With `StreamingEnabled`, a loose mechanism goes only to a player whose client holds it, however far the reach: one spawned outside what a client holds, or streamed out of it, stays with the server and falls (Studio 0.751, set `be633-held`).
  A script's `SetNetworkOwner` isn't held to this.
  Ownership is decided every 5 frames.
  A server script that writes the `CFrame`, a velocity or an impulse of a part a player owns this way takes it back for 3 seconds, and another write in that time doesn't make them longer; a colour doesn't take it (sets `be029-ownauto-writes`, `be633-radius` and `be633-hold`).
  Sitting it on a seat counts as such a write (set `be633-reseat`).
  A setting by a script, a character in the mechanism and anchoring all come first.
  Inference: of two players who both reach it, the nearer one takes it.
  An NPC goes to a player like any assembly, also after a seat weld has reset a setting (set `be633-npc`).
  It is handed over standing, jumping or falling, and whoever takes it goes on from the state it last heard (sets `be633-handover` and `npcstate103`).
- A mechanism that is new to Workspace or just unanchored stays the server's for a while: it went to the player 0.12 to 0.18 seconds later, over 5 to 9 frames of varying length (Studio 0.751, 2026-12-29, probes `npc118-a` and `npc118-c`, loose parts and R15 rigs).
  One already loose does not wait: moved into reach, or set and then turned back to automatic, it went within 2 frames.
  Rook waits 0.12 seconds.
  Approximation: Rook decides every 5 frames, so a part moved into reach is taken up to 0.08 seconds later than in Studio.
  Unmeasured: what is already loose when the first player joins (Rook takes it at once).
  Approximation: Studio's reach also shrinks under load (200 spinning parts: 120 still owned after 10 s, set `be029-ownauto-growth`), and Rook's doesn't.
  Approximation: Rook's reach runs up to 2 seconds behind Studio's, so a part at its edge is owned a little later.
  A character's ownership turned back to automatic is its player's at once, where Studio waits a moment.
- A client simulates only what it owns: its character (unless a script
  gave it away) and the assemblies of the parts the server told it about;
  everything else in its world follows replication, so a force the client
  puts on a part it doesn't own moves nothing. A client with nothing to
  simulate steps nothing, and its world only answers queries.
- The server sends each client what it owns, by the server's ids, when
  that changes (`Owned`); the client translates them as the parts arrive,
  so a part made and given away in one server frame is the client's once
  it replicates.
- A joint (a hinge surface, a constraint) is in a world's physics only
  when a part on one side is simulated there: one between parts that
  world only follows can't move anything, but Rapier solved it every
  step all the same, as it does any joint with a moving kinematic side
  (Jolt leaves such constraints out of its solve). Measured walking 60
  s in a place with 228 server-driven contraptions and 246 joints: the
  client's step went from 9.9 to 5.1 ms on average, its slowest from 42
  to 16 ms.
- The server simulates everything its clients don't own, and moves what
  they own where they say. Those are kinematic bodies there, so the
  server's Touched fires for them against anchored parts and other
  characters. When ownership comes back to the server the assembly picks
  up from the last pose and velocities its owner sent.
- After each step a client sends, for each assembly it owns, its root
  part's CFrame and velocities when they changed; the server moves the
  assembly there before its next frame and replicates it to the other
  clients (Approximation: Roblox sends at a lower rate and the server
  sees it later). The sender isn't sent its own move back, but the
  server scripts' moves of what it owns do reach it. The server's
  physics takes a move up by placing the assembly again around the part
  that was moved, which writes the same CFrames and so changes nothing;
  placing it from its root again rounded the CFrames a little
  differently while a character turned, and that second write went back
  to the client a frame stale, snapping its walk back about every other
  frame.
- A pose is taken only from the client that owns the assembly, and not
  while the server has it anchored (an anchored assembly has no owner).
  A pose sent just before the client heard of the anchoring would
  otherwise land after the server's moves and undo them: a lift that
  anchors its riders and carries them down kept them, on the server,
  where they boarded. Nor is one taken while no part of the mechanism
  replicates to its sender (under a Camera, say), so a pose still on the
  way can't move what its sender has lost (Inference: Studio's handling of
  such a pose isn't measured). The sender stays the owner and the server
  doesn't simulate the part, as in Studio (probe `be574-hidden-owner`).
- The Humanoid controller runs where the character is simulated: on its
  client ([movement](../characters/movement.md)).

## Offline multi-client checks

Checked 2026-12-19 in local two-client sessions, not in Studio
(`rook-engine`'s `tests/replication/two_clients.rs`):

- With A and B joined, a crate owned by A follows only A's client-side
  mover even though B also has a mover on its copy; both clients see A's
  pose.
  After `SetNetworkOwner(B)`, only B's mover moves it, A follows
  B's replicated pose, and `SetNetworkOwnershipAuto()` returns it to the
  server with both clients following the fall.
- A pose sent by a client that no longer owns the assembly is rejected
  at the server, including a stale pose that arrives after the transfer;
  the current owner's pose is taken.
- When the owner leaves, the nearest remaining player whose reach covers the assembly takes it, and the server does when no reach covers it.
  Studio 0.751 does the same: with two clients, a part set to the first player with `SetNetworkOwner` answered the second player three seconds after the first left (set `multi-client/replication`).
