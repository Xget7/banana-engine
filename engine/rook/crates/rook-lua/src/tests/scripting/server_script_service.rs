use rook_dom::Dom;
use rook_types::Value;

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
        print("parent", parentOk, (string.gsub(tostring(parentErr), "^[^ ]+:%d+: ", "")))
        "##,
        0,
        &[
            "ServerScriptService ServerScriptService true true true true",
            "ServerScriptService true",
            "new false Unable to create an Instance of type \"ServerScriptService\"",
            "parent false Cannot change Parent of type ServerScriptService",
        ],
    );
}

#[test]
fn host_load_string_enabled_enables_loadstring_without_exposing_property() {
    let mut dom = Dom::new();
    let sss = dom.get_service("ServerScriptService").unwrap();
    dom.set_property_by_name(sss, "LoadStringEnabled", Value::Bool(true))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "ServerScriptService.Run",
        r##"
        local ok, err = pcall(function() return game:GetService("ServerScriptService").LoadStringEnabled end)
        print("read", ok, err)
        local compiled, compileErr = loadstring("return 2 + 3", "chunk")
        print("compiled", type(compiled), compileErr, compiled and compiled())
        local broken, syntaxErr = loadstring("return +")
        print("broken", broken == nil, type(syntaxErr), string.find(tostring(syntaxErr), "Expected", 1, true) ~= nil)
        "##,
        None,
    )
    .unwrap();
    let out = finish(&rt, 0);
    assert_eq!(
        out,
        [
            "read false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "compiled function nil 5",
            "broken true string true",
        ]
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
        local function report(label, fn)
            local ok, value = pcall(fn)
            print(label, ok, value)
        end
        report("client read", function() return sss.LoadStringEnabled end)
        report("client write", function() sss.LoadStringEnabled = true end)
        print("client call", pcall(function() return loadstring("return 1") end))
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = finish(&rt, 0);
    assert_eq!(
        out,
        [
            "client read false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "client write false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "client call false loadstring() is not available",
        ]
    );
}
