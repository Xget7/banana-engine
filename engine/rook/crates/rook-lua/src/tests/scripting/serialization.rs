use mlua::{MultiValue, Value as LuaValue};
use rook_dom::Dom;
use rook_formats::Format;

use crate::Runtime;
use crate::api::methods;
use crate::runtime::ctx::Outcome;
use crate::runtime::ctx::args::Args;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use crate::types::LCFrame;

mod values;

fn command_bar() -> Runtime {
    Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn command_bar_script(rt: &Runtime, source: &str) -> Vec<String> {
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.take_log().into_iter().map(|e| e.message).collect()
}

fn call_value_method(
    rt: &Runtime,
    name: &'static str,
    args: Vec<LuaValue>,
) -> Result<LuaValue, String> {
    let method = methods::native("SerializationService", name)
        .unwrap_or_else(|| panic!("SerializationService:{name} is not registered"));
    let service = rt
        .world_mut()
        .dom
        .get_service("SerializationService")
        .unwrap();
    let args = Args::new(MultiValue::from_vec(args), name);
    match method(rt.lua(), service, &args) {
        Ok(Outcome::Return(mut results)) => match results.len() {
            0 => Ok(LuaValue::Nil),
            1 => Ok(results.pop_front().unwrap()),
            count => Err(format!("expected one return value, got {count}")),
        },
        Ok(_) => Err("unexpected non-return outcome".into()),
        Err(error) => Err(error.0),
    }
}

fn encode_value(rt: &Runtime, value: LuaValue) -> Result<Vec<u8>, String> {
    match call_value_method(rt, "SerializeValue", vec![value])? {
        LuaValue::Buffer(buffer) => Ok(buffer.to_vec()),
        _ => Err("SerializeValue did not return a buffer".into()),
    }
}

fn decode_bytes(rt: &Runtime, bytes: &[u8]) -> Result<LuaValue, String> {
    let buffer = rt.lua().create_buffer(bytes).unwrap();
    call_value_method(rt, "DeserializeValue", vec![LuaValue::Buffer(buffer)])
}

fn eval_value(rt: &Runtime, source: &str) -> LuaValue {
    rt.lua().load(source).eval::<LuaValue>().unwrap()
}

fn from_hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn serialization_service_exposes_binary_values_to_game_scripts() {
    expect(
        r##"
        local s = game:GetService("SerializationService")
        local b = s:SerializeValue({42}, Enum.SerializationFormat.Binary)
        local t = s:DeserializeValue(b)
        print(typeof(b), buffer.len(b), t[1])
        "##,
        0,
        &["buffer 14 42"],
    );
}

#[test]
fn serialization_service_requires_plugin_or_open_cloud_for_instance_methods() {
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
        "##,
        0,
        &[
            "serialize false The current thread cannot call 'SerializeInstancesAsync' (lacking capability PluginOrOpenCloud)",
            "deserialize false The current thread cannot call 'DeserializeInstancesAsync' (lacking capability PluginOrOpenCloud)",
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
fn serialization_service_keeps_invalid_text_bytes_until_the_text_changes() {
    let rt = command_bar();
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local value = Instance.new("StringValue")
        value.Value = "q~z"
        local data = service:SerializeInstancesAsync({ value })
        buffer.writeu8(data, string.find(buffer.tostring(data), "q~z", 1, true), 255)

        local loaded = service:DeserializeInstancesAsync(data)[1]
        local copy = loaded:Clone()
        local function holds(instance, text)
            local saved = buffer.tostring(service:SerializeInstancesAsync({ instance }))
            return string.find(saved, text, 1, true) ~= nil
        end
        print("kept", loaded.Value == "q\u{FFFD}z", holds(loaded, "q\255z"), holds(copy, "q\255z"))
        copy.Value = "new"
        print("changed", holds(copy, "new"), holds(copy, "q\255z"), holds(loaded, "q\255z"))
        "##,
    );
    assert_eq!(out, ["kept true true true", "changed true false true"]);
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
            "missing list false Argument 1 missing or nil",
            "number list false Expected table argument, got number",
            "table item false Unable to cast value to Object",
            "service root false SerializationService: cannot serialize non-creatable class \"Workspace\"",
            "missing buffer false Argument 1 missing or nil",
            "number buffer false Argument 1 missing or nil",
            "string buffer false Argument 1 missing or nil",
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

#[test]
fn serialization_value_matches_studio_byte_pins() {
    let rt = command_bar();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Boolean(false)).unwrap()),
        "0300"
    );
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Boolean(true)).unwrap()),
        "0301"
    );
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Number(0.0)).unwrap()),
        "060000000000000000"
    );
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Number(-7.0)).unwrap()),
        "060000000000001cc0"
    );
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Number(1.25)).unwrap()),
        "06000000000000f43f"
    );
    let empty = rt.lua().create_string("").unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::String(empty)).unwrap()),
        "0200000000"
    );
    let bytes = rt.lua().create_string(&b"A\0B"[..]).unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::String(bytes)).unwrap()),
        "0203000000410042"
    );
    let vector = eval_value(&rt, "return Vector3.new(1, 2, 3)");
    assert_eq!(
        hex(&encode_value(&rt, vector).unwrap()),
        "110000803f0000004000004040"
    );
    let list = rt.lua().create_table().unwrap();
    list.raw_set(1, 42.0).unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Table(list)).unwrap()),
        "0701000000060000000000004540"
    );
    let dictionary = rt.lua().create_table().unwrap();
    dictionary.raw_set("a", true).unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Table(dictionary)).unwrap()),
        "080100000001000000610301"
    );
    let mixed = rt.lua().create_table().unwrap();
    mixed.raw_set(1, 42.0).unwrap();
    mixed.raw_set("a", true).unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Table(mixed)).unwrap()),
        "0701000000060000000000004540"
    );

    assert_eq!(
        decode_bytes(&rt, &from_hex("0300")).unwrap(),
        LuaValue::Boolean(false)
    );
    assert_eq!(
        decode_bytes(&rt, &from_hex("0301")).unwrap(),
        LuaValue::Boolean(true)
    );
    assert_eq!(
        decode_bytes(&rt, &from_hex("060000000000000000")).unwrap(),
        LuaValue::Number(0.0)
    );
    assert_eq!(
        decode_bytes(&rt, &from_hex("060000000000001cc0")).unwrap(),
        LuaValue::Number(-7.0)
    );
    let LuaValue::String(decoded_string) =
        decode_bytes(&rt, &from_hex("0203000000410042")).unwrap()
    else {
        panic!("expected string");
    };
    assert_eq!(&*decoded_string.as_bytes(), b"A\0B");
    let vector = decode_bytes(&rt, &from_hex("110000803f0000004000004040")).unwrap();
    let LuaValue::Vector(vector) = vector else {
        panic!("expected Vector3");
    };
    assert_eq!((vector.x(), vector.y(), vector.z()), (1.0, 2.0, 3.0));
    let LuaValue::Table(list) =
        decode_bytes(&rt, &from_hex("0701000000060000000000004540")).unwrap()
    else {
        panic!("expected array");
    };
    assert_eq!(list.raw_get::<f64>(1).unwrap(), 42.0);
    let LuaValue::Table(dictionary) =
        decode_bytes(&rt, &from_hex("080100000001000000610301")).unwrap()
    else {
        panic!("expected dictionary");
    };
    assert!(dictionary.raw_get::<bool>("a").unwrap());
}

#[test]
fn serialization_value_round_trips_nested_tables_without_aliasing() {
    let rt = command_bar();
    let original = eval_value(
        &rt,
        r#"
        local shared = { value = 7 }
        return {
            name = "kit",
            flag = true,
            count = 1.5,
            vec = Vector3.new(-1, 0.5, 3),
            nested = { 1, { 2, { 3 } } },
            first = shared,
            second = shared,
        }
        "#,
    );
    let LuaValue::Table(original_table) = &original else {
        panic!("expected original table");
    };
    let bytes = encode_value(&rt, original.clone()).unwrap();
    let decoded = decode_bytes(&rt, &bytes).unwrap();
    let LuaValue::Table(decoded_table) = &decoded else {
        panic!("expected decoded table");
    };
    assert_ne!(
        decoded_table.to_pointer() as usize,
        original_table.to_pointer() as usize
    );
    assert_eq!(decoded_table.raw_get::<String>("name").unwrap(), "kit");
    assert!(decoded_table.raw_get::<bool>("flag").unwrap());
    assert_eq!(decoded_table.raw_get::<f64>("count").unwrap(), 1.5);
    let LuaValue::Vector(vector) = decoded_table.raw_get::<LuaValue>("vec").unwrap() else {
        panic!("expected Vector3");
    };
    assert_eq!((vector.x(), vector.y(), vector.z()), (-1.0, 0.5, 3.0));
    let LuaValue::Table(nested) = decoded_table.raw_get::<LuaValue>("nested").unwrap() else {
        panic!("expected nested table");
    };
    assert_eq!(nested.raw_get::<f64>(1).unwrap(), 1.0);
    let LuaValue::Table(inner) = nested.raw_get::<LuaValue>(2).unwrap() else {
        panic!("expected inner table");
    };
    let LuaValue::Table(deepest) = inner.raw_get::<LuaValue>(2).unwrap() else {
        panic!("expected deepest table");
    };
    assert_eq!(deepest.raw_get::<f64>(1).unwrap(), 3.0);

    let LuaValue::Table(first) = decoded_table.raw_get::<LuaValue>("first").unwrap() else {
        panic!("expected first table");
    };
    let LuaValue::Table(second) = decoded_table.raw_get::<LuaValue>("second").unwrap() else {
        panic!("expected second table");
    };
    assert_ne!(first.to_pointer() as usize, second.to_pointer() as usize);
    assert_eq!(first.raw_get::<f64>("value").unwrap(), 7.0);
    first.raw_set("value", 99.0).unwrap();
    let LuaValue::Table(original_shared) = original_table.raw_get::<LuaValue>("first").unwrap()
    else {
        panic!("expected original shared table");
    };
    assert_eq!(original_shared.raw_get::<f64>("value").unwrap(), 7.0);

    let second_decode = decode_bytes(&rt, &bytes).unwrap();
    let LuaValue::Table(second_table) = second_decode else {
        panic!("expected second decode");
    };
    assert_ne!(
        second_table.to_pointer() as usize,
        decoded_table.to_pointer() as usize
    );
}

#[test]
fn serialization_value_table_rules_and_metatables() {
    let rt = command_bar();
    let empty = rt.lua().create_table().unwrap();
    assert_eq!(
        hex(&encode_value(&rt, LuaValue::Table(empty)).unwrap()),
        "0700000000"
    );

    let sparse = rt.lua().create_table().unwrap();
    sparse.raw_set(1, 1.0).unwrap();
    sparse.raw_set(3, 3.0).unwrap();
    let bytes = encode_value(&rt, LuaValue::Table(sparse)).unwrap();
    let LuaValue::Table(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected array");
    };
    assert_eq!(decoded.raw_len(), 1);
    assert_eq!(decoded.raw_get::<f64>(1).unwrap(), 1.0);
    assert!(decoded.raw_get::<LuaValue>(2).unwrap().is_nil());
    assert!(decoded.raw_get::<LuaValue>(3).unwrap().is_nil());

    let numeric_key = rt.lua().create_table().unwrap();
    numeric_key.raw_set(LuaValue::Number(2.0), 5.0).unwrap();
    let bytes = encode_value(&rt, LuaValue::Table(numeric_key)).unwrap();
    assert_eq!(hex(&bytes), "08010000000100000032060000000000001440");
    let LuaValue::Table(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected dictionary");
    };
    assert_eq!(decoded.raw_get::<f64>("2").unwrap(), 5.0);

    let boolean_key = rt.lua().create_table().unwrap();
    boolean_key.raw_set(LuaValue::Boolean(true), false).unwrap();
    assert!(encode_value(&rt, LuaValue::Table(boolean_key)).is_err());
    let gap = eval_value(&rt, "return {1, nil, 3}");
    let bytes = encode_value(&rt, gap).unwrap();
    assert_eq!(
        hex(&bytes),
        "070300000006000000000000f03f01060000000000000840"
    );
    let LuaValue::Table(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected array");
    };
    assert!(decoded.raw_get::<LuaValue>(2).unwrap().is_nil());
    assert_eq!(decoded.raw_get::<f64>(3).unwrap(), 3.0);

    let with_metatable = eval_value(
        &rt,
        "local t = setmetatable({ a = 1 }, { __index = { b = 2 } }); return t",
    );
    let bytes = encode_value(&rt, with_metatable).unwrap();
    let LuaValue::Table(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected dictionary");
    };
    assert_eq!(decoded.raw_get::<f64>("a").unwrap(), 1.0);
    assert!(decoded.raw_get::<LuaValue>("b").unwrap().is_nil());
    assert!(decoded.metatable().is_none());
}

#[test]
fn serialization_value_rejects_cycles() {
    let rt = command_bar();
    let self_cycle = rt.lua().create_table().unwrap();
    self_cycle.raw_set("self", self_cycle.clone()).unwrap();
    let error = encode_value(&rt, LuaValue::Table(self_cycle)).unwrap_err();
    assert!(error.contains("cyclic"), "{error}");

    let first = rt.lua().create_table().unwrap();
    let second = rt.lua().create_table().unwrap();
    first.raw_set("second", second.clone()).unwrap();
    second.raw_set("first", first.clone()).unwrap();
    let error = encode_value(&rt, LuaValue::Table(first)).unwrap_err();
    assert!(error.contains("cyclic"), "{error}");
}

#[test]
fn serialization_value_format_defaults_and_binary_only() {
    let rt = command_bar();
    let binary = eval_value(&rt, "return Enum.SerializationFormat.Binary");
    let json = eval_value(&rt, "return Enum.SerializationFormat.Json");
    let luau = eval_value(&rt, "return Enum.SerializationFormat.Luau");
    let default = encode_value(&rt, LuaValue::Boolean(true)).unwrap();
    let explicit = call_value_method(
        &rt,
        "SerializeValue",
        vec![LuaValue::Boolean(true), binary.clone()],
    )
    .unwrap();
    let LuaValue::Buffer(explicit) = explicit else {
        panic!("expected buffer");
    };
    assert_eq!(explicit.to_vec(), default);
    for (format, name) in [(json.clone(), "Json"), (luau, "Luau")] {
        let error = call_value_method(&rt, "SerializeValue", vec![LuaValue::Boolean(true), format])
            .unwrap_err();
        assert_eq!(
            error,
            format!(
                "SerializationService:SerializeValue: SerializationFormat.{name} is not yet implemented"
            )
        );
    }
    let buffer = rt.lua().create_buffer(&default).unwrap();
    let decoded = call_value_method(
        &rt,
        "DeserializeValue",
        vec![LuaValue::Buffer(buffer.clone()), binary],
    )
    .unwrap();
    assert_eq!(decoded, LuaValue::Boolean(true));
    let error = call_value_method(
        &rt,
        "DeserializeValue",
        vec![LuaValue::Buffer(buffer), json],
    )
    .unwrap_err();
    assert_eq!(
        error,
        "SerializationService:DeserializeValue: SerializationFormat.Json is not yet implemented"
    );

    let error = call_value_method(
        &rt,
        "SerializeValue",
        vec![LuaValue::Boolean(true), LuaValue::Boolean(true)],
    )
    .unwrap_err();
    assert!(error.contains("SerializationFormat"), "{error}");
    assert_eq!(
        call_value_method(&rt, "DeserializeValue", vec![]).unwrap_err(),
        "Argument 1 missing or nil"
    );
    assert_eq!(
        call_value_method(&rt, "DeserializeValue", vec![LuaValue::Number(1.0)]).unwrap_err(),
        "Unable to cast double to buffer"
    );
}

#[test]
fn serialization_value_decoder_rejects_malformed_and_truncated_buffers() {
    let rt = command_bar();
    for (label, encoded) in [
        ("truncated bool", "03"),
        ("invalid bool", "0302"),
        ("truncated number", "0600000000"),
        ("truncated string", "020300000041"),
        ("huge string", "02ffffffff"),
        ("truncated vector", "110000803f00000040000040"),
        ("truncated array", "0701000000"),
        ("array count mismatch", "0702000000060000000000004540"),
        ("huge array", "07ffffffff"),
        ("truncated dictionary", "08010000000100000061"),
        ("truncated key", "08010000000400000061"),
        ("huge dictionary", "08ffffffff"),
        ("unknown tag zero", "00"),
        ("unknown tag ff", "ff"),
        ("trailing byte", "030000"),
    ] {
        let result = decode_bytes(&rt, &from_hex(encoded));
        assert!(result.is_err(), "{label} was accepted");
    }
    let error = decode_bytes(&rt, &[]).unwrap_err();
    assert_eq!(error, "Unexpected end of file while reading bytes");

    let mut nested = from_hex("0301");
    for _ in 0..100 {
        let mut next = vec![0x07, 1, 0, 0, 0];
        next.extend_from_slice(&nested);
        nested = next;
    }
    assert!(decode_bytes(&rt, &nested).is_ok());
    let mut too_deep = vec![0x07, 1, 0, 0, 0];
    too_deep.extend_from_slice(&nested);
    let error = decode_bytes(&rt, &too_deep).unwrap_err();
    assert_eq!(error, "VariantSerializer nesting exceeds the maximum depth");

    let mut value = LuaValue::Boolean(true);
    for _ in 0..100 {
        let table = rt.lua().create_table().unwrap();
        table.raw_set(1, value).unwrap();
        value = LuaValue::Table(table);
    }
    let bytes = encode_value(&rt, value.clone()).unwrap();
    assert!(decode_bytes(&rt, &bytes).is_ok());
    let outer = rt.lua().create_table().unwrap();
    outer.raw_set(1, value).unwrap();
    let error = encode_value(&rt, LuaValue::Table(outer)).unwrap_err();
    assert_eq!(
        error,
        "SerializationService:SerializeValue: value has tables nested deeper than the maximum of 100"
    );
}

#[test]
fn serialization_value_enforces_variable_and_entry_limits() {
    let rt = command_bar();
    let max_string = vec![b'x'; 4 * 1024 * 1024];
    let string = rt.lua().create_string(&max_string).unwrap();
    let bytes = encode_value(&rt, LuaValue::String(string)).unwrap();
    assert_eq!(bytes.len(), 5 + max_string.len());
    let LuaValue::String(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected string");
    };
    assert_eq!(decoded.as_bytes().len(), max_string.len());
    drop(decoded);

    let too_long = rt
        .lua()
        .create_string(vec![b'x'; 4 * 1024 * 1024 + 1])
        .unwrap();
    let error = encode_value(&rt, LuaValue::String(too_long)).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );
    let mut crafted = vec![0x02];
    crafted.extend_from_slice(&(4 * 1024 * 1024u32 + 1).to_le_bytes());
    let error = decode_bytes(&rt, &crafted).unwrap_err();
    assert_eq!(error, "VariantSerializer length exceeds remaining data");

    let table = rt.lua().create_table().unwrap();
    for index in 1..=250_000usize {
        table.raw_set(index, false).unwrap();
    }
    let bytes = encode_value(&rt, LuaValue::Table(table.clone())).unwrap();
    let LuaValue::Table(decoded) = decode_bytes(&rt, &bytes).unwrap() else {
        panic!("expected array");
    };
    assert_eq!(decoded.raw_len(), 250_000);
    drop(decoded);
    table.raw_set(250_001usize, false).unwrap();
    let error = encode_value(&rt, LuaValue::Table(table)).unwrap_err();
    assert!(error.contains("table entries"), "{error}");
    let mut over_limit = vec![0x07];
    over_limit.extend_from_slice(&250_001u32.to_le_bytes());
    let error = decode_bytes(&rt, &over_limit).unwrap_err();
    assert_eq!(error, "VariantSerializer length exceeds remaining data");
}

#[test]
fn serialization_value_buffer_matches_studio_byte_pin_and_round_trips() {
    let rt = command_bar();
    let source = rt.lua().create_buffer(&b"A\0B"[..]).unwrap();
    let encoded = encode_value(&rt, LuaValue::Buffer(source.clone())).unwrap();
    assert_eq!(hex(&encoded), "2803000000410042");

    let first = decode_bytes(&rt, &encoded).unwrap();
    let LuaValue::Buffer(first) = &first else {
        panic!("expected buffer");
    };
    assert_eq!(first.to_vec(), b"A\0B");
    assert_ne!(first, &source);

    let empty = rt.lua().create_buffer(&[][..]).unwrap();
    let encoded_empty = encode_value(&rt, LuaValue::Buffer(empty)).unwrap();
    assert_eq!(hex(&encoded_empty), "2800000000");
    let LuaValue::Buffer(decoded_empty) = decode_bytes(&rt, &encoded_empty).unwrap() else {
        panic!("expected buffer");
    };
    assert!(decoded_empty.is_empty());

    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local source = buffer.fromstring(string.char(65, 0, 66))
        local encoded = service:SerializeValue(source)
        local raw = ""
        for index = 0, buffer.len(encoded) - 1 do
            raw = raw .. string.format("%02x", buffer.readu8(encoded, index))
        end
        local decoded = service:DeserializeValue(encoded)
        print("pin", typeof(encoded), buffer.len(encoded), raw)
        print(
            "roundtrip",
            typeof(decoded),
            buffer.len(decoded),
            buffer.readu8(decoded, 0),
            buffer.readu8(decoded, 1),
            buffer.readu8(decoded, 2),
            decoded ~= source,
            buffer.tostring(decoded) == buffer.tostring(source)
        )
        "##,
    );
    assert_eq!(
        out,
        [
            "pin buffer 8 2803000000410042",
            "roundtrip buffer 3 65 0 66 true true",
        ]
    );
}

#[test]
fn serialization_value_buffer_enforces_variable_limit_before_allocating() {
    let rt = command_bar();
    let max = vec![0x5au8; 4 * 1024 * 1024];
    let source = rt.lua().create_buffer(&max[..]).unwrap();
    let encoded = encode_value(&rt, LuaValue::Buffer(source)).unwrap();
    assert_eq!(encoded.len(), 5 + max.len());
    assert_eq!(&encoded[..5], &[0x28, 0x00, 0x00, 0x40, 0x00]);
    let LuaValue::Buffer(decoded) = decode_bytes(&rt, &encoded).unwrap() else {
        panic!("expected buffer");
    };
    assert_eq!(decoded.len(), max.len());
    assert_eq!(decoded.read_bytes::<1>(0), [0x5a]);
    assert_eq!(decoded.read_bytes::<1>(max.len() - 1), [0x5a]);
    drop(decoded);

    let too_long = rt
        .lua()
        .create_buffer(vec![0u8; 4 * 1024 * 1024 + 1])
        .unwrap();
    let error = encode_value(&rt, LuaValue::Buffer(too_long)).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );

    let mut over_limit = vec![0x28];
    over_limit.extend_from_slice(&(4 * 1024 * 1024u32 + 1).to_le_bytes());
    let error = decode_bytes(&rt, &over_limit).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );

    let mut huge = vec![0x28];
    huge.extend_from_slice(&u32::MAX.to_le_bytes());
    let error = decode_bytes(&rt, &huge).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );
}

#[test]
fn serialization_value_buffer_decoder_rejects_malformed_buffers() {
    let rt = command_bar();
    for (label, encoded) in [
        ("missing length", "28"),
        ("truncated length", "28030000"),
        ("missing payload", "2803000000"),
        ("truncated payload", "280300000041"),
        ("declared length past end", "280200000041"),
        ("trailing byte", "2803000000410042ff"),
        ("trailing byte after empty", "280000000000"),
    ] {
        let result = decode_bytes(&rt, &from_hex(encoded));
        assert!(result.is_err(), "{label} was accepted");
    }
    let error = decode_bytes(&rt, &from_hex("280300000041")).unwrap_err();
    assert_eq!(error, "Unexpected end of file while reading bytes");
}

#[test]
fn serialization_value_buffer_copies_bytes_without_aliasing() {
    let rt = command_bar();
    let source = rt.lua().create_buffer(&b"A\0B"[..]).unwrap();
    let encoded = encode_value(&rt, LuaValue::Buffer(source.clone())).unwrap();
    source.write_bytes(0, b"ZZZ");
    assert_eq!(source.to_vec().as_slice(), b"ZZZ");

    let first = decode_bytes(&rt, &encoded).unwrap();
    let second = decode_bytes(&rt, &encoded).unwrap();
    let (LuaValue::Buffer(first), LuaValue::Buffer(second)) = (&first, &second) else {
        panic!("expected buffers");
    };
    assert_ne!(first, second);
    assert_ne!(first, &source);
    assert_eq!(first.to_vec().as_slice(), b"A\0B");
    assert_eq!(second.to_vec().as_slice(), b"A\0B");
    first.write_bytes(1, b"Y");
    assert_eq!(first.to_vec().as_slice(), b"AYB");
    assert_eq!(second.to_vec().as_slice(), b"A\0B");
    assert_eq!(
        encoded.as_slice(),
        &[0x28, 0x03, 0x00, 0x00, 0x00, 0x41, 0x00, 0x42]
    );

    let packed = rt.lua().create_buffer(&encoded).unwrap();
    let decoded = call_value_method(
        &rt,
        "DeserializeValue",
        vec![LuaValue::Buffer(packed.clone())],
    )
    .unwrap();
    let LuaValue::Buffer(decoded) = decoded else {
        panic!("expected buffer");
    };
    decoded.write_bytes(0, b"Q");
    assert_eq!(decoded.to_vec().as_slice(), b"Q\0B");
    assert_eq!(packed.to_vec(), encoded);
}

#[test]
fn serialization_value_matches_measured_datatype_byte_pins() {
    let rt = command_bar();
    for (expression, pin) in [
        ("return Vector2.new(1, -2)", "100000803f000000c0"),
        ("return Color3.new(1, 0.5, 0)", "0f0000803f0000003f00000000"),
        ("return UDim.new(0.25, -20)", "090000803eecffffff"),
        (
            "return UDim2.new(0.25, -20, 0.5, 42)",
            "0a0000803eecffffff0000003f2a000000",
        ),
        (
            "return Rect.new(1, 2, 3, 4)",
            "1c0000803f000000400000404000008040",
        ),
        ("return NumberRange.new(1, 2)", "1b0000803f00000040"),
        ("return CFrame.new(1, 2, 3)", "140000803f000000400000404002"),
        ("return CFrame.identity", "1400000000000000000000000002"),
        (
            "return CFrame.new(1.5, 2.25, -0.25)",
            "140000c03f00001040000080be02",
        ),
        ("return BrickColor.new('Bright red')", "0e15000000"),
        (
            "return Enum.Material.Plastic",
            "15080000004d6174657269616c00010000",
        ),
        (
            "return Ray.new(Vector3.zero, Vector3.xAxis)",
            "0b0000000000000000000000000000803f0000000000000000",
        ),
        (
            "return CFrame.new(-1, 4, 0) * CFrame.fromMatrix(Vector3.zero, Vector3.zAxis, Vector3.yAxis)",
            "14000080bf00008040000000000e",
        ),
        (
            "return CFrame.new(1, 2, -4, 0.6, -0.8, 0, 0.8, 0.6, 0, 0, 0, 1)",
            "140000803f00000040000080c0009a99193fcdcc4cbf00000000cdcc4c3f9a99193f0000000000000000000000000000803f",
        ),
        ("return buffer.create(0)", "2800000000"),
        (
            "return Enum.NormalId.Back",
            "15080000004e6f726d616c496402000000",
        ),
        ("return Vector2.new(-4.5, 0.125)", "10000090c00000003e"),
        (
            "return Color3.new(0.125, 0.25, 0.75)",
            "0f0000003e0000803e0000403f",
        ),
        ("return NumberRange.new(-4.5, 8)", "1b000090c000000041"),
        (
            "return Ray.new(Vector3.new(2, 4, 6), Vector3.new(-1, 0, 2))",
            "0b00000040000080400000c040000080bf0000000000000040",
        ),
    ] {
        let value = eval_value(&rt, expression);
        let bytes = encode_value(&rt, value).unwrap();
        assert_eq!(hex(&bytes), pin, "{expression}");
        let decoded = decode_bytes(&rt, &from_hex(pin)).unwrap();
        let bytes = encode_value(&rt, decoded).unwrap();
        assert_eq!(hex(&bytes), pin, "{expression} decoded");
    }
}

#[test]
fn serialization_value_round_trips_measured_datatypes() {
    let rt = command_bar();
    let out = command_bar_script(
        &rt,
        r##"
        local service = game:GetService("SerializationService")
        local cases = {
            { "Vector2", Vector2.new(1, -2) },
            { "Color3", Color3.new(1, 0.5, 0) },
            { "UDim", UDim.new(0.25, -20) },
            { "UDim2", UDim2.new(0.25, -20, 0.5, 42) },
            { "Rect", Rect.new(1, 2, 3, 4) },
            { "NumberRange", NumberRange.new(1, 2) },
            { "CFrame", CFrame.new(-1, 4, 0) * CFrame.fromMatrix(Vector3.zero, Vector3.zAxis, Vector3.yAxis) },
            { "CFrameFree", CFrame.new(1, 2, -4, 0.6, -0.8, 0, 0.8, 0.6, 0, 0, 0, 1) },
            { "BrickColor", BrickColor.new("Bright red") },
            { "EnumItem", Enum.Material.Plastic },
            { "Ray", Ray.new(Vector3.new(2, 4, 6), Vector3.new(-1, 0, 2)) },
        }
        for _, case in ipairs(cases) do
            local name, value = case[1], case[2]
            local encoded = service:SerializeValue(value)
            local decoded = service:DeserializeValue(encoded)
            print(name, typeof(decoded), decoded == value, buffer.len(encoded))
        end
        "##,
    );
    assert_eq!(
        out,
        [
            "Vector2 Vector2 true 9",
            "Color3 Color3 true 13",
            "UDim UDim true 9",
            "UDim2 UDim2 true 17",
            "Rect Rect true 17",
            "NumberRange NumberRange true 9",
            "CFrame CFrame true 14",
            "CFrameFree CFrame true 50",
            "BrickColor BrickColor true 5",
            "EnumItem EnumItem true 17",
            "Ray Ray true 25",
        ]
    );
}

#[test]
fn serialization_value_cframe_round_trips_all_basic_rotation_ids() {
    let rt = command_bar();
    let valid = [
        0x02, 0x03, 0x05, 0x06, 0x07, 0x09, 0x0a, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x14, 0x15, 0x17,
        0x18, 0x19, 0x1b, 0x1c, 0x1e, 0x1f, 0x20, 0x22, 0x23,
    ];
    for rotation_id in valid {
        let pin = format!("14000000c0000000000000e040{rotation_id:02x}");
        let decoded = decode_bytes(&rt, &from_hex(&pin)).unwrap();
        let LuaValue::UserData(userdata) = &decoded else {
            panic!("expected CFrame userdata");
        };
        let frame = userdata.borrow::<LCFrame>().unwrap().0;
        let expected = rook_types::CFrame::from(rbx_types::CFrame::new(
            rbx_types::Vector3::new(-2.0, 0.0, 7.0),
            rbx_types::Matrix3::from_basic_rotation_id(rotation_id).unwrap(),
        ));
        assert_eq!(frame, expected, "rotation id {rotation_id:02x}");
        let encoded = encode_value(&rt, decoded).unwrap();
        assert_eq!(hex(&encoded), pin, "rotation id {rotation_id:02x}");
    }
    for rotation_id in 1u8..=255 {
        if valid.contains(&rotation_id) {
            continue;
        }
        let pin = format!("14000000c0000000000000e040{rotation_id:02x}");
        let result = decode_bytes(&rt, &from_hex(&pin));
        assert!(
            result.is_err(),
            "rotation id {rotation_id:02x} was accepted"
        );
    }
}

#[test]
fn serialization_value_datatype_decoder_rejects_malformed_buffers() {
    let rt = command_bar();
    for (label, encoded) in [
        ("truncated vector2", "100000803f"),
        ("truncated color", "0f0000803f0000003f"),
        ("truncated udim", "090000803eecffff"),
        ("truncated udim2", "0a0000803eecffffff0000003f"),
        ("truncated rect", "1c0000803f0000004000004040000080"),
        ("truncated range", "1b0000803f000000"),
        ("truncated cframe position", "140000803f00000040000040"),
        ("missing cframe rotation", "140000803f0000004000004040"),
        (
            "truncated cframe matrix",
            "140000803f000000400000404000000000",
        ),
        ("invalid cframe rotation", "140000803f000000400000404001"),
        ("truncated brick color", "0e150000"),
        ("truncated enum length", "15080000"),
        ("truncated enum name", "15080000004d61746572"),
        ("invalid enum utf8", "1502000000fffe00000000"),
        ("huge enum length", "1501000040"),
        (
            "trailing after enum",
            "15080000004d6174657269616c00010000ff",
        ),
        ("trailing after vector2", "100000803f000000c000"),
    ] {
        let result = decode_bytes(&rt, &from_hex(encoded));
        assert!(result.is_err(), "{label} was accepted");
    }
    let error = decode_bytes(&rt, &from_hex("1501000040")).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );
}

#[test]
fn serialization_value_enum_name_shares_variable_limit() {
    let rt = command_bar();
    let max = rt.lua().create_string(vec![b'x'; 4 * 1024 * 1024]).unwrap();
    let item = eval_value(&rt, "return Enum.Material.Plastic");
    let table = rt.lua().create_table().unwrap();
    table.raw_set(1, LuaValue::String(max)).unwrap();
    table.raw_set(2, item).unwrap();
    let error = encode_value(&rt, LuaValue::Table(table)).unwrap_err();
    assert!(
        error.contains("bytes of strings, buffers and keys"),
        "{error}"
    );
}

#[test]
fn an_instance_attribute_survives_serialization() {
    let out = command_bar_script(
        &command_bar(),
        r#"
            local model = Instance.new("Model")
            local part = Instance.new("Part", model)
            part:SetAttribute("Owner", model)
            local service = game:GetService("SerializationService")
            local copy = service:DeserializeInstancesAsync(service:SerializeInstancesAsync({ model }))[1]
            print(copy ~= model, copy.Part:GetAttribute("Owner"):Get() == copy)
        "#,
    );
    assert_eq!(out, ["true true"]);
}

type Shape = (String, Option<(u64, Vec<[[f32; 3]; 3]>)>);

fn generated_shapes(rt: &Runtime) -> Vec<Shape> {
    let world = rt.world_mut();
    let workspace = world.dom.find_service("Workspace").unwrap();
    let mut shapes: Vec<_> = (world.dom.children(workspace).iter())
        .filter(|&&id| world.dom.class_name(id) == "MeshPart")
        .map(|&id| {
            let shape = (world.dom.content_property(id, "MeshContent"))
                .and_then(|uri| rook_dom::generated_content_id(&uri))
                .and_then(|key| {
                    let triangles = world.dom.generated_mesh(key)?.triangles();
                    Some((
                        key,
                        (triangles.iter())
                            .map(|t| t.positions.map(|p| p.to_array()))
                            .collect(),
                    ))
                });
            (world.dom.name(id).to_owned(), shape)
        })
        .collect();
    shapes.sort_by(|a, b| a.0.cmp(&b.0));
    shapes
}

#[test]
fn a_buffer_carries_the_generated_meshes_its_parts_draw() {
    let writer = command_bar();
    command_bar_script(
        &writer,
        r#"
        local block = Instance.new("Part")
        block.Size = Vector3.new(8, 4, 4)
        block.CFrame = CFrame.new(0, 5, 0)
        local geometry = game:GetService("GeometryService")
        local pieces = geometry:FragmentAsync(block, { Vector3.new(-2.5, 6, 0.5), Vector3.new(1.5, 4, -0.5) })
        local parts = { pieces[1].Instance, pieces[2].Instance, pieces[1].Instance:Clone(), Instance.new("MeshPart") }
        for index, part in parts do
            part.Name = "Part" .. index
            part.Parent = workspace
        end
        "#,
    );
    let made = generated_shapes(&writer);
    let key = |shapes: &[Shape], at: usize| shapes[at].1.as_ref().map(|shape| shape.0);
    assert!(key(&made, 0).is_some() && key(&made, 0) == key(&made, 2) && key(&made, 3).is_none());
    command_bar_script(
        &writer,
        r#"
        local parts = {}
        for index = 1, 4 do
            parts[index] = workspace["Part" .. index]
        end
        local data = game:GetService("SerializationService"):SerializeInstancesAsync(parts)
        for _, part in parts do
            part:Destroy()
        end
        _G.data = buffer.tostring(data)
        "#,
    );
    let data: mlua::LuaString = writer.lua().load("return _G.data").eval().unwrap();
    let data = data.as_bytes().to_vec();
    let mut released = (0..4).filter_map(|at| key(&made, at)).collect();
    writer
        .world_mut()
        .dom
        .release_generated_meshes(&mut released);

    for reader in [writer, command_bar()] {
        let buffer = reader.lua().create_buffer(&data).unwrap();
        reader.lua().globals().set("DATA", buffer).unwrap();
        let hits = command_bar_script(
            &reader,
            r#"
            local parts = game:GetService("SerializationService"):DeserializeInstancesAsync(DATA)
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            for _, part in parts do
                part.Anchored = true
                part.Parent = workspace
            end
            for _, part in parts do
                params.FilterDescendantsInstances = { part }
                local found = {}
                for x = -4, 4 do
                    local hit = workspace:Raycast(Vector3.new(x + 0.25, 30, 0.25), Vector3.new(0, -40, 0), params)
                    table.insert(found, if hit then string.format("%.2f", hit.Position.Y) else "-")
                end
                print(part.Name, table.concat(found, " "))
            end
            "#,
        );
        let read = generated_shapes(&reader);
        for at in 0..4 {
            assert_eq!(
                read[at].1.as_ref().map(|shape| &shape.1),
                made[at].1.as_ref().map(|shape| &shape.1),
                "{}",
                read[at].0
            );
        }
        assert_eq!(key(&read, 0), key(&read, 2));
        assert_ne!(key(&read, 0), key(&read, 1));
        assert_ne!(key(&read, 0), key(&made, 0));
        assert_eq!(hits[0].strip_prefix("Part1"), hits[2].strip_prefix("Part3"));
        assert!(
            hits[0].contains("7.00") && hits[1].contains("4.3"),
            "{hits:?}"
        );
    }
}

fn add_mesh_part(rt: &Runtime, vertices: usize, triangles: usize, mark: usize) {
    let positions: Vec<_> = (0..vertices)
        .map(|n| glam::Vec3::new(n as f32, mark as f32, 0.0))
        .collect();
    let mesh = rook_dom::EditableMesh::from_triangles(&positions, &vec![[0, 1, 2]; triangles]);
    let mut world = rt.world_mut();
    let key = world.dom.store_generated_mesh(mesh.unwrap());
    let part = world.dom.create_by_name("MeshPart").unwrap();
    let uri = format!("{}{key}", rook_dom::GENERATED_CONTENT_PREFIX);
    let content = rook_types::Value::Content(rook_types::Content::from_uri(uri));
    (world.dom.set_property_by_name(part, "MeshContent", content)).unwrap();
    let workspace = world.dom.get_service("Workspace").unwrap();
    world.dom.set_parent(part, Some(workspace)).unwrap();
}

#[test]
fn a_buffer_that_could_not_keep_every_generated_mesh_is_not_written() {
    const WRITE: &str = r#"
        local service = game:GetService("SerializationService")
        local parts = workspace:GetChildren()
        table.insert(parts, parts[1]:Clone())
        table.insert(parts, Instance.new("Part"))
        local ok, result = pcall(service.SerializeInstancesAsync, service, parts)
        if ok then
            local read = service:DeserializeInstancesAsync(result)
            print("written", #read == #parts)
        else
            print(result)
        end
    "#;
    const REFUSED: &str = "SerializationService: binary encode failed: \
        generated meshes hold more than 600000 vertices or 200000 triangles";
    for (vertices, triangles) in [(60_000, 0), (3, 20_000)] {
        let rt = command_bar();
        for mark in 0..10 {
            add_mesh_part(&rt, vertices, triangles, mark);
        }
        add_mesh_part(&rt, vertices, triangles, 0);
        assert_eq!(command_bar_script(&rt, WRITE), ["written true"]);
        add_mesh_part(&rt, 3, 1, 10);
        assert_eq!(command_bar_script(&rt, WRITE), [REFUSED]);
        let meshless = generated_shapes(&rt)
            .iter()
            .filter(|(_, shape)| shape.is_none())
            .count();
        assert_eq!(meshless, 0);
    }
}
