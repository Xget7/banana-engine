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
