use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

#[test]
fn starter_gui_properties_match_studio_game_access() {
    expect(
        r#"
        local sg = game:GetService("StarterGui")
        print("identity", sg.ClassName, sg.Name, sg:IsA("BasePlayerGui"), sg:IsA("Instance"), sg.Parent == game, game:GetService("StarterGui") == sg)
        local absent = {
            { name = "ClipsDescendantsSupportsRotation", on = Enum.RolloutState.Enabled },
            { name = "RtlTextSupport", on = Enum.RtlTextSupport.Enabled },
        }
        for _, entry in ipairs(absent) do
            local readOk, readErr = pcall(function() return sg[entry.name] end)
            local writeOk, writeErr = pcall(function() sg[entry.name] = entry.on end)
            print("absent", entry.name, readOk, readErr, writeOk, writeErr)
        end
        local readOk, readErr = pcall(function() return sg.VirtualCursorMode end)
        local writeOk, writeErr = pcall(function() sg.VirtualCursorMode = Enum.VirtualCursorMode.Enabled end)
        local wrongOk, wrongErr = pcall(function() sg.VirtualCursorMode = "bad" end)
        print("cursor", readOk, readErr, writeOk, writeErr, wrongOk, wrongErr)
        local folder = Instance.new("Folder")
        print("wrong owner", pcall(function() return folder.ClipsDescendantsSupportsRotation end))
        folder:Destroy()
        "#,
        0,
        &[
            "identity StarterGui StarterGui true true true true",
            r#"absent ClipsDescendantsSupportsRotation false ClipsDescendantsSupportsRotation is not a valid member of StarterGui "StarterGui" false ClipsDescendantsSupportsRotation is not a valid member of StarterGui "StarterGui""#,
            r#"absent RtlTextSupport false RtlTextSupport is not a valid member of StarterGui "StarterGui" false RtlTextSupport is not a valid member of StarterGui "StarterGui""#,
            "cursor false The current thread cannot read 'VirtualCursorMode' (lacking capability PluginOrOpenCloud) false The current thread cannot write 'VirtualCursorMode' (lacking capability PluginOrOpenCloud) false The current thread cannot write 'VirtualCursorMode' (lacking capability PluginOrOpenCloud)",
            r#"wrong owner false ClipsDescendantsSupportsRotation is not a valid member of Folder "Folder""#,
        ],
    );
}

#[test]
fn starter_gui_virtual_cursor_mode_is_typed_for_command_bar() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local sg = game:GetService("StarterGui")
        local hits = 0
        sg:GetPropertyChangedSignal("VirtualCursorMode"):Connect(function() hits += 1 end)
        print("default", sg.VirtualCursorMode, sg.VirtualCursorMode == Enum.VirtualCursorMode.Default, sg:IsPropertyModified("VirtualCursorMode"))
        sg.VirtualCursorMode = Enum.VirtualCursorMode.Enabled
        print("enabled", sg.VirtualCursorMode, hits, sg:IsPropertyModified("VirtualCursorMode"))
        sg.VirtualCursorMode = Enum.VirtualCursorMode.Disabled
        print("disabled", sg.VirtualCursorMode, hits)
        print("same", pcall(function() sg.VirtualCursorMode = Enum.VirtualCursorMode.Disabled end), hits)
        print("string", pcall(function() sg.VirtualCursorMode = "nope" end))
        print("boolean", pcall(function() sg.VirtualCursorMode = true end))
        print("wrong enum", pcall(function() sg.VirtualCursorMode = Enum.CoreGuiType.Backpack end))
        print("values", sg.VirtualCursorMode == Enum.VirtualCursorMode.Disabled, hits)
        sg:ResetPropertyToDefault("VirtualCursorMode")
        print("reset", sg.VirtualCursorMode == Enum.VirtualCursorMode.Default, sg:IsPropertyModified("VirtualCursorMode"))
        for _, name in ipairs({"ClipsDescendantsSupportsRotation", "RtlTextSupport"}) do
            print("absent", name, pcall(function() return sg[name] end))
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "default Enum.VirtualCursorMode.Default true false",
            "enabled Enum.VirtualCursorMode.Enabled 1 true",
            "disabled Enum.VirtualCursorMode.Disabled 2",
            "same true 2",
            r#"string false Unable to assign property VirtualCursorMode. Invalid value "nope" for enum VirtualCursorMode"#,
            "boolean false Unable to assign property VirtualCursorMode. EnumItem, number, or string expected, got boolean",
            "wrong enum false Unable to assign property VirtualCursorMode. EnumItem of type VirtualCursorMode expected, got an EnumItem of type CoreGuiType",
            "values true 2",
            "reset true false",
            r#"absent ClipsDescendantsSupportsRotation false ClipsDescendantsSupportsRotation is not a valid member of StarterGui "StarterGui""#,
            r#"absent RtlTextSupport false RtlTextSupport is not a valid member of StarterGui "StarterGui""#,
        ]
    );
    rt.run_source(
        "Workspace.Script",
        r#"
        local sg = game:GetService("StarterGui")
        print("read", pcall(function() return sg.VirtualCursorMode end))
        print("write", pcall(function() sg.VirtualCursorMode = Enum.VirtualCursorMode.Enabled end))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "read false The current thread cannot read 'VirtualCursorMode' (lacking capability PluginOrOpenCloud)",
            "write false The current thread cannot write 'VirtualCursorMode' (lacking capability PluginOrOpenCloud)",
        ]
    );
}

#[test]
fn starter_gui_core_methods_validate_and_deny_game_scripts() {
    expect(
        r#"
        local sg = game:GetService("StarterGui")
        print("setcore", pcall(function() return sg:SetCore("Nope", true) end))
        print("getcore", pcall(function() return sg:GetCore("Nope") end))
        print("register set", pcall(function() return sg:RegisterSetCore("Nope", function() end) end))
        print("register get", pcall(function() return sg:RegisterGetCore("Nope", function() end) end))
        print("read", pcall(function() return typeof(sg.CoreGuiChangedSignal) end))
        print("event", pcall(function() return sg.CoreGuiChangedSignal:Once(print) end))
        print("wait", pcall(function() return sg.CoreGuiChangedSignal:Wait() end))
        print("state", sg:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, false)
        print("off", sg:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.All, false)
        print("all off", sg:GetCoreGuiEnabled(Enum.CoreGuiType.PlayerList), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.All, true)
        print("all on", sg:GetCoreGuiEnabled(Enum.CoreGuiType.PlayerList), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        print("bad get", pcall(function() return sg:GetCoreGuiEnabled("Nope") end))
        print("bad set", pcall(function() return sg:SetCoreGuiEnabled("Nope", true) end))
        "#,
        0,
        &[
            "setcore false SetCore: Nope has not been registered by the CoreScripts",
            "getcore false GetCore: Nope has not been registered by the CoreScripts",
            "register set false The current thread cannot call 'RegisterSetCore' (lacking capability RobloxScript)",
            "register get false The current thread cannot call 'RegisterGetCore' (lacking capability RobloxScript)",
            "read true RBXScriptSignal",
            "event false The current thread cannot connect 'CoreGuiChangedSignal' (lacking capability RobloxScript)",
            "wait false The current thread cannot wait 'CoreGuiChangedSignal' (lacking capability RobloxScript)",
            "state true true",
            "off false false",
            "all off false false",
            "all on true true",
            "bad get false Unable to cast string to CoreGuiType",
            "bad set false Unable to cast string to CoreGuiType",
        ],
    );
}

#[test]
fn core_scripts_register_and_call_starter_gui_handlers() {
    let lines = run_core(
        r#"
        local sg = game:GetService("StarterGui")
        local seen = {}
        sg.CoreGuiChangedSignal:Connect(function(kind, enabled)
            table.insert(seen, kind.Name .. "=" .. tostring(enabled))
        end)
        sg:RegisterSetCore("Test", function(v) print("set", v) end)
        sg:RegisterGetCore("Test", function() return "value" end)
        print("get", sg:GetCore("Test"))
        sg:SetCore("Test", 7)
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, false)
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.All, true)
        print("seen", table.concat(seen, " "))
        print("state", sg:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        print("cursor", sg.VirtualCursorMode)
        sg.VirtualCursorMode = Enum.VirtualCursorMode.Enabled
        print("cursor set", sg.VirtualCursorMode)
        "#,
        1,
    );
    assert_eq!(
        lines,
        [
            "get value",
            "set 7",
            "seen Backpack=false All=true",
            "state true true",
            "cursor Enum.VirtualCursorMode.Default",
            "cursor set Enum.VirtualCursorMode.Enabled",
        ]
    );
}
