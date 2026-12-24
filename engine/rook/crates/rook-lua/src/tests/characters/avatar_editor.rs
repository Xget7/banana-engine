use crate::tests::*;

#[test]
fn avatar_editor_methods_answer_a_bad_and_a_good_call_on_both_sides() {
    let script = r#"
        local Editor = game:GetService("AvatarEditorService")
        local part = Instance.new("Part")
        local description = Instance.new("HumanoidDescription")
        local asset, rig = Enum.AvatarItemType.Asset, Enum.HumanoidRigType.R15
        for _, row in {
            {"GetBatchItemDetails", {true}, {{1}, asset}},
            {"GetBundlesByAssetId", {}, {1}},
            {"GetFavorite", {true}, {1, asset}},
            {"GetHeadShapes", false, {}},
            {"GetInventory", {true}, {{Enum.AvatarAssetType.Hat}}},
            {"GetItemDetails", {true}, {1, asset}},
            {"GetOutfitDetails", {}, {1}},
            {"GetOutfits", {true}, {}},
            {"GetRecommendedAssets", {true}, {Enum.AvatarAssetType.Hat}},
            {"GetRecommendedBundles", {}, {1}},
            {"SearchCatalog", {true}, false},
            {"PromptCreateOutfit", {}, {description, rig, {}, "Avatar"}},
            {"PromptDeleteOutfit", {}, {1}},
            {"PromptRenameOutfit", {}, {1}},
            {"PromptSaveAvatar", {}, {description, rig}},
            {"PromptSetFavorite", {}, {1, asset, true}},
            {"PromptUpdateOutfit", {}, {1, description, rig}},
        } do
            local name, bad, good = table.unpack(row)
            local answers = {}
            for _, spelling in {name, name .. "Async"} do
                local found, method = pcall(function() return Editor[spelling] end)
                if found then
                    local function answer(receiver, args)
                        local _, err = pcall(method, receiver, table.unpack(args))
                        return (string.gsub(tostring(err), spelling, name))
                    end
                    local refused = if bad then answer(Editor, bad) else answer(part, {})
                    answers[if good then refused .. " | " .. answer(Editor, good) else refused] = true
                end
            end
            for line in answers do
                print(name .. ": " .. line)
            end
        end
    "#;
    for (client, outfits) in [
        (false, "This method can only be called on the client"),
        (
            true,
            "Permission must be obtained with PromptAllowInventoryReadAccess before calling this method",
        ),
    ] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", script, None).unwrap();
        let missing = "Argument 1 missing or nil";
        let expected: Vec<String> = [
            ("GetBatchItemDetails", "Unable to cast bool to Array", None),
            ("GetBundlesByAssetId", missing, None),
            ("GetFavorite", "Argument 2 missing or nil", None),
            (
                "GetHeadShapes",
                "Expected ':' not '.' calling member function GetHeadShapes",
                None,
            ),
            ("GetInventory", "Unable to cast bool to Array", None),
            ("GetItemDetails", "Argument 2 missing or nil", None),
            ("GetOutfitDetails", missing, None),
            (
                "GetOutfits",
                "Unable to cast bool to OutfitSource",
                Some(outfits),
            ),
            (
                "GetRecommendedAssets",
                "Unable to cast bool to AvatarAssetType",
                None,
            ),
            ("GetRecommendedBundles", missing, None),
            (
                "SearchCatalog",
                "Unable to cast bool to CatalogSearchParams",
                None,
            ),
            ("PromptCreateOutfit", missing, None),
            ("PromptDeleteOutfit", missing, None),
            ("PromptRenameOutfit", missing, None),
            ("PromptSaveAvatar", missing, None),
            ("PromptSetFavorite", missing, None),
            ("PromptUpdateOutfit", missing, None),
        ]
        .into_iter()
        .map(|(name, refused, answer)| {
            let answer = answer.map(str::to_owned).unwrap_or_else(|| {
                format!("AvatarEditorService:{name} is not implemented in Rook yet")
            });
            if name == "SearchCatalog" {
                format!("{name}: {refused}")
            } else {
                format!("{name}: {refused} | {answer}")
            }
        })
        .collect();
        assert_eq!(finish(&rt, 0), expected, "client {client}");
    }
}
