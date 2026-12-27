# AvatarEditorService

Implemented 2026-12-20 from Creator Hub snapshot 2026-12-18T21:25:37Z.
Conforming and default clothing were compared in Studio on 2026-12-23 (`studio-queue-9/reviews`, `avatar_local_rules`).
The local members live in `crates/rook-lua-services/src/api/methods/web/avatar_editor.rs` and are registered in `web.rs`.
The rest of the service needs a signed-in Roblox session and is not implemented, so those members still raise `AvatarEditorService:<name> is not implemented in Rook yet`.
Nothing here contacts Roblox, and no inventory, catalog, favorite, outfit or prompt answer is invented.

## Accessory type

`AvatarEditorService:GetAccessoryType(avatarAssetType)` maps an `Enum.AvatarAssetType` item to the `Enum.AccessoryType` slot it occupies, and returns `Unknown` for anything that is not an accessory.
It performs no web request.

| AvatarAssetType | AccessoryType |
| --- | --- |
| `Hat` | `Hat` |
| `HairAccessory` | `Hair` |
| `FaceAccessory` | `Face` |
| `NeckAccessory` | `Neck` |
| `ShoulderAccessory` | `Shoulder` |
| `FrontAccessory` | `Front` |
| `BackAccessory` | `Back` |
| `WaistAccessory` | `Waist` |
| `TShirtAccessory` | `TShirt` |
| `ShirtAccessory` | `Shirt` |
| `PantsAccessory` | `Pants` |
| `JacketAccessory` | `Jacket` |
| `SweaterAccessory` | `Sweater` |
| `ShortsAccessory` | `Shorts` |
| `LeftShoeAccessory` | `LeftShoe` |
| `RightShoeAccessory` | `RightShoe` |
| `DressSkirtAccessory` | `DressSkirt` |
| `EyebrowAccessory` | `Eyebrow` |
| `EyelashAccessory` | `Eyelash` |
| anything else | `Unknown` |

The two examples Creator Hub gives, `HairAccessory` to `Hair` and `ShirtAccessory` to `Shirt`, are in the table.
The rest of the rows are Inference from the enum names and the documented AccessoryType meanings.
A bad argument raises the usual errors: `Argument 1 missing or nil`, or `Unable to cast <type> to AvatarAssetType`.

## Conforming a description

`AvatarEditorService:ConformToAvatarRulesAsync(humanoidDescription)` and the deprecated `ConformToAvatarRules` return a new, detached `HumanoidDescription`.
The argument must be a `HumanoidDescription`; a missing argument is `Argument 1 missing or nil`, and any other value is `Unable to cast <type> to HumanoidDescription`.
The copy is deep, so its children are copies too, and changing one never reaches the original.

The copy is conformed in three steps.

1. Each body scale is clamped and snapped to hundredths.
   Non-finite values fall back to the documented default.

   | Scale | Range | Default |
   | --- | --- | --- |
   | `HeightScale` | 0.9 to 1.05 | 1 |
   | `WidthScale` | 0.7 to 1 | 1 |
   | `DepthScale` | 1 to 1 | 1 |
   | `HeadScale` | 0.95 to 1 | 1 |
   | `BodyTypeScale` | 0 to 1 | 0.3 |
   | `ProportionScale` | 0 to 1 | 1 |

   The ranges are the documented `AvatarBodyRules` CustomBuild defaults (`Height` 0.9 to 1.05, `Width` 0.7 to 1, `Head` 0.95 to 1, `BodyType` 0 to 1, `Proportions` 0 to 1).
   Studio conforms every `DepthScale` to 1 (measured).

2. Accessory counts are trimmed.
   The eight rigid accessory properties keep their last ids up to a limit: 3 for `HatAccessory` and 1 for the other seven.
   Three hats and one hair are measured, the other limits are Rook's.
   The order of the kept ids varies between Studio sessions, and Rook keeps the order given.
   A `HumanoidDescription` accessory property itself keeps each id once, as Studio reads it back.
   `AccessoryBlob` keeps the lowest-`Order` entry of each `AccessoryType`, and entries without a known type are left alone.
   A malformed blob, or a list with junk in it that is already short enough, is not rewritten.

3. Default clothing is applied when the description has no `Shirt` or `Pants` and its body colors are too similar.
   Too similar means the largest CIE76 difference between any two of the six body colors is under 3, Rook's local just-noticeable value.
   A server script gets shirt 855776103 and pants 855783877, and the local player's script shirt 855766176 and pants 855781078 (measured).
   Whether the client pair depends on the player is unmeasured.

Creator Hub also documents remapping classic face and head assets to Dynamic Head ids and adjusting accessories against the body.
Both need the live asset catalog or a body to measure, so they are not done here (limits).

## Default clothing check

`AvatarEditorService:CheckApplyDefaultClothingAsync(humanoidDescription)` and the deprecated `CheckApplyDefaultClothing` return a new description with default shirt and pants when they are needed, else `nil`.
It uses the same "needed" test as conforming: no shirt or pants, and body colors too similar.
Argument errors match `ConformToAvatarRulesAsync`.

## Not implemented

These members need the user's Roblox account or the catalog, and stay unimplemented until there is an endpoint for them:
`GetAvatarRules(Async)`, `GetBatchItemDetails(Async)`, `GetBundlesByAssetIdAsync`, `GetFavorite(Async)`, `GetHeadShapesAsync`, `GetInventory(Async)`, `GetItemDetails(Async)`, `GetOutfitDetails(Async)`, `GetOutfits(Async)`, `GetRecommendedAssets(Async)`, `GetRecommendedBundles(Async)`, `SearchCatalog(Async)`, `PromptAllowInventoryReadAccess`, `PromptCreateOutfit`, `PromptDeleteOutfit`, `PromptRenameOutfit`, `PromptSaveAvatar`, `PromptSetFavorite` and `PromptUpdateOutfit`.
The prompt completion events are not fired either: no prompt is shown, so no result exists.

## Limits

- The AccessoryType rows beyond Creator Hub's two examples, the accessory limits other than hats and hair, the hundredth increment and the color threshold are local choices or Inference.
- The exact JSON shape of `AccessoryBlob`, the platform's accessory limits and the delta-E formula are unmeasured.
- Layered clothing is limited by count only, not by size against the body.
- Classic face and head remapping to Dynamic Head is not done.
