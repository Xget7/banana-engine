use crate::tests::*;

#[track_caller]
fn expect_in_a_place_holding(services: &[&str], source: &str, lines: &[&str]) {
    let mut dom = Dom::new();
    for service in services {
        dom.get_service(service).unwrap();
    }
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, 0), lines);
}

#[test]
fn a_game_script_is_given_no_plugin_services_or_settings() {
    expect(
        r#"
        for _, name in { "PluginDebugService", "PluginService", "ScriptDebuggerService", "Studio" } do
            print(name, game:GetService(name), game:FindService(name))
        end
        print(pcall(function() return settings().Studio end))
        print(pcall(function() return settings() end))
        print(UserSettings().ClassName)
        "#,
        0,
        &[
            "PluginDebugService nil nil",
            "PluginService nil nil",
            "ScriptDebuggerService nil nil",
            "Studio nil nil",
            "false The current thread cannot call 'settings' (lacking capability Plugin)",
            "false The current thread cannot call 'settings' (lacking capability Plugin)",
            "UserSettings",
        ],
    );
}

#[test]
fn plugin_services_name_the_assistant_capability() {
    expect_in_a_place_holding(
        &["PluginDebugService", "PluginService"],
        r#"
        local debug = game:FindFirstChildOfClass("PluginDebugService")
        local plugins = game:FindFirstChildOfClass("PluginService")
        print(plugins.ClassName, plugins.Parent == game)
        for _, name in { "DebugPluginAsync", "DiscardPluginAsync", "ReloadPluginAsync", "SavePluginAsync" } do
            print(select(2, pcall(function() debug[name](debug) end)))
        end
        for _, name in {
            "CreatePluginAsync", "DeleteLocalPluginAsync", "GetLocalPluginRevisionAsync", "InstallCloudPluginAsync",
            "ListBuiltInPluginsAsync", "ListCloudPluginsAsync", "ListLocalPluginsAsync", "UninstallCloudPluginAsync",
        } do
            print(select(2, pcall(function() plugins[name](plugins) end)))
        end
        print(pcall(function() Instance.new("PluginService") end))
        "#,
        &[
            "PluginService true",
            "The current thread cannot call 'DebugPluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'DiscardPluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'ReloadPluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'SavePluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'CreatePluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'DeleteLocalPluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'GetLocalPluginRevisionAsync' (lacking capability Assistant)",
            "The current thread cannot call 'InstallCloudPluginAsync' (lacking capability Assistant)",
            "The current thread cannot call 'ListBuiltInPluginsAsync' (lacking capability Assistant)",
            "The current thread cannot call 'ListCloudPluginsAsync' (lacking capability Assistant)",
            "The current thread cannot call 'ListLocalPluginsAsync' (lacking capability Assistant)",
            "The current thread cannot call 'UninstallCloudPluginAsync' (lacking capability Assistant)",
            "false Unable to create an Instance of type \"PluginService\"",
        ],
    );
}

#[test]
fn remote_commands_name_their_capability() {
    expect(
        r#"
        local service = game:GetService("RemoteCommandService")
        for _, name in { "GetExecutingPlayer", "GetReceivedUpdateSignal", "GetStoppingSignal", "SendUpdate" } do
            print(select(2, pcall(function() service[name](service) end)))
        end
        "#,
        0,
        &[
            "The current thread cannot call 'GetExecutingPlayer' (lacking capability RemoteCommand)",
            "The current thread cannot call 'GetReceivedUpdateSignal' (lacking capability RemoteCommand)",
            "The current thread cannot call 'GetStoppingSignal' (lacking capability RemoteCommand)",
            "The current thread cannot call 'SendUpdate' (lacking capability RemoteCommand)",
        ],
    );
}

#[test]
fn a_game_script_is_given_no_place_settings_custom_log_or_their_instances() {
    expect(
        r#"
        print(game:GetService("PlaceSettings"), game:GetService("CustomLog"), game:FindService("CustomLog"))
        print(pcall(Instance.new, "CustomLog"))
        local service = game:GetService("AvatarCreationService")
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service)))
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, Instance.new("Part"))))
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, Instance.new("Model"))))
        local model = Instance.new("Model")
        Instance.new("Humanoid", model)
        print(select(2, pcall(service.PrepareAvatarForPreviewAsync, service, model)))
        local root = Instance.new("Part", model)
        root.Name = "HumanoidRootPart"
        print(pcall(service.PrepareAvatarForPreviewAsync, service, model))
        print(#model:GetDescendants())
        "#,
        0,
        &[
            "nil nil nil",
            "false The current thread cannot create 'CustomLog' (lacking capability InternalTest)",
            "Argument 1 missing or nil",
            "Argument 1 is invalid: expected 'Model' instance type",
            "AvatarCreationService:PrepareAvatarForPreviewAsync - Humanoid not found in model.",
            "Humanoid has no HumanoidRootPart.",
            "true",
            "2",
        ],
    );
}

#[test]
fn config_testing_values_take_anything_on_either_side() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Test",
        r#"
        local config = game:GetService("ConfigService")
        for _, value in { 5, Vector3.one, Instance.new("Folder"), function() end, 0 / 0, { 1, a = 2 } } do
            config:SetTestingValue("key", value)
        end
        config:SetTestingValue("", 1)
        config:SetTestingValue({}, 1)
        config:ClearTestingValue("")
        print(select(2, pcall(config.SetTestingValue, config, "key", nil)))
        print(select(2, pcall(config.GetConfigAsync, config)))
        local teleport = game:GetService("TeleportService")
        print(select(2, pcall(teleport.SetTeleportSetting, teleport, "key", nil)))
        teleport:SetTeleportSetting("key", { 1, a = 2 })
        print(#teleport:GetTeleportSetting("key"), teleport:GetTeleportSetting("key").a)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "Argument 2 missing or nil",
            "ConfigService is only available in the game server.",
            "Argument 2 missing or nil",
            "1 nil",
        ]
    );
}

#[test]
fn a_callback_a_script_may_not_set_is_refused_by_capability() {
    expect_in_a_place_holding(
        &["ScriptDebuggerService"],
        r#"
        local debugger = game:FindFirstChildOfClass("ScriptDebuggerService")
        print(pcall(function() debugger.OnStopped = function() end end))
        print(pcall(function() debugger.OnStopped = nil end))
        print(pcall(function() return debugger.OnStopped end))
        print(pcall(function() debugger:Pause() end))
        "#,
        &[
            "false The current thread cannot write 'OnStopped' (lacking capability Plugin)",
            "false The current thread cannot write 'OnStopped' (lacking capability Plugin)",
            "false The current thread cannot read 'OnStopped' (lacking capability Plugin)",
            "false The current thread cannot call 'Pause' (lacking capability Plugin)",
        ],
    );
}

#[test]
fn studio_settings_name_their_capability() {
    expect_in_a_place_holding(
        &["Studio"],
        r#"
        local studio = game:FindFirstChildOfClass("Studio")
        local function show(name, value)
            local _, read = pcall(function() return studio[name] end)
            local _, write = pcall(function() studio[name] = value end)
            print(name, string.match(tostring(read), "cannot read .-capability (%a+)"),
                string.match(tostring(write), "cannot write .-capability (%a+)"))
        end
        for _, name in {
            "AutoResumeSyncOnPlaceOpen", "CommandBarFont", "DefaultInstancesDir", "ExternalEditorSelection", "Font",
            "Hover Box Thickness", "Hover Line Thickness", "IconOverrideDir", "LoadInternalPlugins", "Output Font",
            "Pivot Snap To Geometry Color", "PluginsDir", "ReloadBuiltinPluginsOnChange", "ReloadLocalPluginsOnChange",
            "Selection Box Thickness", "Selection Line Thickness",
        } do
            show(name, 1)
        end
        print(pcall(function() studio.LocalAssetsFolder = 1 end))
        print(pcall(function() return studio.LocalAssetsFolder end))
        "#,
        &[
            "AutoResumeSyncOnPlaceOpen RobloxEngine RobloxEngine",
            "CommandBarFont RobloxScript RobloxScript",
            "DefaultInstancesDir RobloxEngine RobloxEngine",
            "ExternalEditorSelection RobloxScript RobloxScript",
            "Font Plugin Plugin",
            "Hover Box Thickness RobloxEngine RobloxEngine",
            "Hover Line Thickness RobloxEngine RobloxEngine",
            "IconOverrideDir RobloxScript RobloxScript",
            "LoadInternalPlugins RobloxEngine RobloxEngine",
            "Output Font Plugin Plugin",
            "Pivot Snap To Geometry Color RobloxEngine RobloxEngine",
            "PluginsDir Plugin Plugin",
            "ReloadBuiltinPluginsOnChange RobloxEngine RobloxEngine",
            "ReloadLocalPluginsOnChange RobloxEngine RobloxEngine",
            "Selection Box Thickness RobloxEngine RobloxEngine",
            "Selection Line Thickness RobloxEngine RobloxEngine",
            "false The current thread cannot write 'LocalAssetsFolder' (lacking capability RobloxScript)",
            "false Studio.LocalAssetsFolder is not implemented in Rook yet",
        ],
    );
}

#[test]
fn package_details_the_dump_hides_from_scripts_stay_unknown() {
    expect(
        r#"
        print(pcall(function() Instance.new("PackageLink") end))
        "#,
        0,
        &["false Unable to create an Instance of type \"PackageLink\""],
    );
    let mut dom = Dom::new();
    let link = dom.create_by_name("PackageLink").unwrap();
    let workspace = dom.get_service("Workspace").unwrap();
    dom.set_parent(link, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local link = workspace:FindFirstChildOfClass("PackageLink")
        for _, name in { "Creator", "PackageAssetName", "PermissionLevel" } do
            print(select(2, pcall(function() return link[name] end)))
        end
        print(link.PackageId == "", link.VersionNumber)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "Creator is not a valid member of PackageLink \"Workspace.PackageLink\"",
            "PackageAssetName is not a valid member of PackageLink \"Workspace.PackageLink\"",
            "PermissionLevel is not a valid member of PackageLink \"Workspace.PackageLink\"",
            "true 0",
        ]
    );
}

#[test]
fn no_plugin_gui_is_within_a_scripts_reach() {
    expect(
        r#"
        print(pcall(function() Instance.new("PluginGui") end))
        print(pcall(function() Instance.new("DockWidgetPluginGui") end))
        "#,
        0,
        &[
            "false Unable to create an Instance of type \"PluginGui\"",
            "false Unable to create an Instance of type \"DockWidgetPluginGui\"",
        ],
    );
}

#[test]
fn a_plugin_gui_takes_and_drops_its_close_function() {
    let mut dom = Dom::new();
    let gui = dom.create_by_name("DockWidgetPluginGui").unwrap();
    let workspace = dom.get_service("Workspace").unwrap();
    dom.set_parent(gui, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local gui = workspace:FindFirstChildOfClass("DockWidgetPluginGui")
        print(select("#", gui:BindToClose(function() print("closed") end)))
        print(select("#", gui:BindToClose()), select("#", gui:BindToClose(nil)))
        print(pcall(function() gui:BindToClose(5) end))
        "##,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 2),
        ["0", "0 0", "false Unable to cast double to Function"]
    );
}

#[test]
fn no_studio_test_session_is_running() {
    let source = r#"
        local service = game:GetService("StudioTestService")
        print(service:GetTestArgs())
        print(pcall(function() return service:CanLeaveTest() end))
        print(type(service.ExecutePlayModeAsync))
        print(pcall(function() service:EndTest() end))
        print(pcall(function() service:AddPlayers(2) end))
        print(pcall(function() service:AddPlayers("two") end))
        print(pcall(function() service:EndTest("done") end))
        print(pcall(function() service:LeaveTest() end))
        print(pcall(function() service:ExecutePlayModeAsync(nil) end))
        "#;
    let shared =
        "false The current thread cannot call 'ExecutePlayModeAsync' (lacking capability Plugin)";
    let run = |client: bool| {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        finish(&rt, 0)
    };
    assert_eq!(
        run(false),
        [
            "nil",
            "false CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session",
            "function",
            "false Argument 1 missing or nil",
            "false StudioTestService:AddPlayers needs an active multiplayer test, and Rook runs none",
            "false Unable to cast string to int",
            "false StudioTestService:EndTest needs a running Studio test session, and Rook runs none",
            "false CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session",
            shared,
        ]
    );
    assert_eq!(
        run(true),
        [
            "nil",
            "true false",
            "function",
            "false Argument 1 missing or nil",
            "false AddPlayers: can only be called from the server DataModel of a running Studio test session",
            "false Unable to cast string to int",
            "false EndTest: can only be called from the server DataModel of a running Studio play session",
            "false StudioTestService:LeaveTest needs an active multiplayer test, and Rook runs none",
            shared,
        ]
    );
}

const ROLLOUTS: &str = r#"
    local settings = game:FindFirstChildOfClass("PlaceSettings") or game:GetService("PlaceSettings")
    local function show(name, ...) print(pcall(settings[name], settings, ...)) end
    show("GetActiveRollouts")
    show("GetRolloutState", "a")
    show("GetRolloutState")
    show("SetRolloutState", "a", true)
    show("SetRolloutState")
"#;

#[test]
fn place_rollouts_refuse_a_game_script_before_reading_arguments() {
    expect_in_a_place_holding(
        &["PlaceSettings"],
        ROLLOUTS,
        &[
            "GetActiveRollouts",
            "GetRolloutState",
            "GetRolloutState",
            "SetRolloutState",
            "SetRolloutState",
        ]
        .map(|name| {
            format!(
                "false The current thread cannot call '{name}' (lacking capability PluginOrOpenCloud)"
            )
        })
        .each_ref()
        .map(String::as_str),
    );
}

#[test]
fn the_command_bar_passes_the_rollout_capability_check() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in("CommandBar", "CommandBar", ROLLOUTS)
        .unwrap();
    let unimplemented = |name| format!("false PlaceSettings:{name} is not implemented in Rook yet");
    assert_eq!(
        finish(&rt, 0),
        [
            unimplemented("GetActiveRollouts"),
            unimplemented("GetRolloutState"),
            "false Argument 1 missing or nil".into(),
            unimplemented("SetRolloutState"),
            "false Argument 1 missing or nil".into(),
        ]
    );
}

#[test]
fn preparing_an_avatar_adds_the_collision_constraints_studio_adds() {
    expect(
        r##"
        local service = game:GetService("AvatarCreationService")
        local function rig(names)
            local model = Instance.new("Model")
            Instance.new("Humanoid", model)
            for _, name in names do
                Instance.new("Part", model).Name = name
            end
            return model
        end
        local function found(model)
            local list = {}
            for _, o in model:GetDescendants() do
                if o:IsA("NoCollisionConstraint") then
                    table.insert(list, `{o.Name} {o.Part0.Name}-{o.Part1.Name} {o.Parent == o.Part0} {o.Enabled}`)
                end
            end
            table.sort(list)
            return list
        end
        local names = { "HumanoidRootPart", "Head", "UpperTorso", "LowerTorso" }
        for _, side in { "Left", "Right" } do
            for _, limb in { "UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot" } do
                table.insert(names, side .. limb)
            end
        end
        local full = rig(names)
        print(select("#", service:PrepareAvatarForPreviewAsync(full)), #found(full))
        service:PrepareAvatarForPreviewAsync(full)
        print(#found(full))
        for _, line in found(full) do
            print(line)
        end
        local small = rig({ "HumanoidRootPart", "Head" })
        local mine = Instance.new("NoCollisionConstraint")
        mine.Name, mine.Part0, mine.Part1, mine.Enabled = "HumanoidRootPartNoCollision", small.Head, small.Head, false
        mine.Parent = small.Head
        local other = mine:Clone()
        other.Name, other.Parent = "Mine", small.Head
        service:PrepareAvatarForPreviewAsync(small)
        for _, line in found(small) do
            print(line)
        end
        local folder = rig({ "HumanoidRootPart" })
        Instance.new("Folder", folder).Name = "Head"
        service:PrepareAvatarForPreviewAsync(folder)
        print(#found(folder))
        "##,
        0,
        &[
            "0 19",
            "19",
            "HumanoidRootPartNoCollision Head-HumanoidRootPart true true",
            "HumanoidRootPartNoCollision UpperTorso-HumanoidRootPart true true",
            "LeftFootNoCollision LeftUpperLeg-LeftFoot true true",
            "LeftHandNoCollision LeftUpperArm-LeftHand true true",
            "LeftLowerArmNoCollision UpperTorso-LeftLowerArm true true",
            "LeftLowerLegNoCollision LowerTorso-LeftLowerLeg true true",
            "LeftLowerLegNoCollision UpperTorso-LeftLowerLeg true true",
            "LeftUpperArmNoCollision Head-LeftUpperArm true true",
            "LeftUpperArmNoCollision LowerTorso-LeftUpperArm true true",
            "LeftUpperLegNoCollision UpperTorso-LeftUpperLeg true true",
            "RightFootNoCollision RightUpperLeg-RightFoot true true",
            "RightHandNoCollision RightUpperArm-RightHand true true",
            "RightLowerArmNoCollision UpperTorso-RightLowerArm true true",
            "RightLowerLegNoCollision LowerTorso-RightLowerLeg true true",
            "RightLowerLegNoCollision UpperTorso-RightLowerLeg true true",
            "RightUpperArmNoCollision Head-RightUpperArm true true",
            "RightUpperArmNoCollision LowerTorso-RightUpperArm true true",
            "RightUpperLegNoCollision LeftUpperLeg-RightUpperLeg true true",
            "RightUpperLegNoCollision UpperTorso-RightUpperLeg true true",
            "HumanoidRootPartNoCollision Head-HumanoidRootPart true false",
            "Mine Head-Head true false",
            "0",
        ],
    );
}

#[test]
fn connect_takes_nil_and_a_number_and_refuses_other_values() {
    expect(
        r#"
        local event = Instance.new("BindableEvent").Event
        print((pcall(event.Connect, event)))
        print((pcall(event.Connect, event, 1)))
        print((pcall(event.Connect, event, "text")))
        "#,
        0,
        &["true", "true", "false"],
    );
}

#[test]
fn a_constrained_value_clamps_a_write_and_reports_the_value_once() {
    expect(
        r#"
        for _, class in { "IntConstrainedValue", "DoubleConstrainedValue" } do
            local value = Instance.new(class)
            value.MinValue, value.MaxValue = 0, 10
            value.Parent = workspace
            value.Changed:Connect(function(new) print("changed", new) end)
            value:GetPropertyChangedSignal("Value"):Connect(function() print("value") end)
            value:GetPropertyChangedSignal("ConstrainedValue"):Connect(function() print("stored") end)
            value.Value = 20
            value.MaxValue = 5
            print(value.Value, value.ConstrainedValue)
        end
        "#,
        1,
        &[
            "changed 10",
            "value",
            "10 10",
            "changed 10",
            "value",
            "10 10",
        ],
    );
}

#[test]
fn events_scripts_may_not_hear_can_be_read_but_not_connected() {
    expect(
        r#"
        local function report(service, name)
            local ok, signal = pcall(function() return game:GetService(service)[name] end)
            print(ok, typeof(signal))
            local connected, message = pcall(function() signal:Connect(print) end)
            print(connected, (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        report("RunService", "Misprediction")
        report("ChangeHistoryService", "OnUndo")
        "#,
        1,
        &[
            "true RBXScriptSignal",
            "false The current thread cannot connect 'Misprediction' (lacking capability PluginOrOpenCloud)",
            "true RBXScriptSignal",
            "false The current thread cannot connect 'OnUndo' (lacking capability Plugin)",
        ],
    );
}

#[test]
fn script_context_error_reports_uncaught_errors_only() {
    let out = run_compiled(
        r#"
        game:GetService("ScriptContext").Error:Connect(function(message, trace, source)
            print((string.gsub(message, "^[^%s]+:%d+: ", "")), trace ~= "", typeof(source))
        end)
        task.spawn(error, "spawned", 0)
        task.spawn(function() error("level") end)
        pcall(error, "caught")
        warn("warned")
        "#,
        1,
        false,
    );
    let printed: Vec<_> = (out.iter())
        .filter(|line| !line.starts_with("ERR") && !line.starts_with("WARN"))
        .collect();
    assert_eq!(printed, ["spawned false Instance", "level true Instance"]);
}

#[test]
fn tag_added_and_removed_fire_for_the_first_and_last_instance_in_the_data_model() {
    expect(
        r#"
        local tags = game:GetService("CollectionService")
        tags.TagAdded:Connect(function(tag) print("added", tag) end)
        tags.TagRemoved:Connect(function(tag) print("removed", tag) end)
        local loose, a, b = Instance.new("Folder"), Instance.new("Folder"), Instance.new("Folder")
        a.Parent, b.Parent = workspace, workspace
        loose:AddTag("T")
        a:AddTag("T")
        b:AddTag("T")
        b:RemoveTag("T")
        a.Parent = nil
        a.Parent = workspace
        "#,
        1,
        &["added T", "removed T", "added T"],
    );
}

#[test]
fn item_changed_names_each_property_that_changes_in_the_game() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Parent = workspace
        local loose = Instance.new("Folder")
        local got = {}
        game.ItemChanged:Connect(function(item, property)
            if item == part or item == loose then
                table.insert(got, property)
            end
        end)
        local function step(change)
            table.clear(got)
            change()
            table.sort(got)
            print(#got, table.concat(got, " "))
        end
        step(function() part.Name = "A" end)
        step(function() part.Name = "A" end)
        step(function() part.Size = Vector3.new(2, 2, 2) end)
        step(function() part:SetAttribute("A", 1) end)
        step(function() loose.Name = "B" end)
        "#,
        1,
        &["1 Name", "0 ", "3 AssemblyMass Mass Size", "0 ", "0 "],
    );
}
