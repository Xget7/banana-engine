use crate::tests::*;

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
