# Looks

Not yet checked against Studio: written on 2026-12-12 from creator-docs, Roblox's client packages and the avatars of users 1 and 156, with everything else marked Inference or Approximation.

What a player's character wears from their avatar: accessories, classic clothes, a face, a head and body parts.
The body's colors and scales come first, as [Rigs and looks](rigs.md#looks) describes.
`rook_lua`'s `characters` modules `dressing`, `wearing`, `accessories` and `worn` put things on; `rook_scene`'s `look::clothing` draws classic clothes.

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

- The weld is a Weld named `AccessoryWeld`, a child of the Handle (Confirmed: creator-docs Accessory says a Weld; the name is Observed in Roblox's characters).
  Part0 is the Handle with its attachment's frame as C0, Part1 the body part with its own as C1 (Inference: the frames that make the attachments meet).
- Only the body's own attachments count, not those inside other accessories.
- With no matching attachment the accessory stays parented and loose.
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
  A loaded mesh replaces the matching R6 part visually. The ordinary part stays visible while the asset loads or if it fails.
  Rook scales the mesh by the ratio of the part size to its standard R6 size and draws the base and overlay textures below and above classic clothing. This is an approximation tested with a package torso, without a pixel comparison to Studio.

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

For a package limb, the matching Composit mesh maps clothing to the 1024 by 512 atlas. For a plain R6 limb, each face of the box shows its template rectangle, the right way up as the template shows it (Approximation: Roblox's R6 limbs are bevelled meshes whose UVs it lays the template on; a box face is its flat stand-in).

Template sampling uses bilinear interpolation with premultiplied alpha. A shared triangle edge receives each layer once.
A template image some GUI loaded before any character wore it isn't kept, and that clothing isn't drawn (Rook's choice: the scene keeps no image's pixels otherwise).

## Descriptions

- `Players:GetHumanoidDescriptionFromUserId(id)` reads the avatar API's answer, worn assets included, into a new HumanoidDescription; with no `avatar` endpoint, the default look's.
- `Players:GetCharacterAppearanceInfoAsync(userId)` returns the avatar API's answer as a table, as `JSONDecode` reads it (Confirmed: creator-docs lists the same fields as the API gives).
  With no endpoint it errors with `HttpError: ConnectFail` (Inference: as Roblox does offline).
- A spawned character's Humanoid carries a HumanoidDescription of what it wears, as Studio's do (Observed).
- `Humanoid:ApplyDescription(description)` paints and rescales at once, then changes what is worn only where the description differs from the last one applied, and returns once that is on (Confirmed: creator-docs, it yields and assumes nothing else changed the character).
  What the new description no longer lists comes off; a body part stays until another replaces it (Approximation: Roblox puts the default part back).
- `Humanoid:ApplyDescriptionReset(description)` takes off every Accessory, Shirt, Pants and ShirtGraphic first, whatever put it on (Confirmed: creator-docs).
- `Humanoid:GetAppliedDescription()` returns a copy of the description last applied.

Not done: layered clothing, dynamic heads' FaceControls, and emote and animation packs from the avatar.
