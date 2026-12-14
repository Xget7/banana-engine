# Character animation

Not yet checked against Studio: written on 2026-12-12 from creator-docs and the API dump, with everything else marked Inference or Approximation.

How Animators play AnimationTracks of KeyframeSequences on a rig's Motor6Ds, and how a character gets Roblox's `Animate` script: `rook_lua`'s `animation` (playback, blending, easing), `methods::animation` and `properties::animation` (the Luau members), `methods::characters`' `animate` (installing the script), and `rook_engine`'s `animate` (reading it from the [client packages](../content/client-packages.md)).
Rules taken from creator-docs name the page they come from and are Confirmed.
The rest were not measured in Studio: each is marked Inference or Approximation, and each is worth a Studio recording.

## The Animate script

An R15 character that spawns without a child named `Animate` gets Roblox's own: a LocalScript whose Source is the packages' `avatar/scripts/humanoidAnimateR15.lua`, holding the children from `avatar/animations/humanoidR15AnimateChildren.rbxm` (the StringValues `idle`, `walk`, `run`, `jump`, `fall`, `climb` and the rest, each with its Animations, the NumberValue `ScaleDampeningPercent` and the BindableFunction `PlayEmote`).
That file's one root is a Folder `AnimationDefaultChildren`, while the script finds its values as its own children, so the Folder's children go straight under the script.
Rook ships neither file: both are read from the packages when the first character spawns ([content policy](../../design/policies.md#content-and-assets)).
Without them characters don't animate, and the log says so once.

- A place's own `Animate` in StarterCharacterScripts, or one inside a StarterCharacter, takes the default's place (Inference: as `Health` is replaced, which creator-docs StarterCharacterScripts confirms).
- R6 characters get no Animate: the packages hold no R6 script.
- The script runs on its player's client, as a LocalScript in the character does, so the client's Animator plays the tracks and poses its own copy of the rig.

## Loading tracks

`Animator:LoadAnimation(animation)` returns a new AnimationTrack for the Animation's `AnimationId`.
`Humanoid:LoadAnimation` and `AnimationController:LoadAnimation` do the same through their Animator, creating one when they have none (Confirmed: creator-docs Animator, "Humanoid:LoadAnimation() and AnimationController:LoadAnimation() will create an Animator if one does not already exist").

- The receiver must be in the DataModel; otherwise `LoadAnimation requires the <Class> object (<full name>) to be a descendant of the game object` (Inference: the wording developers quote).
- The track is named after the Animation and has no parent (Inference).
- An asset id's KeyframeSequence loads through the same queue as `InsertService:LoadAsset`, so `LoadAnimation` and `Play` never wait.
  Until it arrives the track plays at its start, moves no joint, and reads a `Length` of 0 (Inference: scripts that wait for `Length > 0` rely on this).
- `KeyframeSequenceProvider:RegisterKeyframeSequence` and `RegisterActiveKeyframeSequence` return an id under `rbxtemp://` that plays the given sequence as it is when the id is handed out (Inference: Roblox's temporary ids read `rbxtemp://`).
- `GetPlayingAnimationTracks` on an Animator, Humanoid or AnimationController lists the tracks that are playing; one fading out after `Stop` no longer counts (Inference).

## Tracks

- `Play(fadeTime, weight, speed)` and `Stop(fadeTime)` fade the weight linearly over `fadeTime` (Inference: linear), with the API dump's defaults of 0.1 seconds, weight 1 and speed 1 (Confirmed: API dump).
  `AdjustWeight(weight, fadeTime)` fades the same way; `AdjustSpeed(speed)` changes `Speed` at once.
- A stopped track starts over when played again; one still playing keeps its place (Inference).
- `AnimationPlayed` fires on the Animator, and on the Humanoid or AnimationController holding it, when a track starts (Inference for the holder's: the deprecated event is still fired).
- `Stopped` fires at once when `Stop` is called on a playing track, and `Ended` once its weight has faded to 0 and it moves nothing (Confirmed: creator-docs AnimationTrack.Stopped and AnimationTrack.Ended).
- A track that isn't looped stops at its end: `Stopped` fires and its weight fades out over its `Play` fade time, then `Ended` fires (Inference).
- `Looped` and `Priority` start as the sequence's, and setting them on the track overrides it.
- `TimePosition` can be set; it is kept within the clip (Inference).
- `GetTimeOfKeyframe(name)` returns the earliest keyframe of that name, and errors with `Could not find a keyframe by that name: <name>` otherwise (Inference: the wording).

## Keyframe sequences

A KeyframeSequence is read once into a clip: each joint's poses in time order, its named keyframes and its markers.
A Pose's name is the part its joint moves (`Part1` of the Motor6D), and its parent Pose names the joint's `Part0`; the top Pose, usually `HumanoidRootPart`, poses nothing itself.

- The clip's length is its last keyframe's `Time`.
- `KeyframeSequence.Priority` defaults to Action, the class default in the API dump.
- `KeyframeReached` fires for keyframes whose name isn't the default `Keyframe` (Confirmed: creator-docs AnimationTrack.KeyframeReached).
- `GetMarkerReachedSignal(name)` fires with the marker's `Value` as a KeyframeMarker of that name is passed.
  A keyframe's name fires before its markers (Inference).
- Keyframes, markers and `DidLoop` fire in the order play passes them, backward at a negative speed; a loop that passes the end reaches the keyframes at the start again (Inference).
- A Pose of `Weight` 0 keys nothing: it only holds the poses under it, which key their joints, and its own joint goes on between the keyframes that key it (Confirmed: DevForum announcement "Animation Bug Fix", 2018, poses "with a weight of zero be ignored when the animation plays").
  Roblox's own R15 idle variant has such placeholders for its arms, head and torsos on two keyframes of three (Observed).
- Other weights don't change the pose (Approximation: the same announcement says weights are used when interpolating between keyframes, without saying how; creator-docs marks `PoseBase.Weight` deprecated).
- `KeyframeSequence:AddKeyframe`, `Keyframe:AddPose`, `Keyframe:AddMarker`, `Pose:AddSubPose` and their `Remove` and `Get` partners parent and list children of the right class (Inference: other classes error).

## Easing

Between two poses of a joint, the earlier pose's `EasingStyle` and `EasingDirection` say how the joint moves to the later one (Inference: the animation editor sets easing on a keyframe for the segment after it).
Before the first pose and after the last the joint holds them.

- `Linear` and `Constant` (holds the pose until the next) are as named.
- `CubicV2`, `Elastic` and `Bounce` ease as TweenService's styles of those names (Inference).
- The legacy `Cubic` eases with In and Out swapped (Inference: why `CubicV2` was added).

## Blending

Each frame, a joint's `Transform` is made from every track that poses it.
Tracks are taken from the highest priority down while their weights add up to less than 1; tracks of one priority share in proportion to their weights, normalized when those pass 1 (Confirmed: creator-docs AnimationTrack.Priority and AnimationPriority, Core the lowest).

- What the weights leave goes to the joint's rest pose, the identity, so a track at half weight moves its joints half way (Inference).
- Rotations are averaged by weight as quaternions and positions linearly (Approximation: Roblox's exact blend isn't known; a Studio recording of two tracks at partial weights would settle it).
- A joint no track poses any longer goes back to the identity once, then is left alone, so scripts that set `Transform` themselves keep working when nothing plays.

## The frame

Animators pose their rigs after `RunService.PreAnimation` and before `PreSimulation` (Confirmed: creator-docs RunService.PreAnimation), so physics places the parts with this frame's pose.
Writing `Transform` doesn't fire `Changed` (Inference: as physics' own writes).

## Not done yet

- Tracks aren't replicated: other players see a character in its rest pose, and the server's copy of a client's rig never moves.
- Inverse kinematics, AnimationConstraints, FaceControls and layered clothing are not implemented.
- Characters' Animate script on R6 rigs.
