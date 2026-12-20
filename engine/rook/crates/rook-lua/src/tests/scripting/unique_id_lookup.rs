use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn unique_id_remote_command_returns_stable_hex_strings_for_graph() {
    expect(
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local folder = Instance.new("Folder")
        local child = Instance.new("Part", folder)
        local grandchild = Instance.new("Folder", child)
        local first = service:GetOrCreateUniqueIdRemoteCommand(folder)
        local again = service:GetOrCreateUniqueIdRemoteCommand(folder)
        local childId = service:GetOrCreateUniqueIdRemoteCommand(child)
        local grandchildId = service:GetOrCreateUniqueIdRemoteCommand(grandchild)
        print(typeof(first), #first, string.match(first, "^[0-9a-f]+$") ~= nil)
        print(first == again, first ~= childId, childId ~= grandchildId, first ~= grandchildId)
        print(#childId, #grandchildId, string.match(grandchildId, "^[0-9a-f]+$") ~= nil)
        local other = Instance.new("Part")
        print(service:GetOrCreateUniqueIdRemoteCommand(other) ~= first)
        "##,
        0,
        &[
            "string 32 true",
            "true true true true",
            "32 32 true",
            "true",
        ],
    );
}

#[test]
fn unique_id_command_preserves_loaded_ids_and_fills_missing_descendants() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let holder = dom.create_by_name("Folder").unwrap();
    dom.set_name(holder, "Holder".into()).unwrap();
    dom.set_parent(holder, Some(workspace)).unwrap();
    let keep = dom.create_by_name("Part").unwrap();
    dom.set_name(keep, "Keep".into()).unwrap();
    dom.set_parent(keep, Some(holder)).unwrap();
    let loaded = rbx_types::UniqueId::new(1, 2, 3);
    let property = dom.property_id(keep, "UniqueId").unwrap();
    dom.load_property(keep, property, rook_types::Value::UniqueId(loaded));

    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local holder = workspace.Holder
        local holderId = service:GetOrCreateUniqueIdRemoteCommand(holder)
        local keepId = service:GetOrCreateUniqueIdRemoteCommand(holder.Keep)
        print(#holderId, holderId ~= keepId, keepId == "00000000000000030000000200000001")
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["32 true true"]);
}

#[test]
fn unique_id_lookup_identity_argument_errors_and_denials() {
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
        report("missing", function() return service:GetOrCreateUniqueIdRemoteCommand() end)
        report("nil", function() return service:GetOrCreateUniqueIdRemoteCommand(nil) end)
        report("number", function() return service:GetOrCreateUniqueIdRemoteCommand(5) end)
        report("table", function() return service:GetOrCreateUniqueIdRemoteCommand({}) end)
        report("datatype", function() return service:GetOrCreateUniqueIdRemoteCommand(CFrame.new()) end)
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
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "number false Unable to cast value to Object",
            "table false Unable to cast value to Object",
            "datatype false Unable to cast value to Object",
            "hidden unique false The current thread cannot call 'GetOrCreateUniqueId' (lacking capability RobloxScript)",
            "hidden lookup false The current thread cannot call 'GetInstanceByRfc4122String' (lacking capability RobloxScript)",
            "property false The current thread cannot read 'UniqueId' (lacking capability RobloxScript)",
            "parent false true",
            "new false Unable to create an Instance of type \"UniqueIdLookupService\"",
        ],
    );
}

#[test]
fn unique_id_lookup_works_in_a_client_data_model() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r##"
        local service = game:GetService("UniqueIdLookupService")
        local part = Instance.new("Part")
        local id = service:GetOrCreateUniqueIdRemoteCommand(part)
        print(#id, id == service:GetOrCreateUniqueIdRemoteCommand(part))
        "##,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["32 true"]);
}
