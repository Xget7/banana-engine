use crate::tests::*;

#[test]
fn load_string_enabled_is_hidden_from_scripts_and_keeps_loadstring_off() {
    expect(
        r##"
        local sss = game:GetService("ServerScriptService")
        local function report(label, fn)
            local ok, value = pcall(fn)
            print(label, ok, value)
        end
        report("read", function() return sss.LoadStringEnabled end)
        report("write", function() sss.LoadStringEnabled = true end)
        report("modified", function() return sss:IsPropertyModified("LoadStringEnabled") end)
        report("changed", function() return sss:GetPropertyChangedSignal("LoadStringEnabled") end)
        report("styled", function() return sss:GetStyled("LoadStringEnabled") end)
        report("styled changed", function() return sss:GetStyledPropertyChangedSignal("LoadStringEnabled") end)
        report("reset", function() return sss:ResetPropertyToDefault("LoadStringEnabled") end)
        print("call", pcall(function() return loadstring("return 1") end))
        "##,
        0,
        &[
            "read false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "write false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "modified false Invalid argument to IsPropertyModified(): Class ServerScriptService has no property named `LoadStringEnabled`",
            "changed false LoadStringEnabled is not a scriptable property.",
            "styled false GetStyled(): No such property named `LoadStringEnabled`",
            "styled changed false LoadStringEnabled is not a valid property name.",
            "reset false Invalid argument to ResetPropertyToDefault(): Class ServerScriptService has no property named `LoadStringEnabled`",
            "call false loadstring() is not available",
        ],
    );
}
