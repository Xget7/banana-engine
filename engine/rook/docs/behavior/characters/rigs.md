# Rigs and looks

Checked against Studio 0.744 on 2026-10-27.

What a player's character is built from: `rook_lua`'s `characters::rigs`
and `characters::appearance`, and `rook_engine`'s `rigs`.

## Which body

- StarterPlayer's `StarterCharacter`, a Model, is cloned as it is
  (creator-docs StarterPlayer).
- Otherwise the rig is StarterPlayer's `GameSettingsAvatar` (the game's
  avatar settings on Roblox; scripts can't set it): R6, R15, or the
  player's own with PlayerChoice.
  In a local place with no settings,
  Studio's playtest characters are R15 (observed).
- The model is named after the player, its `PrimaryPart` is the
  HumanoidRootPart.

Studio 0.744 builds a playtest character's R15 joints as
AnimationConstraints with BallSocketConstraints (the avatar joint
upgrade) and `Players:CreateHumanoidModelFromDescription` does the same in
Edit.
Rook keeps Roblox's Motor6Ds, which the archive's scripts reach for
by name (Motor6D is in 1,674 files).

## R15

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
Without the file, characters are R6.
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
/v1/users/{id}/avatar`, read for `playerAvatarType`, `bodyColors`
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

Implemented 2026-12-18 from creator-docs snapshot 2026-12-18T01:11:29Z; not yet compared with Studio.

- `HumanoidRigDescription:GetJointNames()` returns a fresh array of the 22 standard joint names in hierarchy order: Root, Waist, Spine, Chest, Neck, HeadBase, LeftClavicle, LeftShoulder, LeftElbow, LeftWrist, RightClavicle, RightShoulder, RightElbow, RightWrist, LeftHip, LeftKnee, LeftAnkle, LeftToeBase, RightHip, RightKnee, RightAnkle, RightToeBase.
- `GetR15JointNames()` returns the 15 names Root, Waist, Neck, LeftShoulder, LeftElbow, LeftWrist, RightShoulder, RightElbow, RightWrist, LeftHip, LeftKnee, LeftAnkle, RightHip, RightKnee, RightAnkle; `GetR6JointNames()` returns the 6 names Root, Neck, LeftShoulder, RightShoulder, LeftHip, RightHip.
- `GetJointFromName(name)` matches standard joint names and R15 body part names case-insensitively and returns the mapped joint reference, or nil when unmapped, cleared or destroyed; a missing or non-string argument raises the usual argument errors.
  The docs name `LeftLowerLeg` as a body part example; the full body-part mapping (LowerTorso to Root, UpperTorso to Waist, Head to Neck, each limb part to the joint that moves it) is Inference.
- `DigitsRigDescription:GetFingerControl(fingerIndex)` returns the stored control vector for finger 1 to 5 (Thumb, Index, Middle, Ring, Pinky): X extension in `[0, 1]`, Y lateral in `[-1, 1]`, Z axial in `[-1, 1]`.
  A new description starts at `(1, 0, 0)`, fully extended and untwisted (Inference: the default is not documented); controls are runtime state on the instance and are not serialized or replicated.
- `SetFingerControl(fingerIndex, control)` clamps each component to its documented range, stores it and drives the finger's mapped `Motor6D`, `AnimationConstraint` or `Bone` joints through their `Transform`: extension curls each of the three phalanges by `90 * (1 - X)` degrees around X, and lateral/axial rotate the proximal joint by up to 50 degrees each.
  The docs describe joint angles via Ptolemy's theorem on chain lengths; Rook's equal curl distribution is an Approximation, not a measured match.
- `GetFingerTip(fingerIndex)` returns `Vector3.zero` for a valid finger as documented. `SetFingerTip(fingerIndex, point)` computes a control from the vector between the parent part's position and the target and a chain length of three times the finger's `Size` (default 1 when unset or non-positive), then stores and applies it like `SetFingerControl`; it is an Approximation of the documented inverse kinematics and does not reproduce Roblox's Ptolemy solver.
- A finger index that is missing or not a number gives the standard number argument error; a non-integer or one outside 1 to 5 errors with `fingerIndex must be an integer from 1 to 5` (Inference).
  A missing or non-Vector3 control or point gives the standard argument error.

### Joint mapping and access

Audited 2026-12-20 against the pinned reflection database (0.744, `rook-reflection/data/members.json`) and the local Creator Hub snapshot (2026-12-18T21:25:37Z); not yet compared with Studio.
The Creator Hub pages document only the four methods above per class; the rest come from the pinned member dump.

Reached by game scripts (Security None), implemented:

- `HumanoidRigDescription:GetJoint(label)` returns the joint property the `Enum.RigLabel` names (`Root`, `Chest`, `HeadBase`, ...), or nil when unset or cleared.
  A destroyed joint is still returned, as the property itself still reads it (measured twice in Studio 0.751.0.7511598: the same destroyed `Motor6D` from `GetJoint` and `Chest`).
- `HumanoidRigDescription:SetJoint(label, joint)` sets that property.
  Any Instance is accepted, as assigning the property does; an explicit nil clears it; a label with no property on the class (a finger label, `Invalid`) does nothing.
- `HumanoidRigDescription:GetR15JointLabels()` returns a fresh array of the 15 `Enum.RigLabel` items of an R15 rig, in `GetR15JointNames` order.
- `HumanoidRigDescription:SetTposeAdjustment(label, transform)` writes the label's `<Label>TposeAdjustment` CFrame; a label without that property does nothing.
- `DigitsRigDescription:SetJoint(label, joint)` sets `Thumb1-3`, `Index1-3`, `Middle1-3`, `Ring1-3` or `Pinky1-3` the same way.
- The label argument is a `RigLabel` EnumItem, its number or its name.
  A wrong EnumItem or a non-enum value casts like any enum argument (`Unable to cast Material to RigLabel`, `Unable to cast Array to RigLabel`); a missing one is `Argument 1 missing or nil`.
- Inference: each label maps to the property of the same name, and the no-op for labels that don't belong to the class is not measured against Roblox. `GetJointFromName` still filters a destroyed joint; that is not measured against Roblox.

Denied to game scripts (RobloxScriptSecurity), answered with `The current thread cannot call '<name>' (lacking capability RobloxScript)` and deliberately not implemented:

- HumanoidRigDescription: `AutoRig`, `GetContainedJointLabels`, `GetJointLabels`, `GetJointRangeMax`, `GetJointRangeMin`, `GetJointSize`, `GetR6JointLabels`, `GetTposeAdjustment`, `SetJointRangeMax`, `SetJointRangeMin`, `SetJointSize`, `ShowVolumes`.
- DigitsRigDescription: `GetJoint`, `GetJointLabels`, `GetTposeAdjustment`, `SetTposeAdjustment`.

The corresponding joint, range, size and TposeAdjustment properties are scriptable (Security None), so scripts read and write them directly; only these methods are restricted.

## Humanoid limb queries

Measured in Studio 0.751.0.7511598 Edit on 2026-12-20 against detached R6 and R15 rigs in harness `out/relay-coverage/cycle17` and its validation captures; replay evidence is in `out/relay-coverage/be107-be220`.

`Humanoid:GetLimb(part)` and `Humanoid:GetBodyPartR15(part)` require `part` and the Humanoid to share a parent.
The cycle 17 capture checked an unparented part with a parented Humanoid, which errors for both methods; the regression suite also checks parts under another parent, parts detached after parenting and destroyed parts, expecting errors (those cases were not in the cycle 17 capture).
The checked-in regression also accepts a rig whose Model itself is detached from Workspace (Inference: from the 2026-12-17 fixture, not part of the 2026-12-20 capture).
Non-BasePart siblings and parts that are not limbs read `Enum.Limb.Unknown`; for `GetBodyPartR15` non-BasePart siblings read `Enum.BodyPartR15.Unknown` (existing regression; not re-measured in the cycle captures).

- `GetLimb` classifies by part name across both rig types: `Head` is Head; `Torso`, `UpperTorso` and `LowerTorso` are Torso; `Left Arm`, `LeftUpperArm`, `LeftLowerArm` and `LeftHand` are LeftArm; the right arm names are RightArm; the left leg names `Left Leg`, `LeftUpperLeg`, `LeftLowerLeg` and `LeftFoot` are LeftLeg; the right leg names are RightLeg; `HumanoidRootPart` and other names are Unknown.
- `GetBodyPartR15` classifies by exact R15 part name across both rig types: the 15 body part names return their own `Enum.BodyPartR15` item, `HumanoidRootPart` returns RootPart, and R6 part names such as `Torso`, `Left Arm`, `Right Leg` and `Left Leg` return Unknown.
- `RigType` does not change either mapping: the cycle 17 capture ran the names under both R6 and R15 and got identical answers.

Automated coverage: `rook-lua` tests `characters::humanoid` (`get_limb...`, `limb_queries...`, `get_body_part_r15...`).
