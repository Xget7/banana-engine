# Character animation

Not yet checked against Studio: written on 2026-12-12 from creator-docs and the API dump, with everything else marked Inference or Approximation.

How Animators play AnimationTracks of KeyframeSequences on a rig's Motor6Ds, and how a character gets Roblox's `Animate` script: `rook_lua_characters`'s `animation` (playback, blending, easing), `methods::animation` and `properties::animation` (the Luau members), `methods::characters`' `animate` (installing the script), and `rook_engine`'s `animate` (reading it from the [client packages](../content/client-packages.md)).
Rules taken from creator-docs name the page they come from and are Confirmed.
The rest were not measured in Studio: each is marked Inference or Approximation, and each is worth a Studio recording.

## The Animate script

An R15 character that spawns without a child named `Animate` gets Roblox's own: a LocalScript whose Source is the packages' `avatar/scripts/humanoidAnimateR15.lua`, holding the children from `avatar/animations/humanoidR15AnimateChildren.rbxm` (the StringValues `idle`, `walk`, `run`, `jump`, `fall`, `climb` and the rest, each with its Animations, the NumberValue `ScaleDampeningPercent` and the BindableFunction `PlayEmote`).
That file's one root is a Folder `AnimationDefaultChildren`, while the script finds its values as its own children, so the Folder's children go straight under the script.
Rook ships neither file: both are read from the packages when the first character spawns ([content policy](../../design/policies.md#content-and-assets)).
Without them characters don't animate, and the log says so once.

- A place's own `Animate` in StarterCharacterScripts, or one inside a StarterCharacter, takes the default's place (Inference: as `Health` is replaced, which creator-docs StarterCharacterScripts confirms).
- An R6 `StarterCharacter` gets no `Animate`, and still gets `Health` (Difference: in Studio 0.751 it had `Animate.PlayEmote`, 2026-12-27).
- The script runs on its player's client, as a LocalScript in the character does, so the client's Animator plays the tracks and poses its own copy of the rig.

## Loading tracks

`Animator:LoadAnimation(animation)` returns a new AnimationTrack for the Animation's `AnimationId`.
`Humanoid:LoadAnimation` and `AnimationController:LoadAnimation` do the same through their Animator, creating one when they have none (Confirmed: creator-docs Animator, "Humanoid:LoadAnimation() and AnimationController:LoadAnimation() will create an Animator if one does not already exist").

- The receiver must be in the DataModel; otherwise `LoadAnimation requires the <Class> object (<full name>) to be a descendant of the game object` (Inference: the wording developers quote).
- The track is named after the Animation and has no parent (Inference).
- An empty `AnimationId` raises `LoadAnimation requires the asset id to not be empty`.
  In the DataModel, an id that is no content address, such as `banana` or a space, raises `Invalid animation id '<error: unknown AssetId protocol>': `; an Animator outside it loads it (measured in Studio 0.751 Play, probe `members-loadanim`).
- An asset id's KeyframeSequence is read into a clip on a content worker, without making its instances in the place, so `LoadAnimation` and `Play` never wait.
  Until it arrives the track plays at its start, moves no joint, and reads a `Length` of 0 (Inference: scripts that wait for `Length > 0` rely on this).
- On the server a registered clip reads a `Length` of 0 through the frame it is first loaded in, playing or not, and its real length from the next frame on, also for later tracks (measured, harness `out/relay-coverage`: `uncaptured-20261222-engine-rows/animation_clip_memory`, `uncaptured-20261222-small-rows/registered_tracks`, `studio-queue-5/avatar/clip_length_and_roots`).
- On a client a clip reads 0 only in the frame it was registered in, and not even then once its track plays or `GetKeyframeSequenceAsync` has fetched it (measured, the same probes; Inference for the fetch, rather than the time it takes, being the cause).
- `KeyframeSequenceProvider:RegisterKeyframeSequence` returns an id that does not start with `rbxtemp://` (measured in Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/motion-play`, probe `animator_tracks`).
  Rook returns the 32 hexadecimal digits `RegisterAnimationClip` returns, so equal content gives an equal id, and `GetKeyframeSequenceAsync` takes that id (Inference: Creator Hub says the method generates a hash).
- `RegisterActiveKeyframeSequence` and `RegisterActiveAnimationClip` raise `Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.` (measured, harness `out/relay-coverage/studio-queue/avatar-audio`, probe `animation_id`).
- `AnimationClipProvider:RegisterAnimationClip` reads the given AnimationClip once and keeps a private copy, under the same 32 hexadecimal digits. `GetAnimationClipAsync` hands out a fresh copy per call (a KeyframeSequence or another AnimationClip), so changing one changes no other (Inference).
- `AnimationClipProvider:GetAnimationClipAsync` loads an animation asset through the same queue as `GetKeyframeSequenceAsync`, and `GetAnimations`/`GetAnimationsAsync` return an empty, finished InventoryPages (Confirmed: creator-docs AnimationClipProvider; Inference for the error wording).
  `KeyframeSequenceProvider` has the same two methods, and on either service a user id of 0 or less raises `<Class>:GetAnimations userId is not a positive number!`, the Async one naming `GetAnimations` too (Studio 0.751.0.7511598 Play, harness `out/relay-coverage/provider-play`).
- `GetPlayingAnimationTracks` on an Animator, Humanoid or AnimationController lists the active tracks, in load order, including ones fading out after `Stop` and not depending on `IsPlaying`; a track leaves the list once its weight reaches zero (Confirmed: creator-docs Animator).
- `GetTrackByAnimationId(animationId)` returns the first loaded track on this Animator that is running and whose Animation had that id when loaded, or nil; it never creates a track.
  A track is found as soon as `Play` is called, and not before it, after it has stopped or once it is destroyed while stopped (measured, harness `out/relay-coverage/studio-queue/avatar-audio`, probe `animation_id`).
  The id is kept at load, so later AnimationId changes and destroying the Animation do not relabel the track (Inference).
- `StepAnimations(deltaTime)` advances only this Animator's tracks with the same evaluator as the frame step, poses its rig and fires the keyframes, markers, loops and ended events they reach (Confirmed: creator-docs Animator for advancing and posing; event firing follows the evaluator).
  It requires plugin or command bar permission; ordinary game scripts are denied with `The current thread cannot call 'StepAnimations' (lacking capability PluginOrOpenCloud)` (measured in Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/motion-play`, probe `animator_tracks`).
  Rook recognizes the command bar environment and compiled Roblox code as permitted, and has no separate Plugin host yet.
- `ApplyJointVelocities(motors)` raises `motors must be an array.` for anything but an array and `Value at index 1 was not a Motor6D.` for a wrong entry (measured in Play); it applies the playing tracks' relative linear and angular velocities to each Motor6D's Part1, in the order given, skipping a joint whose Part0 and Part1 are still in one assembly (Confirmed: creator-docs Animator).
  It supports detached motors outside the DataModel and includes Part0's velocity and rotation, converting the result to Part1's assembly center of mass (Inference).
  The pose derivative is sampled over 1/240 s of track time scaled by each track's speed; blending uses the current weights and priorities, and the result is an Approximation.
  Called in the frame `Play` began the track, it gives Part1 only Part0's motion (measured, probe `animator_tracks`); Rook leaves a track out until an animation step has moved it (Inference for the cause).
  A probe that repeats the call after a Heartbeat, with the joint inside and outside the rig, would settle the cause.
  `ApplyJointVelocities` takes only Motor6D joints; Studio refuses an AnimationConstraint too (measured, set `animation-joints`).
  Tracks drive Motor6D and AnimationConstraint joints; animation graphs are not supported.

## Tracks

- `Play(fadeTime, weight, speed)` and `Stop(fadeTime)` fade the weight linearly over `fadeTime` (Inference: linear), with the API dump's defaults of 0.1 seconds, weight 1 and speed 1 (Confirmed: API dump).
  `AdjustWeight(weight, fadeTime)` fades the same way; `AdjustSpeed(speed)` changes `Speed` at once.
- `Play` starts a track over, playing or not, and fires `AnimationPlayed` on the Animator, and on the Humanoid or AnimationController holding it (measured 0.751, probe `anim_tracks`; Inference for the holder's: the deprecated event is still fired).
- A track whose weight gets to 0 stops: `AdjustWeight(0)` and `Play` with weight 0 fire `Stopped` and `Ended` (measured, probe `anim_blend`).
- A joint no track poses keeps its `Transform`. After a fade it is posed at rest once more; after `Stop(0)` or `AdjustWeight(0, 0)` it keeps the pose, and `WeightCurrent` keeps the weight `Stop(0)` took away (measured, probes `anim_blend` and `anim_rig`).
- Destroying a track or its Animator, or unparenting the rig, stops nothing: `IsPlaying` stays true (measured, probe `anim_tracks`).
- `Stopped` fires at once when `Stop` is called on a playing track, and `Ended` once its weight has faded to 0 and it moves nothing (Confirmed: creator-docs AnimationTrack.Stopped and AnimationTrack.Ended).
- A track that isn't looped stops at its end: `Stopped` fires and its weight fades out over its `Play` fade time, then `Ended` fires (Inference).
  `DidLoop` fires once, right after that `Stopped` (measured in Studio 0.751 Play, set `npc-tracks-reg`).
  Set to its end at speed 0 it fires `Stopped` alone and keeps its pose (measured).
  Studio also fired `DidLoop` between `Stopped` and `Ended` in two of three measured ends; Rook doesn't, no rule being known.
- `Looped` and `Priority` start as the sequence's, and setting them on the track overrides it.
  A track that has no clip, because the id names none or a registered one has not been read yet on the server, reads `Looped` false and `Priority` Action (measured in Studio 0.751 Play, set `npc-tracks-reg`).
- `TimePosition` can be set; it is kept within the clip (Inference), and a track with no length keeps what is written (measured).
- `GetTimeOfKeyframe(name)` returns the earliest keyframe of that name, and errors with `Could not find a keyframe by that name!` otherwise (measured).
  While the clip has not arrived, as in the frame a registered sequence is loaded, it raises `Invalid operation for this animation format.` (measured).
- A detached Animator loads tracks; `LoadAnimation` given anything but an Animation raises `LoadAnimation requires an Animation object` (measured).
- `GetParameter(key)` returns the value last set with `SetParameter(key, value)`, or nil, and `GetParameterDefaults()` is empty because Rook reads KeyframeSequences, never animation graphs (Confirmed: creator-docs AnimationTrack:GetParameter, GetParameterDefaults and SetParameter).
  On 2026-12-20, Studio 0.751.0.7511598 retained the value across
  `Play` and `Stop`.
  A nil assignment raised `Argument 2 missing or nil`
  and preserved 3.5.
  Non-finite numbers read back as zero.
  A function
  assignment preserved the previous value and left an unset key nil.

Two client and server runs in Banana Harness under
`out/relay-coverage/world-batches/parameter-keys` showed that distinct
empty tables selected the same parameter.
Neither the empty string nor
the string `table` selected it.
Boolean false and numeric 3.5 selected
the same parameters as their string forms.
These observations concern a
local KeyframeSequence.
Animation graph behavior remains open.

### Buffer parameter keys

In two Studio 0.751.0.7511598 Play runs per fixture on 2026-12-20,
server and client tracks distinguished buffer lengths 0, 1, 2, 3, 4,
8, 16 and 257.
Equal-length buffers shared a value across different
contents and byte mutations.
A string with the same bytes stayed distinct.
Rook stores the length as the key.
The `key-buffer` and `key-length`
fixtures in Banana Harness cover these cases.
Arbitrary userdata
conversions remain unverified.

## Keyframe sequences

A KeyframeSequence is read once into a clip: each joint's poses in time order, its named keyframes and its markers.
A Pose's name is the part its joint moves (`Part1` of the Motor6D), and its parent Pose names the joint's `Part0`; the top Pose, usually `HumanoidRootPart`, poses nothing itself.

- The clip's length is its last keyframe's `Time`.
- `KeyframeSequence.Priority` defaults to Action, the class default in the API dump.
- `KeyframeReached` fires for keyframes whose name isn't the default `Keyframe` (Confirmed: creator-docs AnimationTrack.KeyframeReached).
- `GetMarkerReachedSignal(name)` fires with the marker's `Value` as a KeyframeMarker of that name is passed. The signal reads `Signal <name>Reached`.
  A keyframe's markers fire before its name, and what lies at time 0 fires once the track moves (measured, probe `anim_tracks`).
- Keyframes, markers and `DidLoop` fire in the order play passes them, backward at a negative speed; a loop that passes the end reaches the keyframes at the start again (Inference).
- A Pose of `Weight` 0 keys nothing: it only holds the poses under it, which key their joints, and its own joint goes on between the keyframes that key it (Confirmed: DevForum announcement "Animation Bug Fix", 2018, poses "with a weight of zero be ignored when the animation plays").
  Roblox's own R15 idle variant has such placeholders for its arms, head and torsos on two keyframes of three (Observed).
- Other weights don't change the pose (Approximation: the same announcement says weights are used when interpolating between keyframes, without saying how; creator-docs marks `PoseBase.Weight` deprecated).
- `RegisterKeyframeSequence(newproxy())` returns `8e136ca3d52a9fe1f9aae9ad345b1595` (measured). The id of a real sequence differs between two Studio captures.
- `KeyframeSequence:AddKeyframe`, `Keyframe:AddPose`, `Keyframe:AddMarker`, `Pose:AddSubPose` and their `Remove` and `Get` partners parent and list children of the right class (Inference: other classes error).

## Easing

Between two poses of a joint, the earlier pose's `EasingStyle` and `EasingDirection` say how the joint moves to the later one (Inference: the animation editor sets easing on a keyframe for the segment after it).
Before the first pose and after the last the joint holds them.

A keyframe keeps its rotation as the three smallest parts of a unit quaternion, 15 bits each, so a joint's `Transform` reads the unpacked turn rather than the pose's own digits.
The parts are packed in single precision, each a whole number of 1/(16383·√2) cut toward zero (measured, sets `platform-seven-animator`).
A keyframe keeps its position as whole numbers of 1/32767 of its largest component, rounded down, so (1, 2, 3) reads (0.999969, 1.999939, 3) (measured, sets `platform-seven-animator` and `platform-seven-animator2`).
Between two keyframes the quaternions are interpolated linearly and normalized when their dot product is above 0.9995, and spherically otherwise.
The packing reproduces every measured digit; the threshold is Inference from two poses that a linear interpolation missed (harness `out/relay-coverage/uncaptured-20261222-engine-rows`, probe `animator_transform`, and `out/relay-coverage/uncaptured-20261222-cross-area`).

- `Linear` and `Constant` (holds the pose until the next) are as named.
- `CubicV2`, `Elastic` and `Bounce` ease as TweenService's styles of those names (Inference).
- The legacy `Cubic` eases with In and Out swapped (Inference: why `CubicV2` was added).

## Blending

Each frame, a joint's `Transform` is made from every track that poses it.
Tracks are taken from the highest priority down while their weights add up to less than 1; tracks of one priority share in proportion to their weights, normalized when those pass 1 (Confirmed: creator-docs AnimationTrack.Priority and AnimationPriority, Core the lowest).

- What the weights leave goes to the joint's rest pose, the identity, so a track at half weight moves its joints half way (measured).
- The tracks' rotations are summed by weight as quaternions and normalized, then turned from rest by their total weight; positions are averaged linearly (measured, probes `anim_tracks` and `anim_blend`).
- A joint no track poses any longer goes back to the identity once, then is left alone, so scripts that set `Transform` themselves keep working when nothing plays.

## The frame

Animators pose their rigs after `RunService.PreAnimation` and before `PreSimulation` (Confirmed: creator-docs RunService.PreAnimation), so physics places the parts with this frame's pose.
Writing `Transform` doesn't fire `Changed` (Inference: as physics' own writes).

## AnimationPlayer

Written from the Creator Hub page and the pinned dump, without a Studio check.
The dump keeps the class behind `RobloxScript`, while Creator Hub now documents it for every script, so `rook_reflection::supplement` opens the documented members.
`CurrentFrame` and `Track` are documented with `RobloxScriptSecurity` and stay refused.

- The properties keep their values, and `AutoPlay` starts true (Creator Hub).
- `SetParameter(name, value)` overrides an animation graph's parameter for one player, and nil removes the override.
  `GetParameter(name)` returns the override, or nil (Inference: Rook reads no graph, so it knows no defaults).
- `Play`, `Pause` and `Stop` do nothing, `IsPlaying` stays false, and `Ended` and `Stopped` never fire.
  Creator Hub does not say which joints a player moves or how it ranks against an Animator's tracks.

The harness probe `studio-queue-3/newer-members/animation_player` asks which members Studio lets a script use and what an empty player does.

## Replication

Rook sends what is done to a track, with the track's settings at that moment, and never its poses (set `npc-tracks-rep`, Studio 0.751.0.7511605).

- A server track plays on every client that sees its Animator, on a character or an NPC, under a Humanoid or an AnimationController.
- `Play`, `Stop` with its fade, `AdjustSpeed`, `AdjustWeight` and writes of `TimePosition`, `Looped` and `Priority` cross, and the receiver's track fires its own events (measured).
- The receiver's track is named `Animation` and its Animation has no parent (measured).
  A `Play` of a track that was not playing gives the receiver a new track (measured, set `npc-tracks-reg`).
  A registered clip the receiver has not fetched for another side's track reads `Looped` false, `Priority` Action and `Length` 0 in `AnimationPlayed` and one frame after it, also when the receiver registered the same clip itself (measured, set `be649-cold`).
  Approximation: Rook reads it from the second frame on, and Studio's two sessions differ on when it arrives.
- Playing two tracks of one animation id on one Animator gives the receiver one track, and the sender keeps both (measured, sets `be649-late` and `be649-two`, both ways).
  Each `Play` fires `AnimationPlayed` on the receiver, the last change to either track holds, and stopping either one stops it.
- A track played while its rig is in ServerStorage or outside the DataModel never reaches a client, also when the rig enters Workspace in the same frame (measured, set `be649-two`).
- A client that joins, or that a rig reaches later, starts a running track at `TimePosition` 0 with its current weight, speed, priority and looping (measured).
- A client's tracks reach the server only from an Animator the server made in that player's own character: not from an NPC, even one the client owns, and not from an Animator the client made (measured).
- The server passes them on to the other clients and never back to their player (Inference: Studio runs one player here).
- The server drops a change holding a number that is not finite or is out of range, or an id over 512 bytes, keeps at most 256 tracks and 256 animation ids for one player, and takes 500 track messages a second from it (Rook's limits; Studio's are unmeasured).
- An id registered at run time loads on the other side too, played there or not, and `GetKeyframeSequenceAsync` reads it: the server's ids on a client and a client's on the server (measured in Studio Play, set `npc-tracks-reg`; a live game, where they are separate machines, is unmeasured).
- The clip crosses once to each client, when it is registered, ahead of the tracks and remote events that follow.
- From one player the server holds at most 64 registered clips and 4 MiB, none over 1 MiB or 4096 instances, and drops them when the player leaves (Rook's limits).
  It refuses one that holds anything but keyframes, poses, markers, curves and folders.
- A server's `AdjustSpeed` or `Stop` on a track the player's own client started changes the server's copy and not the client's (measured, set `npc-tracks-reg`).

## Not done yet

- Inverse kinematics, AnimationConstraints, FaceControls and layered clothing are not implemented.
- Animation graphs: no graph animation is read, so track parameters have no graph nodes to drive and no defaults.
- `Animator:RegisterEvaluationParallelCallback` has no resolved Creator Hub declaration or documented behavior in the local library snapshot, so it stays explicitly unimplemented instead of accepting a callback that never runs.
- `AnimationClipProvider:GetClipEvaluatorAsync` stays explicitly unimplemented with the dispatch fallback error because the local Creator Hub snapshot and the pinned reflection declare no `ClipEvaluator` datatype, members or pose contract; no evaluator object is invented.
  The local probes in `conformance/cases/animation/` and the required contract are listed in its README.
- `Animator:ApplyJointVelocities` covers Motor6D joints only; AnimationConstraint inputs, animation graphs and loops crossing a clip boundary during the derivative sample are not covered.
- `Animator:StepAnimations` has no separate Plugin execution context in Rook yet; the command bar and compiled Roblox code are permitted and game scripts are denied.

`LoadAnimation` checks its argument before the receiver's place in the
DataModel, and the `AvatarAnimationRules` overrides default to -1 (measured).
