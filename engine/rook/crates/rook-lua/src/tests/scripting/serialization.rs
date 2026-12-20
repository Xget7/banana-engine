use rook_dom::Dom;
use rook_formats::Format;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

fn command_bar() -> Runtime {
    Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn command_bar_script(rt: &Runtime, source: &str) -> Vec<String> {
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.take_log().into_iter().map(|e| e.message).collect()
}

#[test]
fn serialization_service_requires_plugin_or_open_cloud_and_lists_unlisted_members() {
    expect(
        r##"
        local service = game:GetService("SerializationService")
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("serialize", function() return service:SerializeInstancesAsync({ part }) end)
        report("deserialize", function() return service:DeserializeInstancesAsync(buffer.create(0)) end)
        report("serialize value", function() return service:SerializeValue({}) end)
        report("deserialize value", function() return service:DeserializeValue(buffer.create(0)) end)
        "##,
        0,
        &[
            "serialize false The current thread cannot call 'SerializeInstancesAsync' (lacking capability PluginOrOpenCloud)",
            "deserialize false The current thread cannot call 'DeserializeInstancesAsync' (lacking capability PluginOrOpenCloud)",
            "serialize value false SerializeValue is not a valid member of SerializationService \"SerializationService\"",
            "deserialize value false DeserializeValue is not a valid member of SerializationService \"SerializationService\"",
        ],
    );
}

#[test]
fn serialization_service_identity_and_creation_denial() {
    expect(
        r##"
        local service = game:GetService("SerializationService")
        print(service.ClassName, service:IsA("Instance"), service:IsA("SerializationService"), game:GetService("SerializationService") == service)
        local ok, err = pcall(function() return Instance.new("SerializationService") end)
        print(ok, err)
        "##,
        0,
        &[
            "SerializationService true true true",
            "false Unable to create an Instance of type \"SerializationService\"",
        ],
    );
}

#[test]
fn serialization_service_round_trips_instances_and_detaches_copies() {
    let rt = command_bar();
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local model = Instance.new("Model")
        model.Name = "Pack"
        local part = Instance.new("Part", model)
        part.Name = "MyPart"
        part.Anchored = true
        part.Size = Vector3.new(4, 1, 4)
        part.Color = Color3.fromRGB(255, 128, 0)
        part:SetAttribute("Rank", 5)
        local inner = Instance.new("Folder", part)
        inner.Name = "Inner"
        local loose = Instance.new("Part")
        loose.Name = "Loose"

        local data = service:SerializeInstancesAsync({ model, loose })
        print("buffer", typeof(data), buffer.len(data) > 0, #model:GetChildren())

        local list = service:DeserializeInstancesAsync(data)
        print("list", typeof(list), #list, list[1].Name, list[1].ClassName, list[2].Name, list[1].Parent == nil, list[2].Parent == nil)
        local restored = list[1]
        print(
            "restored",
            restored ~= model,
            restored == list[2] or restored.MyPart.ClassName,
            restored.MyPart.Anchored,
            restored.MyPart.Size == Vector3.new(4, 1, 4),
            restored.MyPart.Color == Color3.fromRGB(255, 128, 0),
            restored.MyPart:GetAttribute("Rank"),
            restored.MyPart.Inner.Name
        )
        print("separate", restored.MyPart ~= part, #restored:GetChildren(), #part:GetChildren())

        local empty = service:SerializeInstancesAsync({})
        local none = service:DeserializeInstancesAsync(empty)
        print("empty", typeof(empty), buffer.len(empty) > 0, #none)
        "##,
    );
    assert_eq!(
        out,
        [
            "buffer buffer true 1",
            "list table 2 Pack Model Loose true true",
            "restored true Part true true true 5 Inner",
            "separate true 1 1",
            "empty buffer true 0",
        ]
    );
}

#[test]
fn serialization_service_validates_arguments_buffers_and_classes() {
    let rt = command_bar();
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local part = Instance.new("Part")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("missing list", function() return service:SerializeInstancesAsync() end)
        report("number list", function() return service:SerializeInstancesAsync(5) end)
        report("table item", function() return service:SerializeInstancesAsync({ {} }) end)
        report("service root", function() return service:SerializeInstancesAsync({ workspace }) end)
        report("missing buffer", function() return service:DeserializeInstancesAsync() end)
        report("number buffer", function() return service:DeserializeInstancesAsync(5) end)
        report("string buffer", function() return service:DeserializeInstancesAsync("x") end)
        report("empty buffer", function() return service:DeserializeInstancesAsync(buffer.create(0)) end)
        report("garbage buffer", function() return service:DeserializeInstancesAsync(buffer.fromstring("not a model")) end)
        local good = service:SerializeInstancesAsync({ part })
        local truncated = buffer.create(buffer.len(good) - 1)
        buffer.copy(truncated, 0, good, 0, buffer.len(truncated))
        local ok, err = pcall(function() return service:DeserializeInstancesAsync(truncated) end)
        print("truncated", ok, type(err), #tostring(err) > 0)
        "##,
    );
    assert_eq!(
        out,
        [
            "missing list false invalid argument #1 to 'SerializeInstancesAsync' (table expected, got nil)",
            "number list false invalid argument #1 to 'SerializeInstancesAsync' (table expected, got number)",
            "table item false Unable to cast value to Object",
            "service root false SerializationService: cannot serialize non-creatable class \"Workspace\"",
            "missing buffer false Argument 1 missing or nil",
            "number buffer false invalid argument #1 to 'DeserializeInstancesAsync' (buffer expected, got number)",
            "string buffer false invalid argument #1 to 'DeserializeInstancesAsync' (buffer expected, got string)",
            "empty buffer false SerializationService: buffer is empty",
            "garbage buffer false SerializationService: not a Roblox place or model file",
            "truncated false string true",
        ]
    );
}

#[test]
fn deserialize_rejects_non_creatable_classes_in_a_buffer() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    dom.create_by_name("Part").unwrap();
    let weak = rook_formats::from_dom(&dom, &[workspace]);
    let bytes = rook_formats::save(&weak, Format::Binary).unwrap();

    let rt = command_bar();
    let buffer = rt.lua().create_buffer(&bytes).unwrap();
    rt.lua()
        .globals()
        .set("serialization_workspace", mlua::Value::Buffer(buffer))
        .unwrap();
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local ok, err = pcall(function()
            return service:DeserializeInstancesAsync(serialization_workspace)
        end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false SerializationService: cannot deserialize non-creatable class \"Workspace\""]
    );
}

#[test]
fn serialization_service_works_in_a_client_command_bar() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local part = Instance.new("Part")
        part.Name = "ClientPart"
        local restored = service:DeserializeInstancesAsync(service:SerializeInstancesAsync({ part }))
        print(#restored, restored[1].Name, restored[1].Parent == nil)
        "##,
    );
    assert_eq!(out, ["1 ClientPart true"]);
}
