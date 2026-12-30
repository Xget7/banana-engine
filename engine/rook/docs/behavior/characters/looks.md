# Looks

Not yet checked against Studio: written on 2026-12-12 from creator-docs, Roblox's client packages and the avatars of users 1 and 156, with everything else marked Inference or Approximation.

What a player's character wears from their avatar: accessories, classic clothes, a face, a head and body parts.
The body's colors and scales come first, as [Rigs and looks](rigs.md#looks) describes.
`rook_lua_characters`'s `characters` modules `dressing`, `wearing`, `accessories` and `worn` put things on; `rook_scene`'s `look::clothing` draws classic clothes.

## Which avatar

- The look is the avatar of the player's `CharacterAppearanceId`, which a joining player's is set to their `UserId` (Confirmed: creator-docs Player.CharacterAppearanceId).
- With `CanLoadCharacterAppearance` false the player keeps the default look and nothing is fetched (Confirmed: creator-docs Player.CanLoadCharacterAppearance).
  StarterPlayer's `LoadCharacterAppearance` is copied to it on join, as its other player defaults are.
- The avatar API's `assets` list (`GET /v1/users/{id}/avatar` on the `avatar` web domain) says what is worn, each asset by id and asset type.
  Each type goes in the HumanoidDescription property creator-docs names for it (Confirmed: creator-docs HumanoidDescription): hats, hair, face, neck, shoulder, front, back and waist accessories as comma-separated id lists, and `Shirt`, `Pants`, `GraphicTShirt`, `Face`, `Head`, `Torso`, `LeftArm`, `RightArm`, `LeftLeg` and `RightLeg` as one id each.
- A dynamic head (asset type 79) is held as the description's `Head` (Inference: the avatar API lists no classic head beside one).
- Types with no property here (animations, emotes, layered clothing) are left out.
- An accessory list keeps the whole numbers between its commas, each once; blanks and words are skipped (Inference: Studio's parsing of bad lists isn't documented).
- `rook-player --user-id N` picks the player's user id; it is 1 unless given.

## Loading

Every asset is fetched by id as a published model through the content loader, the way `InsertService:LoadAsset` loads one, so it comes from the same place and with the same limits as any other asset.

Once every asset has come or failed, they go on together, in this order: body parts, then the head, clothes, the face and accessories (Inference: Roblox's order isn't documented; a fixed one gives the same character whatever order the downloads finish in).
Then `Player.CharacterAppearanceLoaded` fires with the character, and `Player:HasAppearanceLoaded()` is true (Confirmed: creator-docs Player.CharacterAppearanceLoaded).
It doesn't fire for a StarterCharacter, which is used as it is (Confirmed: same page).
A spawn fires it after `CharacterAdded` and before the character is parented, and a `LoadCharacter` with `CanLoadCharacterAppearance` false doesn't fire it (measured, set `limb-frames`). A look whose assets are still downloading goes on after the parenting.
A body part that goes on before the parenting keeps its own `CanCollide`, so the arms and legs collide when `CharacterAppearanceLoaded` fires and the Humanoid turns them off once the character enters (measured, sets `limb-frames` and `limb-parts103`).
Each client hears the same once the look has replicated to it: `CharacterAppearanceLoaded` fires there after the changes that put the look on have arrived, and `HasAppearanceLoaded()` is true from then (Inference: creator-docs list neither as server-only, and LocalScripts wait on them; not checked against Studio).
A client that joins later finds the looks already on as loaded, and hears nothing for them (Inference: nothing fires for what happened before a join).

An asset that can't be had leaves its slot as the plain look, with one warning in the output, never an error:

- `Player1's Face asset 7 not authorized: it keeps the plain look there` when asset delivery refuses it;
- `... not found: ...` when it doesn't exist, `... didn't download: ...` for any other failure;
- `Player1's Shirt asset 7 holds nothing to wear there` when the model has nothing that slot can use.

Measured on 2026-12-12: asset delivery refuses some assets to clients that aren't signed in, with "Authentication required to access Asset".
These were refused: the dynamic head mesh 71328654506949 and its texture 96037266319483 (user 1), the R15 rig file's head mesh 123480233606534, and the T-shirt 1142116 (user 156).

### The first spawn's wait

The first spawn of a player waits for their avatar's answer before the character is made, so it is built in its own look rather than changed afterwards.
That wait is bounded: after 5 seconds of server time with no answer, the player spawns in the default look, with the warning `Player1's avatar didn't come within 5 s: they spawn with the default look` (Rook's choice: Roblox's own wait isn't documented, and a player with no character sees nothing at all).
A failed answer (`HttpError: ConnectFail` and the like) ends the wait at once, in the default look.

A run stepped in lockstep (headless runs, tests, screenshots) waits for the answer itself, bounded by the request's timeout, since its simulated time outruns any network; each of its frames also waits for the assets characters' looks are loading, so the first screenshot already shows them.

## Accessories

`Humanoid:AddAccessory(accessory)` parents it to the character and welds its `Handle` to the body part holding the character's attachment named like one of the Handle's, so the two attachments meet (Confirmed: creator-docs Humanoid:AddAccessory).

- On an R15 Humanoid with `AvatarJointUpgrade` Enabled the joint is a `RigidConstraint` named `AccessoryRigidConstraint`, also for an accessory parented without `AddAccessory`; it is one assembly and stays through death and `BreakJoints` (measured, Studio 0.751.0.7511605, set `be568-accessory`; which attachment is `Attachment0` is inferred).
- The weld is a Weld named `AccessoryWeld`, a child of the Handle (Confirmed: creator-docs Accessory says a Weld; the name is Observed in Roblox's characters).
  Part0 is the Handle with its attachment's frame as C0, Part1 the body part with its own as C1 (Inference: the frames that make the attachments meet).
- A userdata that is no Instance raises `AddAccessory should be passed a valid Accessory object.` (measured, set `sweep-03`).
- Only the body's own attachments count, not those inside other accessories.
- With no matching attachment the accessory stays parented and loose.
- An accessory whose Handle has no attachment at all, in a model with a `Humanoid` and a part named `Head` under `Workspace`, gets a `Weld` named `HeadWeld` in the `Head` at once, Part0 the `Head`, Part1 the Handle, C0 half a stud up and C1 identity; an anchored Handle does not move (measured, `studio-queue-7/avatar`, `head_weld`).
  Taking the accessory out removes the weld at once on the server, while a client still has it 3 frames later (measured).
- `GetAccessories` lists the character's Accessory children; `RemoveAccessories` destroys them (Confirmed: creator-docs).
- An accessory put on from an avatar gets the `AccessoryType` of the property it came from (Confirmed: creator-docs Accessory.AccessoryType).
  Its Handle stops colliding (Inference: worn hats don't catch on doorways).
- An accessory's parts add no mass to the character's assembly and never become its root (Confirmed: creator-docs Accoutrement, its parts are massless once attached).
  The page's exception for an accessory welded to a massless part isn't made (Approximation).

## Faces and heads

- A face is the avatar's face Decal, put in the Head as a Decal named `face` in place of the one there (Confirmed: creator-docs HumanoidDescription.Face).
- A head asset whose model holds a MeshPart Head replaces the body's Head as body parts do.
  One holding a SpecialMesh gives an R6 head its SpecialMesh, and an R15 MeshPart Head its `MeshId` and `TextureID`; the mesh's Vector3Values named after the head's attachments move them (Inference from the assets: a dynamic head's model carries those values beside its mesh).
- A dynamic head's FaceControls and animated face are out of scope; its texture draws its own face.
- A character's Head whose mesh file fails (refused, missing or not a mesh) is drawn as the classic head shape at its size, not left invisible (Approximation: Roblox signed in would draw the mesh).
  This covers both a MeshPart Head and an R6 Head's SpecialMesh `FileMesh`.
- A Head drawn so, with no Decal named `face`, wears `rbxasset://textures/face.png`, the classic smile from the packages (Approximation: the head mesh it stands in for draws its face in its texture).

## Body parts

Body part assets (Torso, Left Arm, Right Arm, Left Leg, Right Leg; asset types 27 to 31) hold folders of R15 MeshParts.

- An R15 body takes the parts in `R15ArtistIntent` when its Humanoid scales automatically, else those in `R15Fixed`, falling back to whichever there is (Inference from the folder names).
- Each replaces the body's part of its name: it takes that part's place, its color and how it behaves in the world (anchoring, collisions, massless and the like: Inference), is scaled as the body is, and the old part's joints, Decals and other children move to it except its attachments, which come from the new part.
- Then every Motor6D's frames are set from its two parts' attachments named after it plus `RigAttachment` (Confirmed: creator-docs Humanoid:BuildRigFromAttachments builds joints from such pairs), the parts go where their joints hold them, and `HipHeight` fits the new legs.
- An R6 body takes the asset's CharacterMesh as a child of the character (Confirmed: creator-docs CharacterMesh).
  A loaded mesh replaces the matching R6 part visually.
  The ordinary part stays visible while the asset loads or if it fails.
  Rook scales the mesh by the ratio of the part size to its standard R6 size and draws the base and overlay textures below and above classic clothing.
  This is an approximation tested with a package torso, without a pixel comparison to Studio.

## Classic clothing

Shirts, Pants and ShirtGraphics (T-shirts) are drawn over the body parts of a character, a Model with a Humanoid, as images, with the part's own color showing wherever the clothing is clear, as under a Decal.

- A template is 585 by 559 pixels, laid out as creator-docs classic-clothing shows (Confirmed): the torso's six faces at the top, the right limb's on the bottom left and the left limb's on the bottom right.
  A Shirt's limbs are arms; a Pants' limbs are legs.
- Both cover the torso; Pants go under the Shirt (Inference: a shirt's hem covers the waistband).
- A T-shirt's image goes on the torso's front, the 128 by 128 square at 231, 74 (Confirmed: creator-docs classic-clothing), over both.
- Each template is tinted by its clothing's `Color3`.
- The clothing's URL is trimmed: the avatar API's Pants for user 1 ends in a space (Measured).
- Clothing draws below any Decal on the part (Inference: Roblox paints clothing into the body's own texture).
- Changing, adding or removing a character's clothing redraws its parts.

R15: each body MeshPart reads its clothing through its mesh's UVs from a picture laid out by one of Roblox's compositing meshes in the client packages (`avatar/compositing/R15CompositTorsoBase.mesh`, `R15CompositLeftArmBase.mesh` and `R15CompositRightArmBase.mesh`).
Their vertices are positions on that picture and their UVs points on the template (Measured from the packages, 2026-12-12: the torso's picture is 388 by 272, each arm's 264 by 284).
UpperTorso and LowerTorso read the torso's; each arm and hand its arm's.
The packages have no leg meshes, so legs and feet read the arm layouts with the Pants template (Inference: the template's legs sit where its arms do).

For a package limb, the matching Composit mesh maps clothing to the 1024 by 512 atlas.
For a plain R6 limb, each face of the box shows its template rectangle, the right way up as the template shows it (Approximation: Roblox's R6 limbs are bevelled meshes whose UVs it lays the template on; a box face is its flat stand-in).

Template sampling uses bilinear interpolation with premultiplied alpha.
A shared triangle edge receives each layer once.
A template image some GUI loaded before any character wore it isn't kept, and that clothing isn't drawn (Rook's choice: the scene keeps no image's pixels otherwise).

## Descriptions

- `Players:GetHumanoidDescriptionFromUserId(id)` reads the avatar API's answer, worn assets included, into a new HumanoidDescription; with no `avatar` endpoint, the default look's.
- `Players:GetCharacterAppearanceInfoAsync(userId)` returns the avatar API's answer as a table, as `JSONDecode` reads it (Confirmed: creator-docs lists the same fields as the API gives).
  With no endpoint it errors with `HttpError: ConnectFail` (Inference: as Roblox does offline).
- A spawned character's Humanoid carries a HumanoidDescription of what it wears, as Studio's do (Observed).
- `Humanoid:ApplyDescription(description)` paints and rescales at once, then changes what is worn only where the description differs from the last one applied, and returns once that is on (Confirmed: creator-docs, it yields and assumes nothing else changed the character).
  What the new description no longer lists comes off; a body part stays until another replaces it (Approximation: Roblox puts the default part back).
- `Humanoid:ApplyDescriptionReset(description)` takes off every Accessory, Shirt, Pants and ShirtGraphic first, whatever put it on (Confirmed: creator-docs).
- Each of the four apply calls fires `Humanoid.ApplyDescriptionFinished` once before it returns, on server and client, also when the description is the same as the last. The argument is the applied copy under the Humanoid, named `HumanoidDescription`, not the passed instance (measured, probe `events_402`).
- `Humanoid:GetAppliedDescription()` returns a copy of the description last applied.
- `HumanoidDescription:GetAccessories(includeRigidAccessories)` returns, with a true boolean, the rigid accessories listed in the eight accessory properties in slot order (`IsLayered` false, no `Order` or `Puffiness`), then the layered accessories from `AccessoryBlob` (`IsLayered` true, with `AssetId`, `AccessoryType`, `Order` and `Puffiness`).
  The order, the missing `Order` and a `Puffiness` of 1 for an entry set without one are measured; the missing `Puffiness` on rigid entries is Inference (Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/motion-play`, probe `description_accessories`).
  The boolean is required in both methods: leaving it out raises `Argument 1 missing or nil` in `GetAccessories` and `Argument 2 missing or nil` in `SetAccessories` (Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/motion-play`, probe `description_accessories`).
- `HumanoidDescription:SetAccessories(accessories, includeRigidAccessories)` replaces the layered blob with the entries that have an `Order`, and with a true boolean also replaces the rigid properties from entries without one, grouped by `AccessoryType` and deduplicated in input order; with false, rigid entries are ignored and existing rigid properties stay.
  A non-array or dictionary errors like `SetEquippedEmotes`, and a non-boolean second argument is `Unable to cast ... to bool`; malformed entries (missing or non-positive `AssetId`, unknown `AccessoryType`, non-table) are skipped (Inference). `AccessoryBlob` stores a JSON array of `AssetId`, `AccessoryType` (enum item name), `IsLayered`, `Order` and `Puffiness`, reading numeric or string types tolerantly; its exact Studio casing is unverified.
- `AccessoryBlob` is not scriptable in the 0.744 reflection database, so game scripts reading or writing `description.AccessoryBlob` get `AccessoryBlob is not a valid member of HumanoidDescription "HumanoidDescription"`; the methods read and write the property internally.
- An `AccessoryDescription` child of a `HumanoidDescription` is applied by `ApplyDescription` when its `Instance` references an `Accessory` (or an instance containing one): Rook clones it, sets its `AccessoryType` from the child description, corrects the child's `IsLayered` from whether the accessory holds a `WrapLayer`, and attaches it with `Humanoid:AddAccessory`'s weld.
  Applying another description keeps an accessory whose child has the same `Instance` and `AccessoryType` and destroys the others; `ApplyDescriptionReset` puts them all on again.
  The previous applied description leaves the Humanoid without being destroyed (measured, harness `out/relay-coverage/world-batches/motion-play`, probe `appearance_applied`).
- `AccessoryDescription:GetAppliedInstance()` returns that `Accessory` when called on the `AccessoryDescription` under the applied `HumanoidDescription` child of the `Humanoid`, and errors otherwise.
  Without a `HumanoidDescription` parent it raises `AccessoryDescription is not parented to a HumanoidDescription. Did you call ApplyDescription()?`, and when that description is not under a Humanoid `HumanoidDescription is not parented to a Humanoid. Did you call ApplyDescription()?` (measured, probe `appearance_applied`).
  It raises `No applied instance was found for this AccessoryDescription` when its instance is gone or was not created from `Instance` (Inference).
  Implemented 2026-12-18; only the side that applied the description has the association, so a client that received a replicated applied description reports no applied instance. `AssetId` loading, `Position`/`Rotation`/`Scale` adjustment and `IsLayered`'s layered behavior are not implemented.
- A `MakeupDescription` child of an applied `HumanoidDescription` is composed into one `Decal` under the character's `Head`, shared by all its `MakeupDescription` children.
  Rook creates that Decal by cloning the highest-`Order` layer's `Instance` Decal (ties by `AssetId`): a lower `Order` applies first and a higher one is on top, as documented, but Rook draws no pixel composition across layers.
  With no `Instance` Decal and a positive `AssetId`, it makes a blank Decal named `Makeup`.
  A layer with no positive `AssetId` is left out of the applied description and draws nothing, whatever image its `Instance` Decal holds (measured for Decals with and without an image, harness `out/relay-coverage/studio-queue/avatar-audio`, probe `makeup_applied`; Inference for the `AssetId` being what Studio needs).
  `MakeupDescription:GetAppliedInstance()` returns that shared Decal, and raises `MakeupDescription is not parented to a HumanoidDescription. Did you call ApplyDescription()?` or `MakeupDescription is not parented to a Humanoid. Did you call ApplyDescription()?` (measured; Implementation 2026-12-18; composition and `MakeupType` are Approximations, not compared with Studio; only R15 MeshPart heads are supported by Roblox while Rook accepts any `BasePart` Head, and only the applying side has the association).
- The reflection database marks the eight rigid accessory properties and `AccessoryBlob` NotReplicated, so a server script's `SetAccessories` change is not sent to clients and a client's change stays on that client; existing `ApplyDescription` still replicates the Accessory instances it puts on.
  This matches the current propagation rules and is not compared with Studio.

Not done: layered clothing drawn on characters, dynamic heads' FaceControls, and emote and animation packs from the avatar.

## WrapLayer scriptability

Verified 2026-12-19 against Creator Hub snapshot 2026-12-18T21:25:37Z
and the 0.744.0.7441077 reflection database. `WrapLayer.Color`
(Color3) and `WrapLayer.DebugMode` (WrapLayerDebugMode) are in the
reflection class internally but unavailable to game scripts: reading or
writing either raises `<name> is not a valid member of WrapLayer
"<full name>"`. The fitting-map properties `NonUniformScaleContent`,
`RotateUniformScaleContent` and `UniformScaleContent` are newer than the 0.744 reflection class, so Rook adds them.
A game script reads and writes them as Content, empty by default, and another type raises `Unable to assign property UniformScaleContent. Content expected, got string`.
All five match Studio 0.751.0.7511598 Play on server and client, 2026-12-22 (harness `out/relay-coverage/member-rows`, probe `wrap_layer`).
Layer deformation
and the WrapLayer fitting-map pipeline remain unimplemented.

## Clearing character appearance and cached avatars

Implemented 2026-12-20 for BE-106 against Creator Hub snapshot 2026-12-18T21:25:37Z (`Player.md`, SHA-256 `96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`, lines 1839-1898) and the pinned 0.744.0.7441077 reflection database, where both methods are accessible to game scripts with Security None.

- `Player:ClearCharacterAppearance()` destroys direct `Accessory`, `Shirt`, `Pants`, `CharacterMesh`, `BodyColors` and `ShirtGraphic` children of the player's character, and drops matching `looks.put_on` and applied-description associations.
- A `BodyColors` paints the body parts of a model with a `Humanoid` as soon as it is parented to that model, inside `Workspace` or not, and when one of its colors is written.
  A color written straight to a part stays, also after the model leaves `Workspace` and comes back (measured, `studio-queue-7/avatar`, `body_colors_timing`).
- A character from `LoadCharacter` has an `Animator` under its `Humanoid` (measured, `load_empty_description`).
- `Player:IsVerified` refuses a value that is no `VerifiedLevel` on both sides and any call on a client; an accepted server call is not implemented (measured refusals, `is_verified`).
  It also removes a legacy torso `Decal` named `Shirt Graphic` or `ShirtGraphic` (Inference: the page says the T-Shirt Decal on the torso, while its example removes a `ShirtGraphic` instance).
  Body part colors, the `Head`'s face `Decal` and other children stay; the default empty `roblox` torso Decal stays.
- A player with no character, a destroyed character or repeated calls does nothing.
  The server call replicates the removals to every client; it does not change the cached avatar, so a later spawn uses the same look.
- `Player:ClearCachedAvatarAppearance()` forgets the look fetched for that player from the `avatar` domain.
  The current character stays as it is.
  The next server `Player:LoadCharacter` or `Player:LoadCharacterAsync` with no cached look asks the avatar API again and spawns once the answer arrives; a cached look is reused without another request.
  Repeated clears before a load cause one fresh request, and each player's cache is separate.
- With no avatar endpoint, with `CanLoadCharacterAppearance` false, or for a player without a cached look, `ClearCachedAvatarAppearance` is a no-op and the next load uses the default look as before.
  A failed fresh fetch logs a warning and spawns the default look (Inference: Roblox's failure behavior is not documented).
- Regression tests are in `crates/rook-engine/src/tests/characters/looks.rs`: `clear_character_appearance_clears_only_that_players_worn_look`, `clear_character_appearance_without_a_character_is_a_noop`, `clear_cached_avatar_appearance_refetches_only_that_players_look` and `clear_cached_avatar_appearance_without_a_cached_look_keeps_default`.
  They cover server and two-client state, repeated calls, invalid receivers, and per-player cache isolation.

Limits: no Studio comparison was run here, so Studio behavior remains unmeasured.
A background auto-respawn after `ClearCachedAvatarAppearance` but before a script calls `LoadCharacterAsync` spawns the default look because the cache is empty; only the script load refetches.
Client-side `ClearCachedAvatarAppearance` has no server cache to clear and is a no-op.
An avatar dressing already in flight is not cancelled by `ClearCharacterAppearance`.

## Loading with a HumanoidDescription

Implemented 2026-12-20 for BE-106 against Creator Hub snapshot 2026-12-18T21:25:37Z (`Player.md`, SHA-256 `96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`, lines 2665-2726 and 3370-3421; deprecated inventory entry line 327) and the pinned 0.744.0.7441077 reflection database, where both methods have Security None and Capabilities Players, and the deprecated method names `LoadCharacterWithHumanoidDescriptionAsync` as its preferred replacement.

- `Player:LoadCharacterWithHumanoidDescriptionAsync(description, assetTypeVerification?)` and the deprecated `Player:LoadCharacterWithHumanoidDescription(description, assetTypeVerification?)` are server-only.
  Measured in Studio 0.751.0.7511598 on 2026-12-20: a client call with a valid description raises `LoadCharacter can only be called by the backend server` from both names.
- A missing or nil description raises `Argument 1 missing or nil`, a non-`HumanoidDescription` instance raises `Argument 1 is invalid: expected 'HumanoidDescription' instance type`, and a supplied `assetTypeVerification` must cast to `Enum.AssetTypeVerification`.
  Studio 0.751.0.7511598 measured the missing and wrong-instance errors on the server and on a client before client authorization, so argument validation precedes the denial.
  Validation happens before the current character or cache changes.
  The enum is validated only; asset type verification policy is not enforced (same limit as `ApplyDescription` and `CreateHumanoidModelFromDescription`).
- The call reuses the existing Player load lifecycle: it fires `CharacterRemoving` for the old character, builds the new one with the description's colors and scales, copies the description under the new Humanoid (applying nested `AccessoryDescription` and `MakeupDescription` children as `Humanoid:ApplyDescription` does), sets `Player.Character`, fires `CharacterAdded`, parents the character to Workspace, then loads the description's worn asset ids offline through the content loader.
  It yields until that dressing finishes, then `CharacterAppearanceLoaded` has fired and `HasAppearanceLoaded()` is true.
  Missing assets leave the plain look with one warning rather than claiming success.
- Description loads do not use or change the player's cached avatar.
  They make no `avatar` domain request even when no look is cached, and a later `LoadCharacter` or `LoadCharacterAsync` still uses the cached player avatar or refetches it after `ClearCachedAvatarAppearance`. `CanLoadCharacterAppearance` is not consulted for an explicit description.
- `Player:LoadCharacterAppearance(instance)` accepts any Instance or nil. A `Tool` goes to the player's `StarterGear`, which is created if missing and copied into the `Backpack` at each spawn, but only while the player has their first character: after any later load the call ignores it (measured, set `joint-gaps-player`, probe `tool_given`). A `CharacterAppearance` (shirt, pants, graphic, character mesh, body colors), an accessory or a part is parented to the character beside what it already wears, and an accessory is attached. Other classes are ignored, as is a call with no character (measured in Studio 0.751.0.7511598, except the copy at the next spawn).
- A worn handle gets an `OriginalSize` value on R15 and R6, and one hung on a scaled R15 part takes that part's scale, on the handle and its attachment (measured in Studio 0.751.0.7511598; a `FileMesh` mesh scale is unmeasured). One that a script parents without an attachment rule is not scaled.
- Duplicate positive asset ids in the description's costume or body-part properties log a warning before spawning (Inference: Creator Hub only says duplicate costume assets or duplicate body parts log a warning; the wording and duplicate definition are local).
- `UseAvatarSettings` and an `AvatarRules` child of the description are not applied.
  `Player:LoadCharacterWithAvatarRulesAsync` is implemented separately, with the categories and limits in [players](players.md#avatar-rules-loading).
- Regression tests are in `crates/rook-engine/src/tests/characters/looks.rs`: `load_character_with_humanoid_description_applies_look_and_repeats`, `load_character_with_humanoid_description_denies_clients_and_invalid_inputs`, `load_character_with_humanoid_description_preserves_avatar_cache` and `load_character_with_humanoid_description_matches_studio_fixture`.
  They cover server and two-client appearance changes (body colors, scales in the applied description, hat, shirt, pants and face assets, missing asset warning), retained cached avatar with one avatar request per player, repeated Async and deprecated loads with `CharacterRemoving`/`CharacterAdded`/`CharacterAppearanceLoaded` order on the server and target client, isolation of a second player's character and look, client denial and invalid arguments, denial of wrong receivers, and the Studio 0.751 trace fixture.

### Studio 0.751 fixture

On 2026-12-20, Studio 0.751.0.7511598 ran two independent Play sessions of Glasswake rev2 with the harness fixture `out/relay-coverage/avatar-play/load.luau` as a transient `LocalScript` in `PlayerScripts` and `Script` in `ServerScriptService`.
Both sessions produced identical captures: `Server1.txt` equals `Server2.txt` and `Client1.txt` equals `Client2.txt`, with the SHA-256 sums in that directory.
The script calls both methods with a synthetic `HumanoidDescription`, with a red head first and then a blue head after changing `HeadColor`.

Server captures: the missing-argument and wrong-`Part` calls fail with `Argument 1 missing or nil` and `Argument 1 is invalid: expected 'HumanoidDescription' instance type`, leave the old character in place and record only the `return` event, with the head not matching the description color and `HasAppearanceLoaded()` true.
The Async and deprecated calls both succeed, replace the character, and record `remove,add,appearance,return` with the new head matching the description color and `HasAppearanceLoaded()` true.
Client captures: the missing-argument and wrong-`Part` calls receive the same argument errors before client authorization; both calls with a valid description receive `LoadCharacter can only be called by the backend server`; the character stays unchanged and only `return` is recorded.

`load_character_with_humanoid_description_matches_studio_fixture` runs the same fixture source on server and client in Rook and compares the trace rows with these captures.
Trace normalization: the Rook fixture adds a wait for the initial `HasAppearanceLoaded()` before the probes, because Rook starts Play scripts before the initial default look finishes loading while the Studio probes recorded no initial appearance event; the server and client fixtures run in separate sessions so server-driven character events from the same fixture cannot interleave with the client's denied-call probes, matching the Studio client captures that record only `return`; the fixture's own `gsub("^.-:%d+: ","")` strips any source prefix and Rook's `pcall` errors carry none.
Rook's earlier wrong-`Part` message and client denial text differed from these captures and were corrected on 2026-12-20.

Limits: Studio 0.751 comparison covers only the `load.luau` fixture: missing argument, wrong `Part`, successful Async and deprecated server calls with a synthetic description carrying no worn assets, and client calls with missing, wrong and valid descriptions.
Studio has not measured explicit `nil`, non-instance values, invalid `assetTypeVerification` enums, wrong receivers, description asset success or failure and warning wording, client replication of description-load events, or multi-client and hosted-asset behavior; those paths remain Rook local behavior or Inference.
Asset results come only from the local content cache or configured offline content providers; no hosted services are used and a missing asset is never treated as loaded. `assetTypeVerification` is validated only.
The description's `UseAvatarSettings`/`AvatarRules` child is ignored; `Player:LoadCharacterWithAvatarRulesAsync` takes the rules described in [players](players.md#avatar-rules-loading).
The duplicate warning's exact wording and duplicate definition are Inference.
Interaction with a `StarterCharacter` and auto-respawn after a description load are unmeasured; auto-respawn uses the player's cached avatar because description looks are not stored in the avatar cache.
Multiple description loads in one server frame may coalesce client replication as existing `LoadCharacter` does; `CharacterRemoving`/`CharacterAdded` still fire on the server in order.
