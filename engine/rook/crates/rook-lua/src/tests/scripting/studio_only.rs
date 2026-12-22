use crate::tests::*;

#[test]
fn plugin_services_name_the_assistant_capability() {
    expect(
        r#"
        local debug = game:GetService("PluginDebugService")
        local plugins = game:GetService("PluginService")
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
        0,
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
fn place_settings_belong_to_plugins_and_open_cloud() {
    expect(
        r#"
        local settings = game:GetService("PlaceSettings")
        print(settings.ClassName)
        print(pcall(function() settings:GetActiveRollouts() end))
        print(pcall(function() settings:GetRolloutState("NextGenerationReplication") end))
        print(pcall(function() settings:SetRolloutState("NextGenerationReplication", Enum.RolloutState.Enabled) end))
        "#,
        0,
        &[
            "PlaceSettings",
            "false The current thread cannot call 'GetActiveRollouts' (lacking capability PluginOrOpenCloud)",
            "false The current thread cannot call 'GetRolloutState' (lacking capability PluginOrOpenCloud)",
            "false The current thread cannot call 'SetRolloutState' (lacking capability PluginOrOpenCloud)",
        ],
    );
}

#[test]
fn a_callback_a_script_may_not_set_is_refused_by_capability() {
    expect(
        r#"
        local debugger = game:GetService("ScriptDebuggerService")
        print(pcall(function() debugger.OnStopped = function() end end))
        print(pcall(function() debugger.OnStopped = nil end))
        print(pcall(function() return debugger.OnStopped end))
        print(pcall(function() debugger:Pause() end))
        "#,
        0,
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
    expect(
        r#"
        local studio = game:GetService("Studio")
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
        0,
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
        print(service:CanLeaveTest(), service:GetTestArgs())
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
            "false nil",
            "false StudioTestService:AddPlayers needs an active multiplayer test, and Rook runs none",
            "false Unable to cast string to int",
            "false StudioTestService:EndTest needs a running Studio test session, and Rook runs none",
            "false StudioTestService:LeaveTest can only be called on the client",
            shared,
        ]
    );
    assert_eq!(
        run(true),
        [
            "false nil",
            "false StudioTestService:AddPlayers can only be called on the server",
            "false Unable to cast string to int",
            "false StudioTestService:EndTest can only be called on the server",
            "false StudioTestService:LeaveTest needs an active multiplayer test, and Rook runs none",
            shared,
        ]
    );
}
