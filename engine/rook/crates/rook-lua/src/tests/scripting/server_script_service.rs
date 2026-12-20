use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn server_script_service_identity_and_scriptability() {
    expect(
        r##"
        local sss = game:GetService("ServerScriptService")
        print(
            sss.ClassName,
            sss.Name,
            sss:IsA("Instance"),
            sss:IsA("ServerScriptService"),
            game:GetService("ServerScriptService") == sss,
            game.ServerScriptService == sss
        )
        print(sss:GetFullName(), sss.Parent == game)
        local newOk, newErr = pcall(function() return Instance.new("ServerScriptService") end)
        print("new", newOk, newErr)
        local parentOk, parentErr = pcall(function() sss.Parent = workspace end)
        print("parent", parentOk, string.find(tostring(parentErr), "locked", 1, true) ~= nil)
        "##,
        0,
        &[
            "ServerScriptService ServerScriptService true true true true",
            "ServerScriptService true",
            "new false Unable to create an Instance of type \"ServerScriptService\"",
            "parent false true",
        ],
    );
}

#[test]
fn load_string_enabled_defaults_false_is_scriptable_and_toggles_loadstring() {
    expect(
        r##"
        local sss = game:GetService("ServerScriptService")
        print("initial", sss.LoadStringEnabled, typeof(sss.LoadStringEnabled), sss:IsPropertyModified("LoadStringEnabled"), type(loadstring))
        sss:GetPropertyChangedSignal("LoadStringEnabled"):Connect(function()
            print("changed", sss.LoadStringEnabled, type(loadstring))
        end)
        local ok, err = pcall(function() sss.LoadStringEnabled = true end)
        print("enable", ok, err, sss.LoadStringEnabled, sss:IsPropertyModified("LoadStringEnabled"), type(loadstring))
        local compiled, compileErr = loadstring("return 2 + 3", "chunk")
        print("compiled", type(compiled), compileErr, compiled and compiled())
        local broken, syntaxErr = loadstring("return +")
        print("broken", broken == nil, type(syntaxErr), string.find(tostring(syntaxErr), "Expected", 1, true) ~= nil)
        sss.LoadStringEnabled = false
        print("disable", sss.LoadStringEnabled, type(loadstring))
        local callOk, callErr = pcall(function() return loadstring("return 1") end)
        print("disabled call", callOk, string.find(tostring(callErr), "nil value", 1, true) ~= nil)
        sss.LoadStringEnabled = "yes"
        print("truthy", sss.LoadStringEnabled, type(loadstring))
        sss.LoadStringEnabled = nil
        print("nil", sss.LoadStringEnabled, type(loadstring))
        sss.LoadStringEnabled = true
        sss:ResetPropertyToDefault("LoadStringEnabled")
        print("reset", sss.LoadStringEnabled, sss:IsPropertyModified("LoadStringEnabled"), type(loadstring))
        local changed = 0
        sss:GetPropertyChangedSignal("LoadStringEnabled"):Connect(function() changed += 1 end)
        sss.LoadStringEnabled = true
        sss.LoadStringEnabled = true
        print("repeated", changed, sss.LoadStringEnabled, type(loadstring))
        "##,
        0,
        &[
            "initial false boolean false nil",
            "changed true function",
            "enable true nil true true function",
            "compiled function nil 5",
            "broken true string true",
            "changed false nil",
            "disable false nil",
            "disabled call false true",
            "changed true function",
            "truthy true function",
            "changed false nil",
            "nil false nil",
            "changed true function",
            "changed false nil",
            "reset false false nil",
            "changed true function",
            "repeated 1 true function",
        ],
    );
}

#[test]
fn load_string_is_never_enabled_on_a_client() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r##"
        local sss = game:GetService("ServerScriptService")
        print("client default", sss.LoadStringEnabled, type(loadstring))
        sss.LoadStringEnabled = true
        print("client enable", sss.LoadStringEnabled, type(loadstring))
        local ok = pcall(function() return loadstring("return 1") end)
        print("client call", ok)
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = finish(&rt, 0);
    assert_eq!(
        out,
        [
            "client default false nil",
            "client enable true nil",
            "client call false",
        ]
    );
}
