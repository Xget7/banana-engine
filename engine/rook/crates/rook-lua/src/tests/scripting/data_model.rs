use crate::tests::*;

/// The deprecated DataModel members and the newer ServerRegion property;
/// before implementation the four methods reported "not implemented in
/// Rook yet" and ServerRegion was not a valid member.
#[test]
fn data_model_members_and_server_region() {
    expect(
        r#"
        print("message", game:GetMessage(), typeof(game:GetMessage()))
        print("remote", game:GetRemoteBuildMode(), typeof(game:GetRemoteBuildMode()))
        print("gear", game:IsGearTypeAllowed(Enum.GearType.MeleeWeapons), typeof(game:IsGearTypeAllowed(Enum.GearType.MeleeWeapons)))
        print("save", game:SavePlace(), game:SavePlace(Enum.SaveFilter.SaveWorld), game:SavePlace(Enum.SaveFilter.SaveGame), typeof(game:SavePlace()))
        print("region", game.ServerRegion, typeof(game.ServerRegion), game.ServerRegion == "")
        print("extra args", game:GetMessage(1), game:GetRemoteBuildMode(1), game:SavePlace(Enum.SaveFilter.SaveAll, "ignored"))
        "#,
        0,
        &[
            "message  string",
            "remote false boolean",
            "gear false boolean",
            "save false false false boolean",
            "region  string true",
            "extra args  false false",
        ],
    );
}

#[test]
fn data_model_member_argument_and_write_errors() {
    expect(
        r#"
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("gear missing", function() return game:IsGearTypeAllowed() end)
        try("gear nil", function() return game:IsGearTypeAllowed(nil) end)
        try("gear name string", function() return game:IsGearTypeAllowed("MeleeWeapons") end)
        try("gear bad string", function() return game:IsGearTypeAllowed("NotAGear") end)
        try("gear wrong enum", function() return game:IsGearTypeAllowed(Enum.Material.Wood) end)
        try("save wrong enum", function() return game:SavePlace(Enum.Material.Wood) end)
        try("save name string", function() return game:SavePlace("SaveAll") end)
        try("save bad string", function() return game:SavePlace("NotAFilter") end)
        try("save nil", function() return game:SavePlace(nil) end)
        try("region write", function() game.ServerRegion = "IAD" end)
        "#,
        0,
        &[
            "gear missing false Argument 1 missing or nil",
            "gear nil false Argument 1 missing or nil",
            "gear name string true false",
            "gear bad string false Unable to cast string to GearType",
            "gear wrong enum false Unable to cast Material to GearType",
            "save wrong enum false Unable to cast Material to SaveFilter",
            "save name string true false",
            "save bad string false Unable to cast string to SaveFilter",
            "save nil true false",
            "region write false Unable to assign property ServerRegion. Property is read only",
        ],
    );
}

#[test]
fn service_added_fires_when_a_service_is_first_made() {
    expect(
        r#"
        game.ServiceAdded:Connect(function(service) print("added", service.ClassName) end)
        game:GetService("Geometry")
        game:GetService("Geometry")
        game:GetService("Workspace")
        "#,
        1,
        &["added Geometry"],
    );
}

#[test]
fn the_services_studio_has_from_the_start_are_there_and_added_silently() {
    expect(
        r#"
        game.ServiceAdded:Connect(function(service) print("added", service.ClassName) end)
        for _, name in { "BadgeService", "OpenCloudService", "HapticService", "Geometry" } do
            print(name, game:FindService(name) ~= nil)
        end
        game:GetService("BadgeService")
        "#,
        1,
        &[
            "BadgeService true",
            "OpenCloudService true",
            "HapticService false",
            "Geometry false",
        ],
    );
}

#[test]
fn a_server_is_never_loaded_and_a_client_already_is() {
    let source = "print(game:IsLoaded())";
    assert_eq!(run_with_player(false, source, 0), ["false"]);
    assert_eq!(run_with_player(true, source, 0), ["true"]);
}
