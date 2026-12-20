use crate::tests::*;

#[test]
fn starter_gui_switches_are_scriptable_and_typed() {
    expect(
        r#"
        local sg = game:GetService("StarterGui")
        print("identity", sg.ClassName, sg.Name, sg:IsA("BasePlayerGui"), sg:IsA("Instance"), sg.Parent == game, game:GetService("StarterGui") == sg)
        local switches = {
            { name = "ClipsDescendantsSupportsRotation", enabled = Enum.RolloutState.Enabled, disabled = Enum.RolloutState.Disabled, default = Enum.RolloutState.Default },
            { name = "RtlTextSupport", enabled = Enum.RtlTextSupport.Enabled, disabled = Enum.RtlTextSupport.Disabled, default = Enum.RtlTextSupport.Default },
            { name = "VirtualCursorMode", enabled = Enum.VirtualCursorMode.Enabled, disabled = Enum.VirtualCursorMode.Disabled, default = Enum.VirtualCursorMode.Default },
        }
        for _, s in ipairs(switches) do
            local hits = 0
            local conn = sg:GetPropertyChangedSignal(s.name):Connect(function() hits += 1 end)
            print("default", s.name, sg[s.name], sg[s.name] == s.default)
            sg[s.name] = s.enabled
            print("enabled", sg[s.name] == s.enabled, hits, sg:IsPropertyModified(s.name))
            sg[s.name] = s.disabled
            print("disabled", sg[s.name] == s.disabled, hits)
            print("same", pcall(function() sg[s.name] = s.disabled end), hits)
            print("string", pcall(function() sg[s.name] = "nope" end))
            print("boolean", pcall(function() sg[s.name] = true end))
            print("wrong enum", pcall(function() sg[s.name] = Enum.CoreGuiType.Backpack end))
            print("values", sg[s.name] == s.disabled, hits)
            conn:Disconnect()
            sg:ResetPropertyToDefault(s.name)
            print("reset", sg[s.name] == s.default, sg:IsPropertyModified(s.name))
        end
        "#,
        0,
        &[
            "identity StarterGui StarterGui true true true true",
            "default ClipsDescendantsSupportsRotation Enum.RolloutState.Default true",
            "enabled true 1 true",
            "disabled true 2",
            "same true 2",
            "string false Unable to assign property ClipsDescendantsSupportsRotation. Invalid value \"nope\" for enum RolloutState",
            "boolean false Unable to assign property ClipsDescendantsSupportsRotation. EnumItem expected, got boolean",
            "wrong enum false Unable to assign property ClipsDescendantsSupportsRotation. Invalid value \"Backpack\" for enum RolloutState",
            "values true 2",
            "reset true false",
            "default RtlTextSupport Enum.RtlTextSupport.Default true",
            "enabled true 1 true",
            "disabled true 2",
            "same true 2",
            "string false Unable to assign property RtlTextSupport. Invalid value \"nope\" for enum RtlTextSupport",
            "boolean false Unable to assign property RtlTextSupport. EnumItem expected, got boolean",
            "wrong enum false Unable to assign property RtlTextSupport. Invalid value \"Backpack\" for enum RtlTextSupport",
            "values true 2",
            "reset true false",
            "default VirtualCursorMode Enum.VirtualCursorMode.Default true",
            "enabled true 1 true",
            "disabled true 2",
            "same true 2",
            "string false Unable to assign property VirtualCursorMode. Invalid value \"nope\" for enum VirtualCursorMode",
            "boolean false Unable to assign property VirtualCursorMode. EnumItem expected, got boolean",
            "wrong enum false Unable to assign property VirtualCursorMode. Invalid value \"Backpack\" for enum VirtualCursorMode",
            "values true 2",
            "reset true false",
        ],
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
        print("event", pcall(function() return sg.CoreGuiChangedSignal end))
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
            "event false The current thread cannot access 'CoreGuiChangedSignal' (lacking capability RobloxScript)",
            "state true true",
            "off false false",
            "all off false false",
            "all on true true",
            "bad get false invalid argument #1 to 'GetCoreGuiEnabled' (CoreGuiType expected, got string)",
            "bad set false invalid argument #1 to 'SetCoreGuiEnabled' (CoreGuiType expected, got string)",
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
        ]
    );
}
