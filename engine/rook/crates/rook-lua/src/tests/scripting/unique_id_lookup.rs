use rook_dom::Dom;
use rook_types::Value;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn unique_id_remote_command_denies_server_scripts_before_arguments() {
    expect(
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("missing", function() return service:GetOrCreateUniqueIdRemoteCommand() end)
        report("nil", function() return service:GetOrCreateUniqueIdRemoteCommand(nil) end)
        report("number", function() return service:GetOrCreateUniqueIdRemoteCommand(5) end)
        report("table", function() return service:GetOrCreateUniqueIdRemoteCommand({}) end)
        report("datatype", function() return service:GetOrCreateUniqueIdRemoteCommand(CFrame.new()) end)
        report("valid", function() return service:GetOrCreateUniqueIdRemoteCommand(part) end)
        report("valid again", function() return service:GetOrCreateUniqueIdRemoteCommand(part) end)
        "##,
        0,
        &[
            "missing false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "nil false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "number false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "table false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "datatype false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "valid false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "valid again false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
        ],
    );
}

#[test]
fn denied_remote_command_leaves_unique_ids_untouched() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let holder = dom.create_by_name("Folder").unwrap();
    dom.set_name(holder, "Holder".into()).unwrap();
    dom.set_parent(holder, Some(workspace)).unwrap();
    let missing = dom.create_by_name("Part").unwrap();
    dom.set_name(missing, "Missing".into()).unwrap();
    dom.set_parent(missing, Some(holder)).unwrap();
    let keep = dom.create_by_name("Part").unwrap();
    dom.set_name(keep, "Keep".into()).unwrap();
    dom.set_parent(keep, Some(holder)).unwrap();
    let loaded = rbx_types::UniqueId::new(1, 2, 3);
    let property = dom.property_id(keep, "UniqueId").unwrap();
    dom.load_property(keep, property, Value::UniqueId(loaded));

    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local holder = workspace.Holder
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("holder", function() return service:GetOrCreateUniqueIdRemoteCommand(holder) end)
        report("missing", function() return service:GetOrCreateUniqueIdRemoteCommand(holder.Missing) end)
        report("keep", function() return service:GetOrCreateUniqueIdRemoteCommand(holder.Keep) end)
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "holder false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "missing false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "keep false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
        ]
    );
    let w = rt.world();
    for id in [holder, missing] {
        let property = w.dom.property_id(id, "UniqueId").unwrap();
        let has_id = matches!(
            w.dom.property(id, property),
            Some(Value::UniqueId(uid)) if !uid.is_nil()
        );
        assert!(!has_id);
    }
    let property = w.dom.property_id(keep, "UniqueId").unwrap();
    match w.dom.property(keep, property) {
        Some(Value::UniqueId(uid)) => {
            assert_eq!(uid.to_string(), "00000000000000030000000200000001")
        }
        _ => panic!("loaded UniqueId was cleared"),
    }
}

#[test]
fn unique_id_lookup_identity_and_hidden_member_denials() {
    expect(
        r##"
        local service = game:GetService("UniqueIdLookupService")
        print(
            service.ClassName,
            service:IsA("Instance"),
            service:IsA("UniqueIdLookupService"),
            game:GetService("UniqueIdLookupService") == service
        )
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("hidden unique", function() return service:GetOrCreateUniqueId(part) end)
        report("hidden lookup", function() return service:GetInstanceByRfc4122String("x") end)
        report("property", function() return part.UniqueId end)
        local parentOk, parentErr = pcall(function() service.Parent = workspace end)
        print("parent", parentOk, string.find(tostring(parentErr), "locked", 1, true) ~= nil)
        report("new", function() return Instance.new("UniqueIdLookupService") end)
        "##,
        0,
        &[
            "UniqueIdLookupService true true true",
            "hidden unique false The current thread cannot call 'GetOrCreateUniqueId' (lacking capability RobloxScript)",
            "hidden lookup false The current thread cannot call 'GetInstanceByRfc4122String' (lacking capability RobloxScript)",
            "property false The current thread cannot read 'UniqueId' (lacking capability RobloxScript)",
            "parent false true",
            "new false Unable to create an Instance of type \"UniqueIdLookupService\"",
        ],
    );
}

#[test]
fn unique_id_remote_command_denies_client_scripts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("missing", function() return service:GetOrCreateUniqueIdRemoteCommand() end)
        report("invalid", function() return service:GetOrCreateUniqueIdRemoteCommand(5) end)
        report("valid", function() return service:GetOrCreateUniqueIdRemoteCommand(part) end)
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "missing false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "invalid false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
            "valid false The current thread cannot call 'GetOrCreateUniqueIdRemoteCommand' (lacking capability RemoteCommand)",
        ]
    );
}
