use super::*;

const PINS: &[(&str, &str)] = &[
    ("Vector2int16.new(-1, 300)", "12ffff2c01"),
    ("Vector3int16.new(1, -2, 300)", "130100feff2c01"),
    (
        "Region3.new(Vector3.new(-1, 0, 1), Vector3.new(3, 4, 7))",
        "1f000080bf000000000000803f00004040000080400000e040",
    ),
    (
        "Region3int16.new(Vector3int16.new(-1, 0, 1), Vector3int16.new(3, 4, 7))",
        "20ffff00000100030004000700",
    ),
    ("Axes.new()", "0d00000000"),
    ("Axes.new(Enum.Axis.X)", "0d01000000"),
    ("Axes.new(Enum.Axis.Y, Enum.Axis.Z)", "0d06000000"),
    ("Faces.new()", "0c00000000"),
    ("Faces.new(Enum.NormalId.Right)", "0c01000000"),
    ("Faces.new(Enum.NormalId.Top)", "0c02000000"),
    ("Faces.new(Enum.NormalId.Back)", "0c04000000"),
    ("Faces.new(Enum.NormalId.Left)", "0c08000000"),
    ("Faces.new(Enum.NormalId.Bottom)", "0c10000000"),
    ("Faces.new(Enum.NormalId.Front)", "0c20000000"),
    (
        "ColorSequenceKeypoint.new(0.5, Color3.new(1, 0.5, 0.25))",
        "1a000000000000003f0000803f0000003f0000803e",
    ),
    (
        "ColorSequence.new(Color3.new(1, 0, 0), Color3.new(0, 0, 1))",
        "190200000000000000000000000000803f0000000000000000000000000000803f00000000000000000000803f",
    ),
    (
        "ColorSequence.new({ ColorSequenceKeypoint.new(0, Color3.new(1, 0, 0)), ColorSequenceKeypoint.new(0.25, Color3.new(0, 1, 0)), ColorSequenceKeypoint.new(1, Color3.new(0, 0, 1)) })",
        "190300000000000000000000000000803f0000000000000000000000000000803e000000000000803f00000000000000000000803f00000000000000000000803f",
    ),
    (
        "NumberSequenceKeypoint.new(0.5, 2, 0.25)",
        "180000803e0000003f00000040",
    ),
    (
        "NumberSequence.new(1, 3)",
        "170200000000000000000000000000803f000000000000803f00004040",
    ),
    (
        "NumberSequence.new({ NumberSequenceKeypoint.new(0, 1, 0.5), NumberSequenceKeypoint.new(0.5, 2, 0), NumberSequenceKeypoint.new(1, 3, 1) })",
        "17030000000000003f000000000000803f000000000000003f000000400000803f0000803f00004040",
    ),
    (
        "Path2DControlPoint.new(UDim2.new(0.5, 1, 0.25, -2))",
        "230000003f010000000000803efeffffff0000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "Path2DControlPoint.new(UDim2.new(0, 1, 0, 2), UDim2.new(0, 3, 0, 4), UDim2.new(0, 5, 0, 6))",
        "23000000000100000000000000020000000000000003000000000000000400000000000000050000000000000006000000",
    ),
    (
        "Font.fromEnum(Enum.Font.GothamBold)",
        "21bc02002800000072627861737365743a2f2f666f6e74732f66616d696c6965732f476f7468616d53536d2e6a736f6e2400000072627861737365743a2f2f666f6e74732f4d6f6e747365727261742d426f6c642e747466",
    ),
    (
        "Font.new(\"rbxasset://fonts/families/Arial.json\", Enum.FontWeight.Light, Enum.FontStyle.Italic)",
        "212c01012400000072627861737365743a2f2f666f6e74732f66616d696c6965732f417269616c2e6a736f6e00000000",
    ),
    (
        "PhysicalProperties.new(0.75, 0.25, 0.5)",
        "1d010000403f0000803e0000003f0000803f0000803f0000803f",
    ),
    (
        "PhysicalProperties.new(0.75, 0.25, 0.5, 2, 3)",
        "1d010000403f0000803e0000003f00000040000040400000803f",
    ),
    (
        "PhysicalProperties.new(0.75, 0.25, 0.5, 2, 3, 0.125)",
        "1d010000403f0000803e0000003f00000040000040400000003e",
    ),
    (
        "PhysicalProperties.new(Enum.Material.Wood)",
        "1d013333b33e8fc2f53ecdcc4c3e0000803f0000803f0000803e",
    ),
    (
        "TweenInfo.new(0.5, Enum.EasingStyle.Back, Enum.EasingDirection.InOut, 3, true, 0.25)",
        "240000003f0000803e03000000020000000200000001",
    ),
    (
        "TweenInfo.new()",
        "240000803f0000000000000000030000000100000000",
    ),
    ("SecurityCapabilities.new()", "220000000000000000"),
    (
        "SecurityCapabilities.new(Enum.SecurityCapability.Basic, Enum.SecurityCapability.Audio)",
        "220000300000000000",
    ),
    ("vector.create(1, 2, 3)", "110000803f0000004000004040"),
    (
        "{ TweenInfo.new(1), Faces.new(Enum.NormalId.Top) }",
        "0702000000240000803f00000000000000000300000001000000000c02000000",
    ),
];

#[test]
fn values_encode_to_the_bytes_studio_wrote() {
    let rt = command_bar();
    for (expression, pin) in PINS {
        let value = eval_value(&rt, &format!("return {expression}"));
        let encoded = encode_value(&rt, value).unwrap();
        assert_eq!(hex(&encoded), *pin, "{expression}");
    }
}

#[test]
fn bytes_studio_wrote_read_back_equal_and_encode_the_same() {
    let rt = command_bar();
    for (expression, pin) in PINS {
        let decoded = decode_bytes(&rt, &from_hex(pin)).unwrap();
        let same = rt
            .lua()
            .load(format!(
                "local back = ... local value = {expression} \
                 return typeof(back) == typeof(value) and (back == value or type(value) == 'table')"
            ))
            .call::<bool>(decoded.clone())
            .unwrap();
        assert!(same, "{expression}");
        let encoded = encode_value(&rt, decoded).unwrap();
        assert_eq!(hex(&encoded), *pin, "{expression}");
    }
}

#[test]
fn cut_or_invalid_payloads_are_refused() {
    let rt = command_bar();
    for (expression, pin) in PINS {
        let bytes = from_hex(pin);
        for length in 0..bytes.len() {
            let refused = decode_bytes(&rt, &bytes[..length]).unwrap_err();
            assert!(
                [
                    "Unexpected end of file while reading bytes",
                    "VariantSerializer length exceeds remaining data",
                ]
                .contains(&refused.as_str()),
                "{expression} cut to {length} bytes: {refused}"
            );
        }
    }
    for (label, encoded) in [
        ("empty color sequence", "1900000000"),
        ("unknown font weight", "210100000000000000000000"),
        ("unknown font style", "21900102000000000000000000"),
        (
            "unknown easing style",
            "240000803f0000000000000000ffffffff0100000000",
        ),
        (
            "unknown easing direction",
            "240000803f000000000000000003000000ffffffff00",
        ),
        (
            "reverses past one",
            "240000803f0000000000000000030000000100000002",
        ),
        ("huge number sequence", "17ffffffff"),
        ("huge color sequence", "19ffffffff"),
    ] {
        assert!(
            decode_bytes(&rt, &from_hex(encoded)).is_err(),
            "{label} was accepted"
        );
    }
}

fn report(source: &str) -> Vec<String> {
    let rt = command_bar();
    command_bar_script(
        &rt,
        &format!(
            r#"
            local Serialization = game:GetService("SerializationService")
            local function bytes(data)
                local out = {{}}
                for i = 0, buffer.len(data) - 1 do
                    out[i + 1] = string.format("%02x", buffer.readu8(data, i))
                end
                return table.concat(out)
            end
            local function case(label, value)
                local ok, data = pcall(Serialization.SerializeValue, Serialization, value)
                print(label, if ok then bytes(data) else data)
            end
            local function try(label, ...)
                print(label, select(2, pcall(...)))
            end
            {source}
            "#
        ),
    )
}

#[test]
fn values_studio_cannot_write_raise_or_become_nil() {
    const REFUSED: &str =
        "SerializationService:SerializeValue: value contains a type that cannot be serialized";
    let lines = report(
        r#"
        case("nil", nil)
        case("function", function() end)
        case("instance", workspace)
        case("Content", Content.none)
        case("DateTime", DateTime.fromUnixTimestamp(0))
        case("RaycastParams", RaycastParams.new())
        case("OverlapParams", OverlapParams.new())
        case("Random", Random.new(1))
        case("PathWaypoint", PathWaypoint.new(Vector3.zero, Enum.PathWaypointAction.Walk))
        case("FloatCurveKey", FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Linear))
        case("signal", workspace.Changed)
        case("nested", { a = { function() end } })
        case("thread", coroutine.create(function() end))
        case("enum", Enum.Material)
        case("enums", Enum)
        case("RotationCurveKey", RotationCurveKey.new(0, CFrame.identity, Enum.KeyInterpolationMode.Linear))
        case("userdata", newproxy(true))
        local cycle = {}
        cycle.self = cycle
        case("cycle", cycle)
        "#,
    );
    let mut expected = vec!["nil Argument 1 missing or nil".to_owned()];
    for label in [
        "function",
        "instance",
        "Content",
        "DateTime",
        "RaycastParams",
        "OverlapParams",
        "Random",
        "PathWaypoint",
        "FloatCurveKey",
        "signal",
        "nested",
    ] {
        expected.push(format!("{label} {REFUSED}"));
    }
    for label in ["thread", "enum", "enums", "RotationCurveKey", "userdata"] {
        expected.push(format!("{label} 01"));
    }
    expected.push("cycle tables cannot be cyclic".to_owned());
    assert_eq!(lines, expected);
}

#[test]
fn a_value_written_as_nil_reads_back_as_nil() {
    let rt = command_bar();
    assert!(decode_bytes(&rt, &[1]).unwrap().is_nil());
    let encoded = encode_value(
        &rt,
        eval_value(&rt, "return { 1, Enum.Material, 3, a = Enum }"),
    )
    .unwrap();
    assert_eq!(
        hex(&encoded),
        "070300000006000000000000f03f01060000000000000840"
    );
    let LuaValue::Table(decoded) = decode_bytes(
        &rt,
        &encode_value(&rt, eval_value(&rt, "return { a = Enum, b = 2 }")).unwrap(),
    )
    .unwrap() else {
        panic!("expected a table");
    };
    assert!(decoded.raw_get::<LuaValue>("a").unwrap().is_nil());
    assert_eq!(decoded.raw_get::<f64>("b").unwrap(), 2.0);
}

#[test]
fn table_keys_are_written_as_studio_names_them() {
    const ONE: &str = "06000000000000f03f";
    let lines = report(
        r#"
        case("fraction", { [1.5] = 1 })
        case("zero", { [0] = 1 })
        case("negative", { [-3] = 1 })
        case("large", { [2 ^ 53] = 1 })
        case("boolean", { [true] = 1 })
        case("vector", { [Vector3.new(1, 2, 3)] = 1 })
        case("enum", { [Enum.Material.Wood] = 1 })
        case("instance", { [workspace] = 1 })
        case("nil-gap", { [2] = 5 })
        local data = Serialization:SerializeValue({ [{}] = 1 })
        local key = buffer.readstring(data, 9, buffer.readu32(data, 5))
        print("table", buffer.len(data), (string.gsub(key, "%x", "0")))
        "#,
    );
    let key = |label: &str, text: &str| {
        let length = hex(&(text.len() as u32).to_le_bytes());
        format!("{label} 0801000000{length}{}{ONE}", hex(text.as_bytes()))
    };
    assert_eq!(
        lines,
        [
            key("fraction", "1"),
            key("zero", "0"),
            key("negative", "-3"),
            key("large", "9007199254740992"),
            "boolean Invalid table key type used".into(),
            key("vector", "<Vector3> (1, 2, 3)"),
            key("enum", "<token> (Enum.Material.Wood)"),
            key("instance", "<Instance> (Workspace)"),
            "nil-gap 08010000000100000032060000000000001440".into(),
            "table 53 <T00l0> (t00l0: 0x0000000000000000)".into(),
        ]
    );
}

#[test]
fn refusals_carry_studio_texts() {
    let lines = report(
        r#"
        local function read(data)
            return Serialization:DeserializeValue(data)
        end
        local function size(value)
            return buffer.len(Serialization:SerializeValue(value))
        end
        try("json", function()
            return Serialization:SerializeValue(1, Enum.SerializationFormat.Json)
        end)
        try("empty", read, buffer.create(0))
        try("short", read, buffer.fromstring("\6\0"))
        try("extra", read, buffer.fromstring("\3\1\0"))
        try("unknown", read, buffer.fromstring("\255"))
        try("string", read, "x")
        try("missing", read, nil)
        local limit = 4 * 1024 * 1024
        try("bytes at", size, string.rep("a", limit))
        try("bytes over", size, string.rep("a", limit + 1))
        try("buffer over", size, buffer.create(limit + 1))
        try("key and value over", size, { a = string.rep("a", limit) })
        try("entries at", size, table.create(250000, true))
        try("entries over", size, table.create(250001, true))
        try("nested entries over", size, { table.create(125000, true), table.create(125000, true) })
        "#,
    );
    const BYTES: &str = "SerializationService:SerializeValue: value has more than the maximum of 4194304 bytes of strings, buffers and keys";
    const ENTRIES: &str = "SerializationService:SerializeValue: value has more than the maximum of 250000 table entries";
    assert_eq!(
        lines,
        [
            "json SerializationService:SerializeValue: SerializationFormat.Json is not yet implemented"
                .to_owned(),
            "empty Unexpected end of file while reading bytes".to_owned(),
            "short Unexpected end of file while reading bytes".to_owned(),
            "extra SerializationService:DeserializeValue: buffer has data after the serialized value"
                .to_owned(),
            "unknown Unknown serialization type".to_owned(),
            "string Unable to cast string to buffer".to_owned(),
            "missing Argument 1 missing or nil".to_owned(),
            "bytes at 4194309".to_owned(),
            format!("bytes over {BYTES}"),
            format!("buffer over {BYTES}"),
            format!("key and value over {BYTES}"),
            "entries at 500005".to_owned(),
            format!("entries over {ENTRIES}"),
            format!("nested entries over {ENTRIES}"),
        ]
    );
}

#[test]
fn only_exact_axis_rotations_are_compact() {
    let lines = report(
        r#"
        local function id(frame)
            return buffer.readu8(Serialization:SerializeValue(frame), 13)
        end
        local quarter = math.pi / 2
        for _, e in { 1e-3, 1e-7, 1e-9 } do
            print(
                id(CFrame.Angles(e, 0, 0)),
                id(CFrame.Angles(0, e, 0)),
                id(CFrame.Angles(0, quarter + e, 0)),
                id(CFrame.new(0, 0, 0, 1, e, 0, 0, 1, 0, 0, 0, 1)),
                id(CFrame.new(0, 0, 0, 1, 0, e, 0, 1, 0, 0, 0, 1)),
                id(CFrame.new(0, 0, 0, 1 + e, 0, 0, 0, 1, 0, 0, 0, 1)),
                id(CFrame.new(0, 0, 0, 1 - e, 0, 0, 0, 1 - e, 0, 0, 0, 1 - e))
            )
        end
        print("negative zero", id(CFrame.new(0, 0, 0, 1, -0, 0, 0, 1, -0, -0, 0, 1)))
        print("mirror", id(CFrame.new(0, 0, 0, -1, 0, 0, 0, 1, 0, 0, 0, 1)), id(CFrame.new(0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1)))
        print("scaled", id(CFrame.new(0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2)), id(CFrame.new(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)))
        print("identity", id(CFrame.identity), id(CFrame.new(1e6, -1e-6, 3)))
        local seen = {}
        for x = 0, 3 do
            for y = 0, 3 do
                seen[#seen + 1] = id(CFrame.Angles(x * quarter, y * quarter, 0))
            end
        end
        print("computed", table.concat(seen, ","))
        local source = CFrame.Angles(0, 1e-7, 0)
        local back = Serialization:DeserializeValue(Serialization:SerializeValue(source))
        print("kept", back == source, back == CFrame.identity)
        "#,
    );
    assert_eq!(
        lines,
        [
            "0 0 0 0 0 0 0",
            "0 0 0 0 0 0 0",
            "0 0 0 0 0 2 2",
            "negative zero 2",
            "mirror 20 23",
            "scaled 0 0",
            "identity 2 2",
            "computed 2,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
            "kept true false",
        ]
    );
}

const CAPABILITY_BYTES: &[(&str, &str)] = &[
    ("RunClientScript", "220001000000000000"),
    ("RunServerScript", "220002000000000000"),
    ("AccessOutsideWrite", "220008000000000000"),
    ("AssetRequire", "220000010000000000"),
    ("LoadString", "220000020000000000"),
    ("ScriptGlobals", "220000040000000000"),
    ("CreateInstances", "220000080000000000"),
    ("Basic", "220000100000000000"),
    ("Audio", "220000200000000000"),
    ("DataStore", "220000400000000000"),
    ("Network", "220000800000000000"),
    ("Physics", "220000000100000000"),
    ("UI", "220000000200000000"),
    ("CSG", "220000000400000000"),
    ("Chat", "220000000800000000"),
    ("Animation", "220000001000000000"),
    ("Avatar", "220000002000000000"),
    ("Input", "220000004000000000"),
    ("Environment", "220000008000000000"),
    ("RemoteEvent", "220000000001000000"),
    ("LegacySound", "220000000002000000"),
    ("Players", "220000000004000000"),
    ("CapabilityControl", "220000000008000000"),
    ("Plugin", "220100000000000000"),
    ("LocalUser", "220200000000000000"),
    ("WritePlayer", "220400000000000000"),
    ("RobloxScript", "220800000000000000"),
    ("RobloxEngine", "221000000000000000"),
    ("Unassigned", "220080000000000000"),
    ("InternalTest", "220000000000000010"),
    ("PluginOrOpenCloud", "220000000000000020"),
    ("Assistant", "220000000000000040"),
    ("RemoteCommand", "220000000000000008"),
    ("AssetRead", "220000000010000000"),
    ("AssetManagement", "220000000020000000"),
    ("DynamicGeneration", "220000000040000000"),
    ("PlatformAvatarEditing", "220000000080000000"),
    ("AssetCreateUpdate", "220000000000010000"),
    ("Capture", "220000000000020000"),
    ("SensitiveInput", "220000000000040000"),
    ("Monetization", "220000000000080000"),
    ("LoadOwnedAsset", "220000000000100000"),
    ("Social", "220000000000200000"),
    ("ServerCommunication", "220000000000400000"),
    ("Logging", "220000000000800000"),
    ("PromptExternalPurchase", "220000000000000100"),
    ("Groups", "220000000000000200"),
    ("Teleport", "220000000000000400"),
    ("Consequences", "220000000000000800"),
    ("Material", "220000000000001000"),
    ("AvatarBehavior", "220000000000002000"),
    ("AvatarAppearance", "220000002000000000"),
    ("LoadUnownedAsset", "220000010000000000"),
];

const CAPABILITY_BIT_NAMES: [&str; 64] = [
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "RunClientScript",
    "RunServerScript",
    "Unknown",
    "AccessOutsideWrite",
    "Unknown",
    "Unknown",
    "Unknown",
    "",
    "LoadUnownedAsset",
    "LoadString",
    "ScriptGlobals",
    "CreateInstances",
    "Basic",
    "Audio",
    "DataStore",
    "Network",
    "Physics",
    "UI",
    "CSG",
    "Chat",
    "Animation",
    "AvatarAppearance",
    "Input",
    "Environment",
    "RemoteEvent",
    "LegacySound",
    "Players",
    "CapabilityControl",
    "AssetRead",
    "AssetManagement",
    "DynamicGeneration",
    "PlatformAvatarEditing",
    "AssetCreateUpdate",
    "Capture",
    "SensitiveInput",
    "Monetization",
    "LoadOwnedAsset",
    "Social",
    "ServerCommunication",
    "Logging",
    "PromptExternalPurchase",
    "Groups",
    "Teleport",
    "Consequences",
    "Material",
    "AvatarBehavior",
    "Unknown",
    "Unknown",
    "Unknown",
    "Unknown",
    "Unknown",
    "",
    "",
    "",
    "",
    "",
];

const ALL_CAPABILITY_NAMES: &str = "RunClientScript | RunServerScript | Unknown | AccessOutsideWrite | Unknown | Unknown | Unknown | LoadUnownedAsset | LoadString | ScriptGlobals | CreateInstances | Basic | Audio | DataStore | Network | Physics | UI | CSG | Chat | Animation | AvatarAppearance | Input | Environment | RemoteEvent | LegacySound | Players | CapabilityControl | AssetRead | AssetManagement | DynamicGeneration | PlatformAvatarEditing | AssetCreateUpdate | Capture | SensitiveInput | Monetization | LoadOwnedAsset | Social | ServerCommunication | Logging | PromptExternalPurchase | Groups | Teleport | Consequences | Material | AvatarBehavior | Unknown | Unknown | Unknown | Unknown | Unknown";

#[test]
fn every_capability_has_the_bit_studio_wrote() {
    let rt = command_bar();
    for (name, pin) in CAPABILITY_BYTES {
        let value = eval_value(
            &rt,
            &format!("return SecurityCapabilities.new(Enum.SecurityCapability.{name})"),
        );
        assert_eq!(hex(&encode_value(&rt, value).unwrap()), *pin, "{name}");
    }
}

#[test]
fn every_capability_bit_reads_back_as_studio_printed_it() {
    let rt = command_bar();
    let text = |bytes: &[u8]| {
        let decoded = decode_bytes(&rt, bytes).unwrap();
        let printed = rt
            .lua()
            .load("return tostring((...))")
            .call::<String>(decoded.clone())
            .unwrap();
        assert_eq!(encode_value(&rt, decoded).unwrap(), bytes);
        printed
    };
    for (bit, name) in CAPABILITY_BIT_NAMES.iter().enumerate() {
        let mut bytes = vec![0x22];
        bytes.extend((1u64 << bit).to_le_bytes());
        assert_eq!(text(&bytes), *name, "bit {bit}");
    }
    assert_eq!(text(&from_hex("22ffffffffffffffff")), ALL_CAPABILITY_NAMES);
}

fn read_report(rt: &Runtime, payload: &str) -> String {
    let buffer = rt.lua().create_buffer(from_hex(payload)).unwrap();
    rt.lua()
        .load(
            r#"
            local ok, value = pcall(function(data)
                return game:GetService("SerializationService"):DeserializeValue(data)
            end, ...)
            if not ok then
                return "err " .. (string.gsub(tostring(value), "^[^%s]+:%d+: ", ""))
            end
            return typeof(value) .. " " .. tostring(value)
            "#,
        )
        .call::<String>(buffer)
        .unwrap()
}

const END: &str = "err Unexpected end of file while reading bytes";
const TRAILING: &str =
    "err SerializationService:DeserializeValue: buffer has data after the serialized value";
const TOO_LONG: &str = "err VariantSerializer length exceeds remaining data";
const BAD_BOOL: &str = "err VariantSerializer bool is not 0 or 1";
const BAD_ROTATION: &str = "err VariantSerializer CFrame orientation is invalid";

#[test]
fn edge_payloads_read_as_in_studio() {
    let rt = command_bar();
    for (payload, expected) in [
        (
            "219001090000000000000000",
            "err VariantSerializer Font has an invalid weight or style",
        ),
        ("1d00", "PhysicalProperties default"),
        ("1d02", BAD_BOOL),
        ("0302", BAD_BOOL),
        (
            "16",
            "err VariantSerializer Instance values cannot be deserialized",
        ),
        (
            "25",
            "err InstanceRef deserialization requires an ExpandedSerializer",
        ),
        ("150500000052656c617900000000", "nil nil"),
        ("15080000004d6174657269616cffff0000", "nil nil"),
        ("0effff0000", "BrickColor Medium stone grey"),
        ("14000000000000000000000000ff", BAD_ROTATION),
        ("1400000000000000000000000001", BAD_ROTATION),
        ("0dff000000", "Axes X, Y, Z"),
        ("0cff000000", "Faces Right, Top, Back, Left, Bottom, Front"),
        (
            "1701000000000000000000000000000000",
            "NumberSequence 0 0 0 1 0 0 ",
        ),
        ("1700000000", "NumberSequence 0 0 0 1 0 0 "),
        ("0705000000", TOO_LONG),
        ("07ffffffff", TOO_LONG),
        ("02ffffffff", TOO_LONG),
        (
            "0701000000070100000007",
            "err Unexpected end of file while reading bytes",
        ),
    ] {
        assert_eq!(read_report(&rt, payload), expected, "{payload}");
    }
    for tag in ["04", "05", "1e", "26", "27", "2a"] {
        assert_eq!(read_report(&rt, tag), END, "{tag}");
        let zeros = format!("{tag}{}", "00".repeat(64));
        assert_eq!(read_report(&rt, &zeros), TRAILING, "{tag}");
    }
    for tag in ["16", "25"] {
        let zeros = format!("{tag}{}", "00".repeat(64));
        assert_eq!(read_report(&rt, &zeros), read_report(&rt, tag), "{tag}");
    }
    let deep = format!("{}0301", "0701000000".repeat(101));
    assert_eq!(
        read_report(&rt, &deep),
        "err VariantSerializer nesting exceeds the maximum depth"
    );
    assert_eq!(
        hex(&encode_value(&rt, decode_bytes(&rt, &from_hex("1d00")).unwrap()).unwrap()),
        "1d00"
    );
}

#[test]
fn fonts_of_enum_items_carry_the_face_studio_wrote() {
    let rt = command_bar();
    for (item, family, face) in [
        ("Arial", "Arial", "Arimo-Regular.ttf"),
        ("GothamBold", "GothamSSm", "Montserrat-Bold.ttf"),
        ("SourceSans", "SourceSansPro", "SourceSansPro-Regular.ttf"),
        ("SourceSansItalic", "SourceSansPro", "SourceSansPro-It.ttf"),
        ("BuilderSans", "BuilderSans", "BuilderSans-Regular.otf"),
        ("RobotoMono", "RobotoMono", "RobotoMono-Regular.ttf"),
    ] {
        let value = eval_value(&rt, &format!("return Font.fromEnum(Enum.Font.{item})"));
        let bytes = encode_value(&rt, value).unwrap();
        let family = format!("rbxasset://fonts/families/{family}.json");
        let face = format!("rbxasset://fonts/{face}");
        let mut expected = bytes[1..4].to_vec();
        for text in [&family, &face] {
            expected.extend((text.len() as u32).to_le_bytes());
            expected.extend(text.as_bytes());
        }
        assert_eq!(bytes[1..], expected, "{item}");
    }
    let label = eval_value(&rt, r#"return Instance.new("TextLabel").FontFace"#);
    assert_eq!(encode_value(&rt, label).unwrap().len(), 88);
    let unknown = rt
        .lua()
        .load("return select(2, pcall(Font.fromEnum, Enum.Font.Unknown))")
        .eval::<mlua::Value>()
        .unwrap();
    assert!(
        unknown
            .to_string()
            .unwrap()
            .contains("Enum.Font.Unknown can't be passed to Font.fromEnum")
    );
}
