use crate::tests::*;

fn expect_client(source: &str, frames: u32, lines: &[&str]) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.LocalScript", source, None)
        .unwrap();
    let out = finish(&rt, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn internal_services_answer_nil_to_game_scripts() {
    let source = r#"
        for _, name in { "CoreGui", "ScriptEditorService", "InternalMessagingService", "ClusterPacketCache" } do
            local function show(f)
                local ok, got = pcall(f)
                return ok and (got and "found" or "nil") or "err"
            end
            print(name,
                show(function() return game:GetService(name) end),
                show(function() return game:FindService(name) end),
                show(function() return game[name] end))
        end
    "#;
    expect(
        source,
        0,
        &[
            "CoreGui nil nil nil",
            "ScriptEditorService nil nil nil",
            "InternalMessagingService nil nil nil",
            "ClusterPacketCache found found found",
        ],
    );
    expect_client(
        source,
        0,
        &[
            "CoreGui nil nil nil",
            "ScriptEditorService nil nil nil",
            "InternalMessagingService nil nil err",
            "ClusterPacketCache nil nil err",
        ],
    );
}

#[test]
fn services_and_classes_refuse_as_studio_does() {
    expect(
        r#"
        local function try(f)
            local ok, got = pcall(f)
            print(ok and (typeof(got) == "Instance" and got.ClassName .. " " .. got.Name or tostring(got)) or (string.gsub(got, "^[^\n]-:%d+: ", "")))
        end
        for _, name in { "NetworkClient", "BulkImportService", "Player", "AuroraScript" } do
            try(function() return game:GetService(name) end)
        end
        try(function() return game:FindService("Player") end)
        try(function() return game:FindService("NoSuchService") end)
        for _, class in { "Player", "Noise", "CSGDictionaryService", "AuroraScript", "TestService", "ValueCurve", "GeneratedFolder" } do
            try(function() return Instance.new(class) end)
        end
        try(function() return workspace:FindFirstDescendant("Terrain") end)
        try(function() return workspace:FindFirstDescendant() end)
        "#,
        0,
        &[
            "The current thread cannot create 'NetworkClient' (lacking capability Plugin)",
            "'BulkImportService' is not a valid Service name",
            "The current thread cannot create 'Player' (lacking capability WritePlayer)",
            "This type can not be instantiated",
            "nil",
            "'NoSuchService' is not a valid Service name",
            "The current thread cannot create 'Player' (lacking capability WritePlayer)",
            "The current thread cannot create 'Noise' (lacking capability RobloxScript)",
            "The current thread cannot create 'CSGDictionaryService' (lacking capability RobloxEngine)",
            "This type can not be instantiated",
            "TestService TestService",
            "ValueCurve Instance",
            "GeneratedFolder Folder",
            "FindFirstDescendant is not enabled",
            "Argument 1 missing or nil",
        ],
    );
}

#[test]
fn members_check_their_receiver_and_studio_security() {
    expect(
        r#"
        local function try(f)
            local ok, got = pcall(f)
            print(ok and tostring(got) or (string.gsub(got, "^[^\n]-:%d+: ", "")))
        end
        local tween = game:GetService("TweenService")
        try(function() tween.Create(workspace) end)
        local bindable = Instance.new("BindableFunction")
        try(function() bindable.Invoke(workspace) end)
        try(function() return Instance.new("BoxHandleAdornment").DoubleSided end)
        try(function() return Instance.new("AnimationNodeDefinition").NodeId end)
        try(function() game:GetService("Debris").MaxItems = 5 end)
        "#,
        0,
        &[
            "Expected ':' not '.' calling member function Create",
            "Expected ':' not '.' calling member function Invoke",
            "false",
            "",
            "The current thread cannot access 'DebrisService MaxItems is restricted' (lacking capability LocalUser)",
        ],
    );
}

#[test]
fn a_game_script_may_write_back_what_a_player_already_holds() {
    let out = crate::tests::run_with_player(
        false,
        r#"
        local player = shared.player
        print(pcall(function()
            player.UserId = player.UserId
            player.DisplayName = player.DisplayName
        end))
        "#,
        0,
    );
    assert_eq!(out, ["true"]);
}

#[test]
fn a_member_refuses_its_declared_arguments_in_order_before_it_runs() {
    expect(
        r#"
        local function try(object, method, ...)
            local ok, why = pcall(object[method], object, ...)
            print(ok and "ok" or why)
        end
        local folder = Instance.new("Folder")
        local run = game:GetService("RunService")
        try(run, "UnbindFromRenderStep")
        try(run, "BindToRenderStep", "step")
        try(run, "BindToRenderStep", newproxy())
        try(folder, "GetAttribute")
        try(folder, "IsA", newproxy())
        try(workspace, "Spherecast")
        try(game:GetService("TweenService"), "Create", folder)
        try(folder, "SetAttribute", "a")
        try(Instance.new("Keyframe"), "AddPose", newproxy())
        "#,
        0,
        &[
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "Argument 2 missing or nil",
            "Argument 1 missing or nil",
            "ok",
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "ok",
            "ok",
        ],
    );
}

#[test]
fn a_hidden_service_a_place_holds_is_no_child_to_a_game_script() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"game:GetService("CSGDictionaryService")"#,
    )
    .unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local name = "CSGDictionaryService"
        print(game:FindFirstChild(name), game:FindFirstChildOfClass(name), game[name])
        for _, child in game:GetChildren() do
            if child.ClassName == name then
                print("listed")
            end
        end
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["nil nil nil"]);
}

#[test]
fn a_hidden_service_does_not_hide_a_child_of_the_same_name() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let hidden = w.dom.create_by_name("CoreGui").unwrap();
        let root = w.dom.root();
        w.dom.set_parent(hidden, Some(root)).unwrap();
    }
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        print(game:FindFirstChild("CoreGui"), game:WaitForChild("CoreGui", 0.1))
        local folder = Instance.new("Folder")
        folder.Name = "CoreGui"
        folder.Parent = game
        print(game:FindFirstChild("CoreGui") == folder, game:WaitForChild("CoreGui", 0.1) == folder)
        print(game.CoreGui == folder)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 30), ["nil nil", "true true", "true"]);
}

#[test]
fn a_service_the_engine_made_for_itself_is_no_child_to_a_game_script() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let made = w.dom.create_by_name("ThirdPartyUserService").unwrap();
        let root = w.dom.root();
        w.dom.set_parent(made, Some(root)).unwrap();
    }
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local name = "ThirdPartyUserService"
        print(game:FindFirstChild(name), game:FindFirstChildOfClass(name),
            pcall(function() return game[name] end) == false)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["nil nil true"]);
}

#[test]
fn a_game_script_gets_no_core_script_localizations() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let folder = w.dom.create_by_name("Folder").unwrap();
        let table = w.dom.create_by_name("LocalizationTable").unwrap();
        w.dom.set_parent(table, Some(folder)).unwrap();
        w.core_scripts = Some(folder);
    }
    let source = r#"print(#game:GetService("LocalizationService"):GetCorescriptLocalizations())"#;
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, 0), ["1", "0"]);
}

#[test]
fn web_and_localization_members_check_their_argument_first() {
    let source = r#"
        local http = game:GetService("HttpService")
        print(select(2, pcall(http.GetAsync, http)))
        print(select(2, pcall(http.GetAsync, http, newproxy())))
        local words = Instance.new("LocalizationTable")
        print(select(2, pcall(words.SetEntries, words)))
        print(Instance.new("BubbleChatMessageProperties").FontFace.Weight.Name)
    "#;
    let lines = [
        "Argument 1 missing or nil",
        "Invalid URL type, URL should be a string or secret.",
        "Argument 1 missing or nil",
        "Medium",
    ];
    expect(source, 0, &lines);
    expect_client(source, 0, &lines);
}

#[test]
fn a_name_the_engine_knows_that_is_no_service_answers_nil() {
    let rows = [
        ("Part", "nil"),
        ("Instance", "nil"),
        ("BasePart", "nil"),
        ("Plugin", "nil"),
        ("Position", "nil"),
        ("Destroy", "nil"),
        ("Touched", "nil"),
        ("Material", "nil"),
        ("Plastic", "nil"),
        ("featureRestrictionAbuseVector", "nil"),
        ("part", "nil"),
        ("int64", "nil"),
        ("Variant", "nil"),
        ("void", "err"),
        ("boolean", "err"),
        ("PlayerDataRecord", "err"),
        ("PlayerDataRecordConfig", "err"),
        ("", "err"),
        ("PART", "err"),
        ("Part ", "err"),
        ("BananaPart", "err"),
        ("Enum.Material", "err"),
    ];
    for (name, answer) in rows {
        expect(
            &format!(
                r#"
                for _, method in {{ game.GetService, game.FindService }} do
                    local ok, got = pcall(method, game, "{name}")
                    print(ok and tostring(got) or "err")
                end
                "#
            ),
            0,
            &[answer, answer],
        );
    }
}

#[test]
fn a_remote_without_a_parent_takes_a_call_from_either_side() {
    let calls = r#"
        local remote = Instance.new("RemoteEvent")
        local asked = Instance.new("RemoteFunction")
        local function try(f)
            local ok, message = pcall(f)
            print(ok or (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
    "#;
    expect(
        &format!(
            r#"{calls}
            try(function() remote:FireServer() end)
            try(function() remote:FireClient(Instance.new("Folder")) end)
            task.spawn(function() print("answered", asked:InvokeServer()) end)
            try(function() asked:InvokeClient(Instance.new("Folder")) end)
            "#
        ),
        3,
        &[
            "true",
            "true",
            "Argument 1 is invalid: expected 'Player' instance type",
        ],
    );
    expect_client(
        &format!(
            r#"{calls}
            try(function() remote:FireAllClients() end)
            try(function() remote:FireClient(Instance.new("Folder")) end)
            try(function() asked:InvokeClient(Instance.new("Folder")) end)
            try(function() Instance.new("Part"):GetNetworkOwner() end)
            "#
        ),
        3,
        &[
            "true",
            "true",
            "Argument 1 is invalid: expected 'Player' instance type",
            "Can only call Network Ownership API on a part that is descendent of Workspace",
        ],
    );
}

#[test]
fn a_newproxy_names_the_collision_group_nil() {
    expect(
        r#"
        local physics = game:GetService("PhysicsService")
        physics:RegisterCollisionGroup(newproxy())
        print(physics:IsCollisionGroupRegistered("nil"), physics:IsCollisionGroupRegistered(newproxy()))
        physics:UnregisterCollisionGroup("nil")
        physics:CreateCollisionGroup(newproxy())
        print(physics:IsCollisionGroupRegistered("nil"))
        "#,
        0,
        &["true true", "true"],
    );
}

#[test]
fn the_core_gui_configurations_come_with_their_service() {
    expect(
        r#"
        print(game:FindFirstChildWhichIsA("PlayerListConfiguration", true))
        local config = game:GetService("CoreGuiConfiguration")
        for _, class in { "PlayerListConfiguration", "SelfViewConfiguration", "CapturesViewConfiguration" } do
            local held = config:FindFirstChildOfClass(class)
            print(held.Name, held.Open, config[class], (pcall(Instance.new, class)))
        end
        "#,
        0,
        &[
            "nil",
            "PlayerListConfiguration true nil false",
            "SelfViewConfiguration false nil false",
            "CapturesViewConfiguration false nil false",
        ],
    );
}
