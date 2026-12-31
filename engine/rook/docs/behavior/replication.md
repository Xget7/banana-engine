# Replication

Checked against Studio 0.743 on 2026-10-14.

What a client DataModel receives from the server, as `rook-net` copies it.

## What replicates

From creator-docs "Client-server model" and "Replication":

- Instances under services that replicate.
  Classes marked NotReplicated
  in the API dump (ServerScriptService, ServerStorage, Camera,
  PlayerScripts, ...) and everything under them never reach clients.
- A player's PlayerGui reaches only that player (PlayerReplicated).
- Properties except those marked NotReplicated.
  Server `Script` source
  is withheld (Inference: Roblox doesn't send server code to clients);
  LocalScript and ModuleScript source is sent, and so is a `Script`'s
  whose `RunContext` is Client.
- Attributes and tags.

Changes made on the client stay on the client (FilteringEnabled, which
modern Roblox always uses).

## NotReplicated properties clients still see

Some properties are NotReplicated in the database because Roblox sends
them through a hidden twin Rook doesn't store, so Rook sends the property
itself (`rook_net::source`).
Found by listing every saved, NotReplicated
property in the database (the rest are server- or Studio-only):

- a replicated twin named `<name>Replicator`, `<name>Replicate` or
  `<name>Replicating`: Sound's `Playing` and `TimePosition`, VideoFrame's,
  BasePart's `CollisionGroup`, MeshPart's `RenderFidelity`, Humanoid's
  `Jump`, Player's `AccountAge` and `MembershipType`, and Instance's
  `Attributes` (which Rook sends on their own anyway);
- an `Xml` property whose replicated twin drops the suffix
  (BallSocketConstraint's `MaxFrictionTorqueXml`);
- pairs with nothing in their names to go by: Sound's `PlaybackSpeed`
  (replicated as `Pitch`), Player's `Team` (Roblox clients read their
  team), Workspace's `CollisionGroups` (clients know the registered
  groups), Terrain's `SmoothGrid` (Roblox sends voxels to clients
  its own way, see [terrain](#terrain); clients see the terrain) and TextSource's `UserId`
  (Roblox's chat on clients finds the local player's TextSource by it).

Confirmed for Sound's three (the server's sounds are heard on clients,
at their speed); Inference from the database for the rest.

Parts' `AssemblyLinearVelocity` and `AssemblyAngularVelocity` reach
clients too: Roblox sends them with parts' physics.
A client-simulated
character rides an anchored conveyor in Studio (measured 2026-10-26;
[movement](characters/movement.md)), and a client reads 10 for a part the
server moves at 10 studs/s (measured 2026-10-31).

## Physics

Measured 2026-10-31 in a Baseplate playtest over Studio's MCP: a
server-owned part pushed at a steady 10 studs/s by a LinearVelocity, read
by a client script every RenderStepped.

- The client shows it moving every frame by its speed times the frame
  (0.15 to 0.19 studs in frames of 16 to 18 ms), never in the steps of the
  updates, which reach it about 30 times a second (a server attribute set
  every Heartbeat changed 61 times in 120 client frames).
- It's shown behind the newest update the client has: 0.127 to 0.164 s,
  median 0.146 (the server stamped its position on the part every
  Heartbeat; the client compared each stamp with the part's position).
- It interpolates: turned around by the server at x 222.66, the part went
  no further than 222.48 on the client, and its velocity there eased from
  10 to -10 over about 5 frames, about 0.17 s after the server turned it.
- Client scripts read it where it's shown (`CFrame`, the velocities).

In Rook (`rook_physics`'s `remote.rs`): each server frame's updates carry
its server time, and a client keeps the poses and velocities of the
assemblies it doesn't simulate as they arrive, played back 0.146 s behind
the newest by cubic Hermite interpolation between them (the standard
snapshot interpolation), as each 240 Hz step's kinematic target.
So what
it draws, what its scripts read (by whole steps, as for its own parts),
contacts and a floor's velocity under its character all follow the same
smooth motion: a character rides a platform the server moves.
An
assembly a frame's updates don't move held still.
Past the server's
newest frame it goes on at its velocity for at most 0.146 s (Inference:
the delay covers late updates).
A server update says when a script placed an unanchored part: any write of its CFrame but the server's physics, where a joint that turned holds it, a pose relayed from its owner's machine and a server-processed drag.
A script writing the part the CFrame it already has places nothing: Studio plays such a part as one never written (measured 2026-12-27, two sessions each with two players).
A part that leaves its assembly, is written and joins it again in one update does not place that assembly, which plays on (Inference: Studio showed no stall on a car whose script detaches, writes and welds a part again on every frame, measured the same day).
The client puts a placed assembly there at once and drops what it had still to play, so a teleport sweeps through nothing, and a part a script moves in steps is seen in those steps.
  What stands on a placed assembly is carried at the linear velocity the server sent with it, until a server frame that does not place it again.
It holds there for 0.185 s and then goes back to its playback.
At 60 frames a second an assembly placed by 8 separate writes holds for 12 to 14 frames after each, and a character standing on it ends 14.97 studs behind.
Studio 0.751.0.7511605 held for 12.8 to 14.0 frames on average in three sessions with no added lag, and the character ended 14.33 to 15.16 studs behind (`be030-sim-carry/latency` and `be030-sim-carry/drift-holds` of the Studio evidence).
When a script writes on every frame, Studio also holds and the character falls behind, while Rook follows every write.
As the hold ends the assembly goes to its playback in one step, as Studio does (`be030-sim-carry/latency`).
Studio does so for server script writes, server `TweenService` and server teleports, and glides a teleport its owner makes (measured 2026-12-26, two sessions each with two players).
An owner's teleport still sweeps physically on the other clients here; what Studio's glide pushes is not measured.
With a server platform moving at 10 studs/s, a Studio 0.751.0.7511605 client's standing character moved at 10 and 10 in two sessions when physics moved the platform, at 8 and 9 when a server script wrote its CFrame and velocity 10 (off it at the end in the first, on it in the second), and at 0 and 0 when the script wrote velocity 0 (measured 2026-12-26).
Scripts on the client read the velocity the server sent, between updates as the pose is; contacts and a floor's velocity under a Humanoid use how the played body actually moves.
Studio reads 100 studs/s for a server part physics moves at that speed and 0 for one its owner's script moves at velocity 0 (measured 2026-12-26).
A client handed an assembly starts from the velocities the server has for it, sent as it becomes the client's.
In Studio 0.751.0.7511605 a part moving at 20 studs/s, handed to a player for 1.5 s with its velocity written as it was handed over and again 0.5 s later, ended within 1.5 studs of one the server kept, in all of three trials in each of two sessions (measured 2026-12-26).
A linear velocity a server script writes to an unanchored part reaches the part's owner, with no `CFrame` change needed, as in Studio 0.751.0.7511605, where the owner read it 0.032–0.033 s after the write in two sessions (measured 2026-12-26).
An owner's report that arrives before such a write has been sent moves the part, but leaves the written linear velocity.
The motion the server gives a part its owner simulates, such as a limb its own copy of an animation turns, is not sent to that owner; to the client it would be a move of the whole body.
The playback clock closes on its target
over about a second, so updates arriving unevenly (a server falling behind
and catching up) don't jerk it, and jumps when more than half a second
off.
Another player's character is one of these assemblies.
An assembly keeps its playback when its joints change or its parts are rejoined, so a car whose script turns `Motor6D` wheels by `C0`, or welds parts on as it drives, plays on without stopping.
One the client hands to the server goes on from where the client had it.
Before, a client moved such an assembly when updates arrived: a 144 Hz
client saw a moving part stand still for frames and jump four 240 Hz steps
at once, and a character on a server's platform rode 0 of its 6 studs.
A local script moving one puts it there at once, until the next update
(Inference).
Only the played assemblies near something the client simulates (its
character, its own loose parts) take every step's target: those whose
broad-phase box is within how far the two can close in the frame, plus
4 studs for a Humanoid's floor and climbing rays, of a simulated body's.
The rest sleep in Rapier and are put where playback has them once, after
the frame's steps, moving at what they covered over its last step, so
their velocity, where they're drawn between the last two steps and where
scripts and queries find them after the frame are what moving them at
every step gives, without the steps nothing feels: on a place
with 227 moving server-owned assemblies, each step of the client's had
been about half a millisecond spent moving them and finding no contact.

An assembly that moves whole sends one pose, its root part's CFrame and
velocities, not one per part: the client places the rest by its own copy of
the joints, as playback does anyway.
For that, a WeldConstraint keeps where
it holds its parts in its hidden `CFrame0` (Part1's pose in Part0's frame,
as saved files show: it equals `Part0.CFrame:Inverse() * Part1.CFrame` in
each one read), which replicates with it; Rook used to read the parts'
poses again, which a client that hears only the root can't do.
It's taken
when a script sets Part0, Part1 or Enabled, or moves one of the parts on
its own by Position (Inference).
A part a motor turns while its root holds
still is sent itself.

## Generated meshes

Measured 2026-12-26 in Studio 0.751, two playtest sessions: clients see the
MeshParts a server `Script` gets from `GeometryService:FragmentAsync` and
`SweepPartAsync`. Their `MeshContent.SourceType` reads None, and
`AssetService:CreateEditableMeshAsync` refuses it on both sides, a mesh the
client generated itself included.

Rook sends each such mesh to a client once, however many parts draw it, and
the client drops it after the last of them is destroyed or given another mesh.
The DataModel that made it sweeps the meshes no instance has any more when it
makes new ones, so a dead one can outlast its last instance for a while. A
destroyed part a script still references keeps its mesh.

A client keeps a server's mesh after its own scripts destroy the copy that draws it, until the server stops drawing the mesh: the server sends it once, so a later clone needs it.
Each process numbers its meshes from 1, so a client that already holds the server's number stores that mesh under a free one and rewrites the references to it.
In a `Session` server and clients share one process and their numbers never meet.
Two processes were checked only with replicated updates passed through a test pipe; Rook has no network transport that carries them.

## Terrain

Measured 2026-11-03 in a Baseplate playtest (Studio 0.743, streaming on):
the server wrote 128 by 16 by 128 voxels of random materials and
occupancies, then a server script toggled a `FillBall` between Grass and
Air every 0.5 s; the client's `Stats.Network` replicator items were read
while it ran (`DataReceiveKbps` reads 0 in a local playtest).

- Each edit reaches the client as one "cluster" packet (Received Cluster
  Packets about 2 a second, one per edit), and the client reads every
  flip with `ReadVoxels`.
- A packet holds the block of terrain around the edit, never the whole
  grid: a radius-1.5 ball costs 441 bytes in empty air but 4.9 KB inside
  the random voxels (its neighbors go with it), a radius-6 one 2.4 KB in
  air and 6.3 KB inside; a radius-24 ball in air, all full voxels, 272
  bytes.
  The random grid alone is hundreds of KB.
  From 4.9 KB of random
  voxels, the block is about 16 voxels on a side (Inference).

In Rook (`rook_net::source`): an edit's region (`Change::Voxels`) goes to
each client that sees the Terrain as `Update::Voxels`, the chunks holding
the region as the server has them, which the client takes in place of
its own (`Dom::write_voxels`).
Rook's chunks are its storage's 32 voxels
on a side, larger than Roblox's block.
A joining client gets the voxels
whole, as `SmoothGrid`, and so does a script's whole write of it.

## From clients

Changes made on a client stay there, except what Roblox takes from
clients: the moves of a player's own character, which its client
simulates (network ownership; see
[who simulates a character](physics/ownership.md)), and the Tools it
equips.
Remote events and ClickDetector clicks also reach the server, and so do the [animation tracks](characters/animation.md#replication) of the player's own character.

## Remote arguments

- A `buffer` passes through RemoteEvents and RemoteFunctions as the
  receiver's own copy, nested in tables too (creator-docs "Remote events
  and callbacks" lists buffers among the values that pass).
- `Player:GetNetworkPing` reads 0.
  Approximation: a Rook session's server
  and clients share one process, and messages cross within a step (Studio's
  Play Solo read 0.124 s on 2026-11-22).
- Payloads, rates and queues are limited as listed in [hosting](hosting.md#limits).
- Events sent before a handler connects wait for it, on both sides, in their order (Creator Hub).
- A table with a value at 1 arrives as its array part, the keys of any other table arrive as strings, and a cycle raises `tables cannot be cyclic` (Studio 0.751, rows `BE-406`).
- Each side is refused the other's `OnClientEvent`, `OnServerEvent`, `OnClientInvoke` and `OnServerInvoke` on a remote in the DataModel, not on one without a parent, and a handler that errors with a table or nil gives the caller an empty message (Studio 0.751, rows `BE-406`).
  A value that is not a function is accepted as a remote callback and, not measured, clears it.
- A RemoteEvent or UnreliableRemoteEvent without a parent takes `FireServer`, `FireClient` and `FireAllClients` from either side, and `FireClient` takes any instance or proxy as the player; `FireClient()` still raises `Argument 1 missing or nil` (Studio 0.751, set `sweep-remotes`).
- A RemoteFunction without a parent yields on `InvokeServer` from either side and on `InvokeClient` of a player from the client; with a parent the wrong side is refused.
  `InvokeClient` checks the player argument before the side, and a client's `InvokeServer` on a remote the server has not seen yields (Studio 0.751, set `sweep-remotes`).
- Studio delivers the queued events inside `Connect`, and so does Rook (rows `BE-406 queued at connect` and `queued later`).
- Studio delivers remote events between instance changes in the order the server made them, so an event naming an instance made earlier in the same frame arrives with it (measured in Studio 0.751, 2026-12-23, set `runtime-network-pair`, rows `BE-008 same frame 1`-`8`, `burst count` and `burst 1`-`10`).
  Rook does the same: a change arrives where it was first made, carrying the value it has when sent, and an instance made and destroyed around an event is added before it and removed after it.
  A child parented into a new instance later in the frame arrives after it, not with it, and an instance moved out of view again in the same frame still arrives and then leaves (measured, set `replication-one`, row `BE-030 same frame`).
  Only one parent deep is measured, and an instance that a parent takes out of view in its first frame does not arrive (Inference).

## Multiple clients and out-of-scope references

With the opt-in `multi-client-testing` feature, a single-process session delivers each client's updates before building the next client's updates.
Changes preceding a remote still reach each recipient before the call.
Within one delivery pass, new client instances for the same server instance can share an immutable block of equal properties after references have been translated.
A local write detaches the block.
The lookup is discarded at the end of the pass, and each journal gives back excess capacity as its recent workload falls.
The [multiplayer stress tests](../roadmap/m21-performance-and-scale.md#multiplayer-stress-tests) exercise local writes and targeted replies.

Offline regression coverage added 2026-12-19 (not measured in Studio unless a row is named):
`rook-engine`'s `tests/replication/two_clients.rs` and `rook-net`'s
reference tests.

- Two and more clients with distinct Players have distinct `LocalPlayer`
  and `PlayerGui` copies; a server change reaches both in journal order,
  and a client's local property and attribute writes stay on that client.
- A Model moved between Workspace and ServerStorage (or destroyed) leaves
  and returns on every connected client, changes made while hidden are
  applied on return, and a client joining during or after the move sees
  only the current tree.
- A `Model` moved out of and straight back into Workspace in one server
  frame keeps its client copies, with the server's final state.
  The copies leave and return on the client too: `AncestryChanged` fires for both crossings, tags are removed and added again, and attributes only the client set are gone (measured in two Studio runs, 2026-12-21, with crates parented to a new Model before that Model entered Workspace).
  A local change to a property the server sends, set or not, is replaced as well, and children only the client added stay (rows `BE-008 blink local never-set property` and `blink local child`).
- Instances that move between parents a client sees never leave, so their local changes stay (Inference).
- An instance that leaves what a client sees keeps its client copy, parented to nil, with the children only that client added.
  The same object comes back, and a reference to it is not cleared and its `Changed` signal stays silent (measured in Studio 0.751, 2026-12-23, set `runtime-network-pair`, rows `BE-008 hide events` and `hide event 1`-`6`, `hidden parent`, `hidden reference`, `hidden found`, `hidden copy attribute`, `hidden copy child`, `show events` and `show event 1`-`6`, `returned is old copy`, `returned reference`, `returned local child`).
  Until it returns the copy receives nothing: no property, attribute, tag or child of the original, a remote argument naming it arrives as nil in both directions, and a reference the server writes to it while it is out of view reads nil.
  A reference property whose target hasn't arrived yet points at nil until it does (creator-docs `ObjectValue.Value`), through the server id kept in `rook_net::Sink`.
  Destroying a target changes no property that points at it, so a client that saw the target keeps its destroyed copy there and `Changed` stays silent, while a client that joins later reads nil (measured in two Studio runs, 2026-12-21).
  A target destroyed while it was out of sight is not destroyed on the client: the copy stays parented to nil with the client's attributes and children, fires no `Destroying`, can be parented again, and the reference keeps it (measured in Studio 0.751, set `replication-one`, rows `BE-030 destroyed while hidden`).
- Instances regrouped under a new parent keep their client copies, whether the parent enters Workspace before or after they move into it, and also when their old parent is destroyed in the same frame.
  Before, the client built second copies and left the first ones orphaned, so held references and tags pointed at parts the server no longer updated.
- A client that simulated a part is sent the server's return to a pose that client once sent, after the server has moved the part elsewhere or hidden it.
- `FireAllClients` reaches the players connected when it was called, not one that joins before the next frame goes out (Inference).
- An `InvokeClient` is answered only by the client it was sent to.
- Offline co-op coverage added 2026-12-21: `tests/replication/coop_world.rs` plays one map with two clients through ownership, isolation, regrouping, destruction, a leave while an invoke waits, and a third player's late join.
  Two exceptions vary between Studio runs of that world: whether a joiner's character exists at the first remote exchange (rows 13, 20 and 110), and two other rows, one solo and one in take B.
- Clients tell the server the time of the newest updates they applied (`ToServer::Heard`).
  Until a client has heard of a move the server made to a part that client simulates, the server ignores its poses for that part (Inference, not compared with Studio).
  Before, a pose already on its way undid the move, for good when a remote call that made the server move the part arrived together with it.
- A client message naming an instance the server collected while it was on its way is dropped; in a remote's arguments that instance arrives as nil, and an `InvokeServer` on a collected remote fails (Inference).
- `tests/replication/delayed.rs` holds each message for a fixed number of 60 Hz frames per link and direction, in order, with spikes.
  It loses and reorders nothing, and `Session` itself still delivers without delay.
- The out-of-scope cases above are replication visibility through containers and removal; streaming by distance is in "Instance streaming".
  The Studio comparison for the cases not marked measured remains open.

## Instance streaming

Measured in Studio 0.751 with the sets `stream618-*` (2026-12-28), two sessions each, with `StreamingEnabled` set in the place file.

- Space is cut into cubes of 64 studs aligned to the world, and a client wants the parts whose world box touches a cube within `floor(StreamingTargetRadius / 64)` of the focus cube on every axis (`stream618-grid96`, `-grid200`, `-grid256`, held-back positions included).
- The focus is the character's root part, or `Player.ReplicationFocus` when it is set (`stream618-focus`).
- A wanted part brings its ancestors, and everything under it except parts that aren't wanted themselves (`stream618-parts`).
- An assembly with no anchored part is wanted whole when any of its parts is.
  In an assembly with an anchored part, the anchored parts come with any wanted part and the others only by their own boxes (`stream618-parts`).
- Folders, values and models are always sent.
  An `Atomic` model is sent whole or not at all, a `Persistent` one is always sent, and a `PersistentPerPlayer` one is `Persistent` for the players added to it and `Atomic` for the others (`stream618-join`, `-walk`).
- With `StreamOutBehavior.Default` nothing is taken back (`stream618-walk`).
- With `Opportunistic`, what left the cubes within `floor(1.5 * StreamingTargetRadius / 64)` of the focus is taken back about 5 s later: its `Parent` becomes nil on the client, and the same instance comes back (`stream618-hyst`, `-hyst96`, `-hyst448`, `-held96`, `-held200`).
  That distance fits target radii 96, 256 and 448; at 200 Studio keeps one cube less, which no rule here explains.
- `RequestStreamAroundAsync` adds the cubes within `floor(StreamingMinRadius / 64)` of its point and returns once they are sent.
  Rook answers a call made on the server this way; a call made on a client yields until its timeout.
- A part the client made is never taken back, and a part a server script makes streams like any other.
- A network owner simulates only what lies in the cubes it wants.
  An owned part moved or made beyond them hangs where it is, neither its owner nor the server simulating it, while `GetNetworkOwner` still names the player, and it moves again when they come (`stream618-owner`).

Rook does not stream Terrain voxels by distance, and reads the properties when the first player joins.
A place that leaves `StreamingEnabled` out is not streamed by Rook; what Studio does with such a file is not measured.
Not measured: `Default` under memory pressure, other players' characters, and `AddReplicationFocus`, which Rook treats as one more focus with the target radius.
