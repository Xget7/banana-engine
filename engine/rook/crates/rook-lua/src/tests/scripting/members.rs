use crate::tests::*;

#[test]
fn a_colon_call_of_what_is_not_a_method_is_not_a_member() {
    expect(
        r#"
        local part = Instance.new("Part")
        local folder = Instance.new("Folder")
        Instance.new("Folder", folder).Name = "Kid"
        for _, call in {
            function() part:Anchored() end,
            function() part:Name() end,
            function() part:Touched() end,
            function() folder:Kid() end,
            function() part:Missing() end,
            function() part.Anchored() end,
        } do
            local _, e = pcall(call)
            print((string.gsub(e, "^.-:%d+: ", "")))
        end
        print(part:IsA("Part"), folder:FindFirstChild("Kid").Name)
        "#,
        0,
        &[
            "Anchored is not a valid member of Part \"Part\"",
            "Name is not a valid member of Part \"Part\"",
            "Touched is not a valid member of Part \"Part\"",
            "Kid is not a valid member of Folder \"Folder\"",
            "Missing is not a valid member of Part \"Part\"",
            "attempt to call a boolean value",
            "true Kid",
        ],
    );
}

#[test]
fn unimplemented_members_are_counted() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        local ok, e = pcall(function() return service:GetAvatarRulesAsync() end)
        assert(not ok)
        print(e)
        "#,
        0,
        &["AvatarEditorService:GetAvatarRulesAsync is not implemented in Rook yet"],
    );
}

/// Every no-op member must be documented with what will take it over.
#[test]
fn inert_members_are_documented() {
    let doc = include_str!("../../../../../docs/guide/stubs.md");
    for (owner, name) in crate::api::methods::inert_members() {
        let row = format!("`{owner}:{name}`");
        let grouped = format!("`{owner}:");
        assert!(
            doc.contains(&row) || (doc.contains(&grouped) && doc.contains(&format!("`{name}`"))),
            "{owner}:{name} is inert but not listed in docs/guide/stubs.md"
        );
    }
}

#[test]
fn legacy_enum_names_resolve() {
    expect(
        r#"
        print(Enum.KeyCode.Unknown == Enum.KeyCode.None, Enum.KeyCode.Unknown.Name)
        print(Enum.SurfaceType.Bumps)
        local p = Instance.new("Part")
        p.TopSurface = "Spawn"
        print(p.TopSurface)
        "#,
        0,
        &[
            "true None",
            "Enum.SurfaceType.Glue",
            "Enum.SurfaceType.Smooth",
        ],
    );
}

/// `AudioPlayer.AssetId` is `Asset` by its older name: each reads and
/// writes the other (measured in Studio 0.748, a number included).
#[test]
fn deprecated_audio_names_read_and_write_their_replacements() {
    expect(
        r#"
        local a = Instance.new("AudioPlayer")
        a.Asset = "rbxassetid://123"
        print(a.AssetId)
        a.AssetId = "rbxassetid://456"
        print(a.Asset)
        a.AssetId = 5
        print(a.Asset, typeof(a.AssetId))
        local s = Instance.new("AudioSearchParams")
        s.AudioSubType = Enum.AudioSubType.SoundEffect
        print(s.AudioSubtype)
        s.AudioSubtype = Enum.AudioSubType.Music
        print(s.AudioSubType)
        a:GetPropertyChangedSignal("AssetId"):Connect(function() print("AssetId changed") end)
        a.Asset = "rbxassetid://789"
        "#,
        0,
        &[
            "rbxassetid://123",
            "rbxassetid://456",
            "5 string",
            "Enum.AudioSubType.SoundEffect",
            "Enum.AudioSubType.Music",
            "AssetId changed",
        ],
    );
}

/// Measured in Studio 0.748: an instance of another class as `self` is no
/// `self` at all, so `player.Kick(workspace)` can't kick anything.
#[test]
fn a_member_function_needs_self_of_its_own_class() {
    expect(
        r#"
        local p = Instance.new("Part")
        local sky = Instance.new("Sky")
        local function try(f, ...)
            print((select(2, pcall(f, ...))))
        end
        try(p.ClearAllChildren, Instance.new("Folder"))
        try(p.BreakJoints, workspace)
        try(p.BreakJoints, nil)
        try(workspace.GetServerTimeNow, sky)
        print(pcall(workspace.FindFirstChild, p, "x"))
        "#,
        0,
        &[
            "nil",
            "Expected ':' not '.' calling member function BreakJoints",
            "Expected ':' not '.' calling member function BreakJoints",
            "Expected ':' not '.' calling member function GetServerTimeNow",
            "true nil",
        ],
    );
}

#[test]
fn engine_only_members_name_the_robloxengine_capability() {
    let rows = ["AudioEmitter", "AudioListener"].into_iter().flat_map(|class| {
        ["AngleAttenuation", "DistanceAttenuation"]
            .into_iter()
            .flat_map(move |name| {
                ["read", "write"].map(|verb| {
                    format!(
                        "{class} The current thread cannot {verb} '{name}' (lacking capability RobloxEngine)"
                    )
                })
            })
    });
    let rows: Vec<String> = rows.collect();
    expect(
        r#"
        for _, class in { "AudioEmitter", "AudioListener" } do
            local object = Instance.new(class)
            for _, name in { "AngleAttenuation", "DistanceAttenuation" } do
                print(class, select(2, pcall(function() return object[name] end)))
                print(class, select(2, pcall(function() object[name] = 1 end)))
            end
        end
        "#,
        0,
        &rows.iter().map(String::as_str).collect::<Vec<_>>(),
    );
}

#[test]
fn wrap_layer_scale_contents_are_content_properties() {
    expect(
        r#"
        local layer = Instance.new("WrapLayer")
        for _, name in { "NonUniformScaleContent", "RotateUniformScaleContent", "UniformScaleContent" } do
            print(name, layer[name], pcall(function() layer[name] = Content.none end))
            print(select(2, pcall(function() layer[name] = "text" end)))
            print(select(2, pcall(function() layer[name] = 5 end)))
            layer[name] = Content.fromUri("rbxassetid://1")
            print(layer[name].Uri)
        end
        "#,
        0,
        &[
            "NonUniformScaleContent Content{SourceType=None} true",
            "Unable to assign property NonUniformScaleContent. Content expected, got string",
            "Unable to assign property NonUniformScaleContent. Content expected, got number",
            "rbxassetid://1",
            "RotateUniformScaleContent Content{SourceType=None} true",
            "Unable to assign property RotateUniformScaleContent. Content expected, got string",
            "Unable to assign property RotateUniformScaleContent. Content expected, got number",
            "rbxassetid://1",
            "UniformScaleContent Content{SourceType=None} true",
            "Unable to assign property UniformScaleContent. Content expected, got string",
            "Unable to assign property UniformScaleContent. Content expected, got number",
            "rbxassetid://1",
        ],
    );
}
