# Rigs and looks

Checked against Studio 0.744 on 2026-10-27.

What a player's character is built from: `rook_lua_characters`'s `characters::rigs`
and `characters::appearance`, and `rook_engine`'s `rigs`.

## Which body

- StarterPlayer's `StarterCharacter`, a Model, is cloned as it is
  (creator-docs StarterPlayer).
- Otherwise the rig is R15, whatever StarterPlayer's `GameSettingsAvatar` or the player's own avatar asks for (Difference: Roblox gives an R6 body where either asks for it; Rook's games are R15 only).
- The model is named after the player, its `PrimaryPart` is the
  HumanoidRootPart.

Studio 0.744 builds a playtest character's R15 joints as
AnimationConstraints with BallSocketConstraints (the avatar joint
upgrade) and `Players:CreateHumanoidModelFromDescription` does the same in
Edit.
Rook keeps Roblox's Motor6Ds, which the archive's scripts reach for
by name (Motor6D is in 1,674 files).
A built rig holds an Animator under its Humanoid (measured for R15, set `npc-tracks`; Inference for R6).

## R15

A generated R15 body's Humanoid holds `BodyHeightScale`, `BodyWidthScale`,
`BodyDepthScale`, `BodyTypeScale`, `BodyProportionScale` and `HeadScale`
as NumberValues at its description's scales, which `ApplyDescription`
updates; an R6 body holds none (measured in Studio 0.751.0.7511598).
A script that writes one of them, parents a new one to the Humanoid or sets `AutomaticScalingEnabled` to true rescales an R15 body inside that statement, after the value's `Changed` listeners have run: part sizes, attachments, joint positions, accessories and `HipHeight` follow.
The server rescales any Humanoid; a client rescales only rigs it made itself.
`BodyHeightScale`, `BodyWidthScale`, `BodyDepthScale` and `HeadScale` below 0.01 are written back as 0.01; `BodyTypeScale` and `BodyProportionScale` keep the written value and act within 0 to 1.
Removing a value changes nothing (all measured in Studio 0.751.0.7511598).
Studio leaves the parts of a model outside the world unsnapped until it is parented; Rook snaps them at once.

Roblox's own rig file, `avatar/characterR15DynamicHeadV2.rbxm` from its
client packages (or the install), loaded when the first R15 character
spawns: 15 MeshParts (the body meshes 7430070991 and on, the head
123480233606534, through asset delivery) with Motor6Ds, attachments and
`OriginalSize` values, and a Humanoid with `HipHeight` 2.
Studio's
`Players:CreateHumanoidModelFromDescription` with a new
HumanoidDescription builds the same parts, then scales them by the
description ([Looks](#looks)): a new description has `BodyTypeScale` 0.3
and `ProportionScale` 1, so the default body is not the file's size.
Without the file, R15 bodies are the [stand-in](#the-stand-in-r15).
(The older `characterR15.rbxm`,
which Rook read before 2026-10-27, is the 2017 body: `HipHeight` 1.35,
the head 2.15 above the root.)

The default body, from a new HumanoidDescription, R15, parented and
settled (offsets of part centers from the root part's; arms are
mirrored on Left):

| Part | Size | Offset from root |
|---|---|---|
| HumanoidRootPart | 2, 2, 1 | 0, 0, 0 |
| Head | 1.1590, 1.1820, 1.1606 | 0, 1.6738, 0 |
| UpperTorso | 1.9432, 1.6980, 1.0040 | 0, 0.2490, 0 |
| LowerTorso | 1.9914, 0.4007, 1.0040 | 0, -0.8000, 0 |
| RightUpperArm | 1.0011, 1.2416, 1.0019 | 1.4721, 0.4276, 0 |
| RightLowerArm | 1.0011, 1.1175, 1.0019 | 1.4721, -0.2021, 0 |
| RightHand | 0.9843, 0.3158, 1.0283 | 1.4721, -0.8659, 0 |
| RightUpperLeg | 0.9928, 1.3629, 0.9727 | 0.5, -1.4714, 0 |
| RightLowerLeg | 0.9928, 1.3007, 0.9728 | 0.5, -2.3339, 0 |
| RightFoot | 1.0089, 0.3120, 1.0011 | 0.5, -3.0365, 0 |

Its `HipHeight` is 2.1924: the feet's bottoms are 3.1924 below the
root's center.
Rook's default body has these sizes, its offsets within
0.0021 (the legs 0.4979 out, Studio's settled constraints 0.5) and
`HipHeight` 2.1925.
The PlayerModule's camera orbits 1.5 above the root,
inside the head just below its center.
Measured in Edit: detached, before it is
parented, the model still has the file's offsets (head 1.586 above the
root) with the scaled sizes.

Studio 0.744 builds a playtest character's R15 joints as
AnimationConstraints with BallSocketConstraints (the avatar joint
upgrade) and `CreateHumanoidModelFromDescription` does the same in
Edit.
Rook keeps the file's Motor6Ds, which the archive's scripts reach
for by name (Motor6D is in 1,674 files).
Body part meshes from other
descriptions are M11's.

## The stand-in R15

Without the rig file Rook builds its own R15, so a game never turns to R6 by itself.
It has the R15 part names, the 15 Motor6Ds with their rig attachments, the accessory attachments and a Humanoid with `HipHeight` 2.
The parts are plain boxes: a grey HumanoidRootPart Part and 15 MeshParts with no mesh.
Before scaling their sizes are the default body's divided by the default description's factors, so scaled they match the table above; the head is a 1.2 cube.
The positions of its joints are Rook's own approximation.
A body is R6 only when a script builds it or a saved model or the StarterCharacter is one.

## R6

Built by Rook from Studio's: Head (2, 1, 1) with a Head SpecialMesh at
scale 1.25 and the `face` Decal (`rbxasset://textures/face.png`), Torso
(2, 2, 1) with an empty `roblox` Decal, arms and legs (1, 2, 1), and an
invisible HumanoidRootPart (2, 2, 1, Medium stone grey, `CanCollide`
off).
Only the Head and Torso collide.
In Studio's child order: Head,
Torso, Left Arm, Right Arm, Left Leg, Right Leg, Humanoid,
HumanoidRootPart.

Motor6Ds (C0 and C1 share each rotation, given as rows):

| Joint | In | Part1 | C0 | C1 | Rotation |
|---|---|---|---|---|---|
| Right Shoulder | Torso | Right Arm | (1, 0.5, 0) | (-0.5, 0.5, 0) | (0,0,1 / 0,1,0 / -1,0,0) |
| Left Shoulder | Torso | Left Arm | (-1, 0.5, 0) | (0.5, 0.5, 0) | (0,0,-1 / 0,1,0 / 1,0,0) |
| Right Hip | Torso | Right Leg | (1, -1, 0) | (0.5, 1, 0) | (0,0,1 / 0,1,0 / -1,0,0) |
| Left Hip | Torso | Left Leg | (-1, -1, 0) | (-0.5, 1, 0) | (0,0,-1 / 0,1,0 / 1,0,0) |
| Neck | Torso | Head | (0, 1, 0) | (0, -0.5, 0) | (-1,0,0 / 0,0,1 / 0,1,0) |
| RootJoint | HumanoidRootPart | Torso | (0, 0, 0) | (0, 0, 0) | (-1,0,0 / 0,0,1 / 0,1,0) |

Attachments, all unrotated: Hair and Hat (0, 0.6, 0), FaceFront
(0, 0, -0.6) and FaceCenter on the Head; Neck (0, 1, 0), BodyFront and
BodyBack (0, 0, ∓0.5), Left and Right Collar (∓1, 1, 0), Waist Front,
Center and Back (0, -1, ∓0.5 or 0) on the Torso; Shoulder (0, 1, 0) and
Grip (0, -1, 0) on each arm; Foot (0, -1, 0) on each leg.

## Looks

A player's look comes from the `avatar` web domain
([web endpoints](../../design/web-endpoints.md)): `GET
/v1/users/{id}/avatar`, read for `bodyColors`
(BrickColor numbers) and `scales`.
The first spawn waits for the answer,
for at most 5 seconds ([the first spawn's wait](looks.md#the-first-spawns-wait)).
With no endpoint, or when it fails, the look is Roblox's classic
default: Bright yellow head and arms, Bright blue torso, Br. yellowish
green legs.

The body is painted, gets a `Body Colors` BodyColors, and its Humanoid a
HumanoidDescription of the look (Studio's characters carry both).
An R15
body whose Humanoid has `AutomaticScalingEnabled` is scaled: each part
by its Rthro blend times the classic scales, its attachments and its
joints' ends by its part's factor (to within 1e-4 in Studio), and
`HipHeight` becomes how far the legs reach below the root part's bottom.

- Classic: width, height and depth (the root part's too), the head by
  `HeadScale` alone.
- Rthro blend: from 1 toward the part's factor at `BodyTypeScale` 1, by
  `BodyTypeScale`; that factor goes from wide to slender by
  `ProportionScale`.
  Both blends are linear (measured at six pairs, to
  within 1e-5).
  Right parts as Left:

| Part | Wide (proportion 0) | Slender (proportion 1) |
|---|---|---|
| Head | 0.942, 0.942, 0.942 | 0.896289, 0.942, 0.896289 |
| UpperTorso | 1.033, 1.309, 1.14 | 0.905346, 1.204232, 1.013333 |
| LowerTorso | 1.033, 1.309, 1.14 | 0.985687, 1.004605, 1.013333 |
| UpperArm, LowerArm | 1.129, 1.342, 1.132 | 1.003556, 1.207921, 1.006222 |
| Hand | 1.066, 1.174, 1.231 | 0.947556, 1.174, 1.094222 |
| UpperLeg | 1.023, 1.506, 1.023 | 0.976145, 1.40093, 0.909333 |
| LowerLeg | 1.023, 1.506, 1.023 | 0.976145, 1.300518, 0.909333 |
| Foot | 1.079, 1.267, 1.129 | 1.02958, 1.133274, 1.003556 |

With HeightScale 1.05, WidthScale 0.8, DepthScale 0.9 and HeadScale 1.1
on top of the defaults, Studio's root part was 1.6, 2.1, 0.9 and
`HipHeight` 2.3020, every part matching the product.
These are parts
whose `AvatarPartScaleType` is Classic (none set, as in the file);
other scale types are M11's.

`Humanoid:ApplyDescription` paints and rescales the same way, from the
applied description's scales to the new ones, and keeps a copy;
`GetAppliedDescription` returns a copy of it.
`Players:GetHumanoidDescriptionFromUserId` reads the same avatar answer
into a new HumanoidDescription.
Body part meshes, clothes, accessories
and faces from descriptions are in [Looks](looks.md); animations from
descriptions are M11's.

### Emotes

A HumanoidDescription keeps the emotes a player owns (`GetEmotes`: name
to animation asset ids) and the ones on the emote wheel
(`GetEquippedEmotes`: `{Slot, Name}` tables by slot) in two string
properties, as Roblox does, so copies and saved files carry them:
`EmotesDataInternal` is `name^id^id^\` per emote by name, and
`EquippedEmotesDataInternal` `slot^name\` per slot.
Studio writes a name
holding `^` as it is; Rook reads the ids as the whole numbers ending an
entry.
Measured in Studio:

- A new description has none: both return empty tables.
- `SetEmotes` turns number keys into names (`5` is `"5"`) and drops ids
  that aren't whole numbers (`1.5`, `"7"`) and names left with none.
  `AddEmote` adds an id once; `RemoveEmote` of a name it doesn't have
  does nothing.
- Owned ids are stored ascending with duplicates removed.
  Measured in Studio
  0.751.0.7511598: adding `1, 2, 1, 0, -1` to `Wave` reads `-1,0,1,2`, and
  adding `40, 10, 10` reads `10,40` after each add; zero and negative ids
  stay in the list. `SetEmotes` applies the same normalization (Inference:
  the probes set owned ids with `AddEmote`, but Studio stores one sorted
  id list per name).
- `SetEquippedEmotes` reads the list up to its first nil.
  A name alone
  takes the next slot counting names alone from 1; a `{Slot, Name}`
  table takes its slot, rounded (2.5 is 3), any number, 0 and below too;
  anything else is skipped, and a later entry for a slot replaces an
  earlier one.
  A table with no first item but other keys is a
  Dictionary: `Unable to cast Dictionary to Array`.
  Equipped order is the slot order: duplicate names and names the
  description does not own stay in their slots (measured: equipping
  `"Missing"` gives 1 slot, and equipping `"Wave", "Wave"` gives 2 slots;
  equipping does not change `GetEmotes()`).
- `EmotesChanged` and `EquippedEmotesChanged` fire with the new tables
  after every set and add, even one that changes nothing, and after a
  remove that removed.

Measured 2026-12-20 against Studio Edit 0.751.0.7511598 in
`out/relay-coverage/cycle16` (two identical Studio runs per probe); the
dedicated native replay in
`out/relay-coverage/cycle16-be244-be194/native-replay` matched `emote` (17
rows) and `order` (20 rows) twice, and the local `descriptions` tests pass.

A player's own emotes (Studio's character came with the account's) are
M11's local avatar; until then characters have none.

## Rig descriptions

Implemented 2026-12-18 from creator-docs snapshot 2026-12-18T01:11:29Z.
The finger defaults and the `SetJoint` denial were compared with Studio 0.751.0.7511598 Play (harness `out/relay-coverage/world-batches/motion-play`, probes `digits_rig_controls` and `humanoid_rig_names`); the rest was not.

- `HumanoidRigDescription:GetJointNames()` returns a fresh array of the 22 standard joint names in hierarchy order: Root, Waist, Spine, Chest, Neck, HeadBase, LeftClavicle, LeftShoulder, LeftElbow, LeftWrist, RightClavicle, RightShoulder, RightElbow, RightWrist, LeftHip, LeftKnee, LeftAnkle, LeftToeBase, RightHip, RightKnee, RightAnkle, RightToeBase.
- `GetR15JointNames()` returns the 15 names Root, Waist, Neck, LeftShoulder, LeftElbow, LeftWrist, RightShoulder, RightElbow, RightWrist, LeftHip, LeftKnee, LeftAnkle, RightHip, RightKnee, RightAnkle; `GetR6JointNames()` returns the 6 names Root, Neck, LeftShoulder, RightShoulder, LeftHip, RightHip.
- `GetJointFromName(name)` matches standard joint names and R15 body part names case-insensitively and returns the mapped joint reference, or nil when unmapped or cleared; a destroyed joint is still returned (measured in Studio 0.751.0.7511598); a missing or non-string argument raises the usual argument errors.
  The docs name `LeftLowerLeg` as a body part example; the full body-part mapping (LowerTorso to Root, UpperTorso to Waist, Head to Neck, each limb part to the joint that moves it) is Inference.
- `DigitsRigDescription:GetFingerControl(fingerIndex)` returns the stored control vector for finger 1 to 5 (Thumb, Index, Middle, Ring, Pinky): X extension in `[0, 1]`, Y lateral in `[-1, 1]`, Z axial in `[-1, 1]`.
  A new description starts every finger at `(0, 0, 0)` (measured); controls are runtime state on the instance and are not serialized or replicated.
- `SetFingerControl(fingerIndex, control)` clamps each component to its documented range and stores it; it leaves the mapped joints' `Transform` alone (measured, `studio-queue/rigs-meshes`, `finger_joints`, with `Motor6D`, `Bone` and `AnimationConstraint` joints on an anchored part; what makes a finger move is not measured).
- `GetFingerTip(fingerIndex)` returns `Vector3.zero`, and `SetFingerTip(fingerIndex, point)` leaves the stored control and the joints alone (measured, same probe).
- A finger index is rounded to a whole number, and one outside 1 to 5 is ignored and reads zero (measured, same probe; Inference for the rounding direction).
  A missing index or one that is not a number gives the standard number argument error (Inference).
  A missing or non-Vector3 control or point gives the standard argument error.

### Joint mapping and access

Audited 2026-12-20 against the pinned reflection database (0.744, `rook-reflection/data/members.json`) and the local Creator Hub snapshot (2026-12-18T21:25:37Z); not yet compared with Studio.
The Creator Hub pages document only the four methods above per class; the rest come from the pinned member dump.

Reached by game scripts (Security None), implemented:

- `HumanoidRigDescription:GetJoint(label)` returns the joint property the `Enum.RigLabel` names (`Root`, `Chest`, `HeadBase`, ...), or nil when unset or cleared.
  A destroyed joint is still returned, as the property itself still reads it (measured twice in Studio 0.751.0.7511598: the same destroyed `Motor6D` from `GetJoint` and `Chest`).
- `HumanoidRigDescription:SetJoint(label, joint)` sets that property from the command bar and Roblox's own scripts.
  A game script is denied with `The current thread cannot call 'SetJoint' (lacking capability PluginOrOpenCloud)` (measured on both classes) and assigns the property itself instead.
  Any Instance is accepted, as assigning the property does; an explicit nil clears it; a label with no property on the class (a finger label, `Invalid`) does nothing.
- `HumanoidRigDescription:GetR15JointLabels()` returns a fresh array of the 15 `Enum.RigLabel` items of an R15 rig, in `GetR15JointNames` order.
- `HumanoidRigDescription:SetTposeAdjustment(label, transform)` writes the label's `<Label>TposeAdjustment` CFrame; a label without that property does nothing.
- `DigitsRigDescription:SetJoint(label, joint)` sets `Thumb1-3`, `Index1-3`, `Middle1-3`, `Ring1-3` or `Pinky1-3` the same way.
- The label argument is a `RigLabel` EnumItem, its number or its name.
  A wrong EnumItem or a non-enum value casts like any enum argument (`Unable to cast Material to RigLabel`, `Unable to cast Array to RigLabel`); a missing one is `Argument 1 missing or nil`.
- Inference: each label maps to the property of the same name, and the no-op for labels that don't belong to the class is not measured against Roblox.

Denied to game scripts (RobloxScriptSecurity), answered with `The current thread cannot call '<name>' (lacking capability RobloxScript)` and deliberately not implemented:

- HumanoidRigDescription: `AutoRig`, `GetContainedJointLabels`, `GetJointLabels`, `GetJointRangeMax`, `GetJointRangeMin`, `GetJointSize`, `GetR6JointLabels`, `GetTposeAdjustment`, `SetJointRangeMax`, `SetJointRangeMin`, `SetJointSize`, `ShowVolumes`.
- DigitsRigDescription: `GetJoint`, `GetJointLabels`, `GetTposeAdjustment`, `SetTposeAdjustment`.

The corresponding joint, range, size and TposeAdjustment properties are scriptable (Security None), so scripts read and write them directly; only these methods are restricted.

## Humanoid limb queries

Measured in Studio 0.751.0.7511598 Edit on 2026-12-20 against detached R6 and R15 rigs in harness `out/relay-coverage/cycle17` and its validation captures; replay evidence is in `out/relay-coverage/be107-be220`.

`Humanoid:GetLimb(part)` and `Humanoid:GetBodyPartR15(part)` require `part` and the Humanoid to share a parent.
A nil part raises `GetLimb must be passed a non-nil part.` or `GetBodyPartR15 must be passed a non-nil part.` (measured in Play, harness `out/relay-coverage/world-batches/motion-play`, probe `humanoid_limb_queries`).
The cycle 17 capture checked an unparented part with a parented Humanoid, which errors for both methods; the regression suite also checks parts under another parent, parts detached after parenting and destroyed parts, expecting errors (those cases were not in the cycle 17 capture).
The checked-in regression also accepts a rig whose Model itself is detached from Workspace (Inference: from the 2026-12-17 fixture, not part of the 2026-12-20 capture).
Non-BasePart siblings and parts that are not limbs read `Enum.Limb.Unknown`; for `GetBodyPartR15` non-BasePart siblings read `Enum.BodyPartR15.Unknown` (existing regression; not re-measured in the cycle captures).

- `GetLimb` classifies by part name across both rig types: `Head` is Head; `Torso`, `UpperTorso` and `LowerTorso` are Torso; `Left Arm`, `LeftUpperArm`, `LeftLowerArm` and `LeftHand` are LeftArm; the right arm names are RightArm; the left leg names `Left Leg`, `LeftUpperLeg`, `LeftLowerLeg` and `LeftFoot` are LeftLeg; the right leg names are RightLeg; `HumanoidRootPart` and other names are Unknown.
- `GetBodyPartR15` classifies by exact R15 part name across both rig types: the 15 body part names return their own `Enum.BodyPartR15` item, `HumanoidRootPart` returns RootPart, and R6 part names such as `Torso`, `Left Arm`, `Right Leg` and `Left Leg` return Unknown.
- `RigType` does not change either mapping: the cycle 17 capture ran the names under both R6 and R15 and got identical answers.

Automated coverage: `rook-lua` tests `characters::humanoid` (`get_limb...`, `limb_queries...`, `get_body_part_r15...`).

## Building and replacing rig parts

Compared with Studio 0.751.0.7511598 Play (harness `out/relay-coverage/world-batches/motion-play`, probe `humanoid_rig_build`).

- `Humanoid:BuildRigFromAttachments()` joins each pair of parts whose attachments share a `RigAttachment` name.
  A joint that already has the pair's name is kept, so a second call adds nothing.
  An AnimationConstraint with that name takes the pair's attachments (Inference).
- `StarterPlayer.AvatarJointUpgrade` picks what the build adds.
  A file saves it as `AvatarJointUpgrade_SerializedRollout`, 0 for Default, 1 for Disabled and 2 for Enabled, and a script cannot read it.
  Measured in Studio 0.751.0.7511598 Play, harness `out/be568-joint-controls`, `out/be568-saved-control`, `out/be568-scale-control` and `out/be568-detail`.
- With Enabled on an R15 Humanoid, a joint that no existing joint names becomes a kinematic `AnimationConstraint` with `MaxForce` 0 and `MaxTorque` 3000.
  A saved `Motor6D` is kept and gets no ball socket.
  The R15 bodies the engine makes, for a player's spawn and respawn and for `CreateHumanoidModelFromDescriptionAsync`, get the same build; a `StarterCharacter` keeps its own joints.
- Each new `AnimationConstraint` but `Root` gets a `<Joint>BallSocket` under the outer part, on the two rig attachments, unless the part already has one.
  The shoulders use a turned `JointRotation` attachment inside each rig attachment.
  `BreakJoints` removes the `AnimationConstraint`s and leaves the sockets and no-collision constraints, which the next build keeps.
  A death removes them on both sides when the server owns the NPC, and only on the client when a client does (measured in both engines, `verify-568-death43/explicit`).
- A death that breaks joints also turns off the socket each joint's name points at, the first `<Joint>BallSocket` under each outer part, on the side that removes the joints, for NPCs and players alike.
  On an NPC, a script that turns such a socket back on finds it off again; this was not measured on a player.
  A death with `RequiresNeck` false leaves an NPC's joints and sockets alone.
- An R15 `HumanoidRootPart` weighs 10 after its Humanoid dies with `BreakJointsOnDeath` true, anchored or not, until its `Size` changes.
- An R15 NPC that dies with `BreakJointsOnDeath` false, anchored or not, keeps its `AnimationConstraint`s with `Enabled` false.
  These three rules are Studio sets `be631-death` and `be631-deadheld`.
  Studio's server also removes a client-owned dead NPC's joints after a script writes to its sockets, which Rook does not do.
  Rook's exception: Studio gives a loose NPC near a player to that client by itself, and Rook leaves it to the server.
  The owning client reads `GetState()` as `Dead` from the first frame after the death, before its controller steps (Studio 0.751.0.7511598, set `be029-npcdeath`, explicit owner, R6).
- A socket's `MaxFrictionTorque` is a number per joint times the outer part's mass at the build.

  | Joint | Torque per mass | `UpperAngle` | Twist |
  | --- | --- | --- | --- |
  | Neck | 48.784 | 45 | -40 to 40 |
  | Waist | 17.473 | 20 | -40 to 20 |
  | Shoulder | 54.994 | 110 | -85 to 85 |
  | Elbow | 71.229 | 20 | 5 to 120 |
  | Wrist | 72.325 | 30 | -10 to 10 |
  | Hip | 26.076 | 40 | -5 to 80 |
  | Knee | 76.465 | 5 | -120 to -5 |
  | Ankle | 114.491 | 10 | -10 to 10 |

  Denser parts and scaled models follow the mass (harness `out/be568-friction`, `out/be568-density`).
  The waist, wrist and ankle numbers also give the generated rig's torques from its differently shaped parts, taken as blocks of density 0.7.
- The build also adds the `NoCollisionConstraint`s of the pairs whose two parts are in the model, each under its `Part0` and named after its `Part1`: 19 on a whole R15 rig, and only `Head` to `HumanoidRootPart` on R6.
- With Disabled or no saved value, Rook makes a `Motor6D` and no constraints.
  Studio with a saved Default does what it does with Enabled; Rook treats Default as Disabled until that is decided.
- A `BallSocketConstraint` also holds through an `Attachment` nested once under a part's `Attachment`, as the shoulder sockets use.
  The joint is at the two `CFrame`s composed, and follows the parent attachment when it moves or changes parent.
  Measured twice in Studio 0.751, harness `out/verify-568-shoulders`.
  Inference: such a pair passes through each other and shares one network ownership mechanism, as a direct socket's does.
  Adding a nested socket does not reset an explicit network owner in Rook.
  Other constraints, movers and deeper nesting are not measured, and Rook does not join them.
- Gaps against Enabled Studio:
  - Studio also builds the joints of a rig with `AutomaticScalingEnabled` when it is parented.
  What the rest of the change needs is in the [design](../../roadmap/m11-animation-constraint-joints.md).
- `Humanoid:ReplaceBodyPartR15(bodyPart, part)` destroys the old part and puts `part` in the character under its own name, with its own size and place and the old part's `CanCollide` (measured with a part that has no attachments).
  It returns true when `part` has another name than the limb (measured).
  A nil or non-BasePart replacement raises `ReplaceBodyPartR15 must be passed a non-nil BasePart.` (measured).
- On a rig that has the upgraded joints, the replacement gets an `AnimationConstraint` and a `BallSocketConstraint`, and its neighbor a `NoCollisionConstraint` (measured).
  Rook also remakes the sockets and no-collision pairs of the neighboring parts that pointed at the destroyed part (Inference).
  A part held by a `Motor6D` keeps one (Inference).
  The friction torque of the remade sockets is not measured.
- Rook scales and joins a replacement that has a `RigAttachment` as `BuildRigFromAttachments` does (Inference).
  A probe that swaps in a part with rig attachments would settle it.

## Humanoid statuses

The deprecated status methods do nothing in Studio 0.751.0.7511598 Play (measured, harness `out/relay-coverage/world-batches/motion-play`, probe `humanoid_status`).

- `AddStatus`, `HasStatus`, `RemoveStatus` and their `Custom` forms return false, and `GetStatuses` returns an empty table.
- No `Status` child is created and no status event fires.
- A string that names no `Enum.Status` item is accepted.

## Humanoid death collision query

Implemented on 2026-12-21 against the local Creator Hub snapshot 2026-12-18T21:25:37Z (`Humanoid.md` lines 2322-2367) and the pinned 0.744.0.7441077 reflection database.
Creator Hub declares `Humanoid:GetCanCollideOnDeath(part: BasePart, fallback: boolean): boolean` with Security None, but pinned reflection does not list it. `rook-lua` registers it as a runtime Humanoid member in `api/instance/lookup.rs` and dispatches it to `api/methods/characters/avatar_rules.rs`; reflection still omits it.

For an R15 character, the method recognizes the 15 R15 body-part names only as direct `BasePart` children of the Humanoid's parent `Model`.
With `CollisionMode.SingleCollider`, body parts return `BodyPartsCollidableOnDeath` for either fallback value and `HumanoidRootPart` returns false.
With `CollisionMode.Default` and `BodyPartsCollidableOnDeath` false, body parts and `HumanoidRootPart` return false.
With default rules, or no supported rule decision, those parts and the root return the fallback value.
R6 characters, accessory and tool handles, custom and non-direct-child parts, and parts outside the character return fallback.
The query reads applied-rule state rather than the current Humanoid state, keeps the same answer across a server Dead transition, and does not change part collision flags.
A nil or non-BasePart part argument raises an error.
Missing and string fallbacks also raise errors.
Studio accepted numeric fallbacks on Head and HumanoidRootPart, returning false for 0 and true for 1 and 2.

Rule state is stored beside the applied collider state in `Looks` and retained when the server Dead transition removes the collider, then dropped when the character is forgotten.
On 2026-12-21, Studio 0.751.0.7511598 ran the paired server and client probes twice in the local Glasswake-API world.
The harness captures are under `out/relay-coverage/world-batches/night1/`.

- In `death-reasons-fixed-r2`, calling `ApplyAvatarRulesAsync` on a detached R15 rig with table, instance or nil input raised `AvatarSettings service not found`.
  The same inputs succeeded in Workspace in `avatar-context-r2`.
- In harness `out/relay-coverage/world-batches/motion-play`, probe `humanoid_avatar_rules`, a number, a string or a Part raised `Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one`.
  A table without a filled `AvatarRules` table raised `Humanoid::ApplyAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category`, and an R15 character without its root raised `Humanoid::ApplyAvatarRulesAsync() Humanoid has no HumanoidRootPart`.
- In `avatar-transition-r2`, the same rig accepted rules in ReplicatedStorage and Workspace.
  Removing the rig from the DataModel made the next call fail.
  The existing collider and death collision decisions persisted immediately and after 0.1 seconds.

`CollisionMode.Legacy` is accepted in a rules table and on the instance, because Creator Hub lists it as a mode.
It leaves the collision shapes as they are: Creator Hub gives no size for the inner boxes of that mode.
`TouchAndQueryDetectionMode.UseHitbox` works only with `CollisionMode.SingleCollider`, as Creator Hub states.
The collider and the hitbox stand with their bottom `HipHeight` below the root part's bottom, whatever the other parts reach and whether or not they are joined (measured for the collider, `studio-queue-7/avatar`, `collider_reach_joined`, and `studio-queue-5/avatar`, `collider_accessories`; the hitbox is inferred).
With an avatar collider the `HumanoidRootPart` and the 15 R15 body parts that are direct children of the character lose `CanCollide`, and `CanTouch` and `CanQuery` too unless the mode is `UseParts`, the root part in either mode; a direct part of any other name keeps its flags (measured, harness `out/relay-coverage/studio-queue/avatar-audio`, probe `avatar_reset_flags`).
An accessory's `Handle` takes the body parts' flags and keeps them after the collider goes, while tools and parts nested deeper are left alone (measured, `studio-queue-5/avatar`, `collider_accessories`).

On entering Workspace and on each change of state, a humanoid without an avatar collider sets `CanCollide` on its own rig's part names (measured, sets `fall/collide` and `fall/states`, both rigs):

| State | Torso parts | Arms and legs |
| --- | --- | --- |
| `Running`, `GettingUp`, `Freefall`, `Landed`, `Seated`, `PlatformStanding`, `Climbing` | on | off |
| `Jumping` | off | off |
| `FallingDown`, `Ragdoll`, `Physics`, `Swimming`, `Flying`, `Dead` | on | on |

These writes fire no `Changed` or `GetPropertyChangedSignal` on the server or the client, while a script's own write fires on both (measured, sets `collide-floor` and `collide-write`).
A script's write stays until the next change of state.
On R15 the server also turns accessory handles off (a client leaves them to the server or to the avatar rules, `studio-queue-5/avatar`, `collider_accessories`); R6 handles are unmeasured.
The head, the root part and other parts keep their flags.
A spawned R15 head does not collide on a body that wears the player's own look; with appearance loading off, or with a description that names no head, it does (measured, set `joint-gaps-player`, probe `head_collision`).
A description that names a head asset leaves it not colliding, with appearance loading on or off (measured, set `limb-load`).
The head still collides inside `CharacterAdded` and stops before the character enters Workspace (measured, set `limb-frames`).
On the server a character that replaces one holds its limbs colliding while its Humanoid is `FallingDown` there ([movement](movement.md)); Rook has no such frames.
Outside Workspace `GetState()` reads `None`.
Applying the default rules again does not restore what the flags were: all three become true on `HumanoidRootPart`, `UpperTorso` and `LowerTorso`, and `CanCollide` stays false on the others (measured, also for parts whose flags were all off before).
`Humanoid.UsesAvatarCollider` is true while the character has an avatar collider, and a script write refuses for lacking the `NotAccessible` capability (measured 2026-12-22).
The queued harness probes `avatar-rules/death_rules` and `avatar-rules/collider_rules` cover these.

Limits and uncertainty: `AvatarCollisionRules` instances carry `BodyPartsCollidableOnDeath`, `HitboxSize` and `TouchAndQueryDetectionMode` through the reflection supplement, because the pinned database predates them.
The documented case where an avatar collider's Dead override keeps body-part collisions off despite the rules requesting them has no supported rule path here and remains unmeasured.
Rule state is kept per runtime and is not reconstructed for a character replicated to a separate client runtime; the client regression covers local client rules and the same-world client context, not cross-runtime replication.
Error precedence for a detached rig that also lacks a character model or root part remains unmeasured.
