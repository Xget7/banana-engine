# CITY-001 · Simulated players for the BananaEngine crew

Historical implementation record.
The [current player](../../player/README.md) uses port 4173.

## Goal

Give Pip, Reef and Alma the player character lifecycle in Rook.
Planner decisions supply movement and action requests.
The engine owns the bodies, joints, animation and tools.
Keep the local user's controls independent.

## Acceptance

- Local Player and Character bindings, articulated R6 and R15 when the package is available, custom builder and architect outfits.
- Physical locomotion, ground contact, collision, jumping, falling, obstacle routing and recovery.
  No per-frame root or limb teleportation.
- Animator tracks for idle, walk, run, jump, fall, work, pause and review.
  Support compatible animation IDs with a local fallback.
- Equip, activate and stow real tools.
  Start construction only at the assigned site and keep progress safe across interruptions.
- Preserve the billboard, construction previews, simultaneous jobs, pause/resume, review and the user's own character and inventory.
- Exercise the runtime and BananaEngine browser flow, record evidence and limits, then publish to the local player.

## Delivery

The [BananaEngine add-on](../../player) now runs on 127.0.0.1 port 4173.
The editor shows Reef as Bubbles and Alma as Pixel.

[Building](CITY-001-building.png) · [Review after zoom](CITY-001-review.png)

The simulation creates a Player and calls LoadCharacter for each crew member.
The initial placement uses PivotTo once per spawn.
All travel uses Humanoid controls.
The planner keeps each assignment through death and waits for the equipped tool to activate at the worksite.
The architect carries plans and follows work with her gaze.

Rook does not replicate AnimationTracks.
The worker installs the same motion driver on the server and client.
Each plays tracks based on the player's replicated CrewMotion attribute.
The driver reads IDs from the installed Animate configuration where present.
To override a clip, set a numeric string attribute on the crew Player, for example `game.Players.Pip:SetAttribute("R15WalkId", "507777826")`.
The attribute combines the rig, motion name and Id.
A registered local KeyframeSequence covers missing, loading or unavailable clips.
Asset access and rig compatibility still apply.

## Verification

Run from the player directory.
The R15 runs need the local rig package.
The ID check uses only the local relay cache.
The model server suite needs the installed player running.

| Check | Result |
| --- | --- |
| `node tests/planner.mjs` and `R15=1 node tests/planner.mjs` | Both passed assignment, effects, placement, pause, review, edit, removal and cancellation. |
| `node tests/planner.mjs --players` and the same with `--jump`, repeated with `R15=1` | All four passed. Track playback and shoulder transforms on both sides, grip, inventory isolation, wall detour or jumping and falling, respawn, blocked site and recovery. |
| `R15=1 node tests/planner.mjs --asset` | Cached asset 507766666 loaded with positive duration on both sides. |
| `node tests/crew.mjs` | BananaEngine passed two concurrent jobs, hover, zoom, native acceptance and rejection in Chrome, repeated after installation. |
| `node tests/placement.mjs` and `node tests/composer.mjs` | Passed point selection, batch construction, drag, persistence and immersive mode. |
| `node --test tests/model-server.test.mjs` | Five passed against the installed server including byte comparisons. |
| `sh bake-opening.sh` and `sh test-opening.sh` | Refreshed the optional opening and verified the live frame. |

## Boundaries

Each crew member is a simulated player in the local session.
They have no separate accounts, network clients or AI sessions.
Routing uses engine raycasts and a bounded local grid search of up to 180 nodes, with retries.
Large mazes, unreachable elevations and moving obstacles can still block a job.
No Roblox Studio parity claim or upstream change is part of this ticket.
