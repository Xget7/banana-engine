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
            {"SearchCatalog", {true}, {CatalogSearchParams.new()}},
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
                    answers[refused .. " | " .. answer(Editor, good)] = true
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
            format!("{name}: {refused} | {answer}")
        })
        .collect();
        assert_eq!(finish(&rt, 0), expected, "client {client}");
    }
}

#[test]
fn catalog_search_params_hold_studio_defaults_and_refuse_bad_writes() {
    expect(
        r#"
        local params = CatalogSearchParams.new()
        print(typeof(params), tostring(params))
        print(params.MinPrice, params.MaxPrice, #params.AssetTypes, params.SortType)
        print(select(2, pcall(function() return params.Missing end)))
        print(select(2, pcall(function() params.MinPrice = "x" end)))
        print(params == CatalogSearchParams.new())
        params.SearchKeyword = "hat"
        print(params.SearchKeyword, params == CatalogSearchParams.new())
        "#,
        0,
        &[
            "CatalogSearchParams CatalogSearchParams{SearchKeyword=, CategoryFilter=None, SortType=Relevance, SortAggregation=AllTime, SalesTypeFilter=All, CreatorName=, Limit=30, CreatorType=All, BundleTypes=, AssetTypes=, IncludeOffSale=false}",
            "0 2147483647 0 Enum.CatalogSortType.Relevance",
            "'Missing' is not a valid member of CatalogSearchParams",
            "invalid argument #3 (number expected, got string)",
            "true",
            "hat false",
        ],
    );
}
