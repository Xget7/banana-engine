use crate::tests::api::*;
use rook_dom::{Dom, InstanceId};
use rook_formats::Format;
use rook_lua::Runtime;
use rook_lua::runtime::scheduler::Clock;
use rook_types::Value;

#[path = "../../../../../rook-lua-characters/src/tests/animation/studio_samples.rs"]
mod studio_samples;
use studio_samples::STUDIO_SAMPLES_RBXM_HEX;

const OPAQUE_CURVE_BYTES: &[u8] = b"ROOK-OPAQUE-NOT-A-KEY-LAYOUT";

fn curve_source(entries: &[(&str, Option<&[u8]>)]) -> (Dom, Vec<InstanceId>) {
    let mut source = Dom::new();
    let workspace = source.create_by_name("Workspace").unwrap();
    source.set_name(workspace, "Workspace".into()).unwrap();
    let fixtures = source.create_by_name("Model").unwrap();
    source.set_name(fixtures, "CurveFixtures".into()).unwrap();
    source.set_parent(fixtures, Some(workspace)).unwrap();
    for &(name, payload) in entries {
        let curve = source.create_by_name("FloatCurve").unwrap();
        source.set_name(curve, name.into()).unwrap();
        source.set_parent(curve, Some(fixtures)).unwrap();
        if let Some(bytes) = payload {
            source
                .set_property_by_name(
                    curve,
                    "ValuesAndTimes",
                    Value::BinaryString(bytes.to_vec().into()),
                )
                .unwrap();
        }
    }
    (source, vec![workspace])
}

fn saved_runtime(source: &Dom, roots: &[InstanceId], format: Format) -> Runtime {
    let weak = rook_formats::from_dom(source, roots);
    let bytes = rook_formats::save(&weak, format).unwrap();
    let loaded = rook_formats::load(&bytes).unwrap();
    let mut dom = Dom::new();
    let root = dom.root();
    rook_formats::into_dom(loaded.dom, &mut dom, root);
    new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn curve_id(dom: &Dom, name: &str) -> InstanceId {
    dom.find_descendant(dom.root(), &|id| {
        dom.is_a(id, "FloatCurve") && dom.name(id) == name
    })
    .unwrap()
}

fn writeback_payload(entries: &[(u32, u8, f32, f32, f32, i32)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for &(interpolation, flags, value, left, right, _) in entries {
        bytes.push(interpolation as u8);
        bytes.push(flags);
        bytes.extend_from_slice(&value.to_le_bytes());
        bytes.extend_from_slice(&left.to_le_bytes());
        bytes.extend_from_slice(&right.to_le_bytes());
    }
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for &(_, _, _, _, _, tick) in entries {
        bytes.extend_from_slice(&(tick as u32).to_le_bytes());
    }
    bytes
}

fn stored_curve_payload(rt: &Runtime, name: &str) -> Vec<u8> {
    let world = rt.world();
    let id = curve_id(&world.dom, name);
    world
        .dom
        .binary_property(id, "ValuesAndTimes")
        .expect("ValuesAndTimes")
}

const TICK_CONTROLS_SIGNED_RBXM_HEX: &str = concat!(
    "3c726f626c6f782189ff0d0a1a0a0000010000000100000000000000000000004d455441240000002200000000000000f0130100",
    "0000120000004578706c696369744175746f4a6f696e7473040000007472756553535452110000001c0000000000000050000000",
    "000105000a0200500000000000494e53541d0000001b00000000000000f00c000000000a000000466c6f61744375727665000100",
    "00000000000050524f50220000002000000000000000f01100000000130000004174747269627574657353657269616c697a6501",
    "0000000050524f501f0000001d00000000000000f00e000000000c0000004361706162696c697469657321000000000000000050",
    "524f501f0000001d00000000000000f00e0000000013000000446566696e65734361706162696c6974696573020050524f501b00",
    "00001900000000000000f00a00000000040000004e616d650108000000496e7374616e636550524f502200000020000000000000",
    "00f011000000001300000053657269616c697a65644f7665727269646573010000000050524f50200000001e00000000000000f0",
    "0f000000000d000000536f75726365417373657449641b000000000000000150524f50130000001100000000000000f002000000",
    "0004000000546167731c0000000050524f50580000006100000000000000f111000000000e00000056616c756573416e6454696d",
    "657301460000000200000003080040e17a20c12900000200a00200f628204134e4473f0400600200cdcc20411800000200130132",
    "00c00ffffffff0000000f100000050524e540e0000000d00000000000000d000010000000000000000000001454e440000000000",
    "09000000000000003c2f726f626c6f783e",
);

fn bytes_from_hex(hex: &str) -> Vec<u8> {
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn studio_runtime(bytes: &[u8]) -> Runtime {
    let loaded = rook_formats::load(bytes).unwrap();
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    rook_formats::into_dom(loaded.dom, &mut dom, workspace);
    new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn report_script(folder: &str, names: &[&str]) -> String {
    let names = names
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"
        local function report_curve(tag, curve)
            local keys = curve:GetKeys()
            local rows = {{}}
            for i, key in ipairs(keys) do
                rows[i] = tostring(key.Time) .. ":" .. tostring(key.Value) .. ":" .. key.Interpolation.Name .. ":" .. tostring(key.LeftTangent) .. ":" .. tostring(key.RightTangent)
            end
            local samples = {{}}
            for _, t in ipairs({{ -1, 0, 0.5, 1, 1.5, 2, 3 }}) do
                samples[#samples + 1] = tostring(curve:GetValueAtTime(t))
            end
            print("studio loaded", tag, curve.Length, #keys, table.concat(rows, " "), table.concat(samples, " "))
        end
        local folder = {folder}
        for _, name in ipairs({{ {names} }}) do
            local curve = folder:FindFirstChild(name)
            assert(curve and curve:IsA("FloatCurve"), name .. " FloatCurve missing")
            report_curve(name, curve)
            local copy = curve:Clone()
            report_curve(name .. "-clone", copy)
            copy:Destroy()
        end
        "#
    )
}

#[test]
fn float_curve_studio_samples_file_matches_studio_rows() {
    let bytes = bytes_from_hex(STUDIO_SAMPLES_RBXM_HEX);
    assert_eq!(
        sha256_hex(&bytes),
        "6c302e4e01c7004d23342584943be6c24264ca3f450676646d5249a81d3bfb1b"
    );
    let names = ["Cubic1", "Cubic2", "Cubic3", "Cubic4", "Cubic5"];
    let rt = studio_runtime(&bytes);
    let source = report_script("workspace.CurveFixtures", &names);
    rt.run_source("Workspace.Script", &source, None).unwrap();
    let out = crate::tests::api::finish(&rt, 0);
    let expected = [
        "studio loaded Cubic1 1 1 0.125:-3.25:Cubic:nil:nil -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic1-clone 1 1 0.125:-3.25:Cubic:nil:nil -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic2 1 1 0.125:-3.25:Cubic:0:nil -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic2-clone 1 1 0.125:-3.25:Cubic:0:nil -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic3 1 1 0.125:-3.25:Cubic:nil:-5.5 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic3-clone 1 1 0.125:-3.25:Cubic:nil:-5.5 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic4 1 1 0.125:-3.25:Cubic:1.75:-5.5 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic4-clone 1 1 0.125:-3.25:Cubic:1.75:-5.5 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25 -3.25",
        "studio loaded Cubic5 3 3 0.125:-3.25:Cubic:nil:nil 2.375:0:Cubic:nil:nil 6:4.5:Cubic:nil:nil -3.25 -3.25 -3.079202651977539 -2.4370055198669434 -1.5310790538787842 -0.5904573202133179 0.9300298690795898",
        "studio loaded Cubic5-clone 3 3 0.125:-3.25:Cubic:nil:nil 2.375:0:Cubic:nil:nil 6:4.5:Cubic:nil:nil -3.25 -3.25 -3.079202651977539 -2.4370055198669434 -1.5310790538787842 -0.5904573202133179 0.9300298690795898",
    ];
    assert_eq!(out, expected);

    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let buffer = rt.lua().create_buffer(&bytes).unwrap();
    rt.lua()
        .globals()
        .set("studio_samples_buffer", mlua::Value::Buffer(buffer))
        .unwrap();
    let source = format!(
        r#"
        local service = game:GetService("SerializationService")
        local folder = service:DeserializeInstancesAsync(studio_samples_buffer)[1]
        {}
        "#,
        report_script("folder", &names)
    );
    rt.run_source_in("CommandBar", "CommandBar", &source)
        .unwrap();
    let out = rt
        .take_log()
        .into_iter()
        .map(|entry| entry.message)
        .collect::<Vec<_>>();
    assert_eq!(out, expected);
}

#[test]
fn float_curve_signed_studio_file_round_trips_measured_bytes() {
    let bytes = bytes_from_hex(TICK_CONTROLS_SIGNED_RBXM_HEX);
    assert_eq!(
        sha256_hex(&bytes),
        "b7e5f7f9c5dea640e3d72c93ad941ff807790217105c06469c80a8a58874c23e"
    );

    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let buffer = rt.lua().create_buffer(&bytes).unwrap();
    rt.lua()
        .globals()
        .set("signed_curve_buffer", mlua::Value::Buffer(buffer))
        .unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local service = game:GetService("SerializationService")
        local function rows(c)
            local out = {}
            for _, k in c:GetKeys() do
                out[#out + 1] = string.format("%.8f=%g", k.Time, k.Value)
            end
            return table.concat(out, ",")
        end
        local curve = service:DeserializeInstancesAsync(signed_curve_buffer)[1]
        print("loaded", curve.Length, rows(curve))
        local copy = service:DeserializeInstancesAsync(service:SerializeInstancesAsync({ curve }))[1]
        print("copy", copy.Length, rows(copy))
        "#,
    )
    .unwrap();
    assert_eq!(
        rt.take_log()
            .into_iter()
            .map(|entry| entry.message)
            .collect::<Vec<_>>(),
        [
            "loaded 3 -0.10041667=-10.03,0.10000000=10.01,0.10041667=10.05",
            "copy 3 -0.10041667=-10.03,0.10000000=10.01,0.10041667=10.05",
        ]
    );
}

#[test]
fn float_curve_signed_script_insert_rows_match_studio() {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local c = Instance.new("FloatCurve")
        for _, t in { -0.1003, 0.1, 0.1001, 0.1005 } do
            c:InsertKey(FloatCurveKey.new(t, t * 100))
        end
        local s = game:GetService("SerializationService")
        local b = s:SerializeInstancesAsync({ c })
        local d = s:DeserializeInstancesAsync(b)[1]
        local rows = {}
        for _, v in { c, d } do
            for _, k in v:GetKeys() do
                table.insert(rows, string.format("%.8f=%g", k.Time, k.Value))
            end
            v:Destroy()
        end
        print(table.concat(rows, " "))
        "#,
    )
    .unwrap();
    assert_eq!(
        rt.take_log()
            .into_iter()
            .map(|entry| entry.message)
            .collect::<Vec<_>>(),
        [
            "-0.10041667=-10.03 0.10000000=10.01 0.10041667=10.05 -0.10041667=-10.03 0.10000000=10.01 0.10041667=10.05"
        ]
    );
}

#[test]
fn float_curve_writeback_round_trips_save_reload_and_serialization_service() {
    let setup = r#"
        local fixtures = workspace.CurveFixtures
        local saved = fixtures.Saved
        local a = FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Constant)
        a.LeftTangent = 2
        local b = FloatCurveKey.new(1, 4, Enum.KeyInterpolationMode.Linear)
        saved:SetKeys({ b, a })
        local r = saved:InsertKey(FloatCurveKey.new(2, 9, Enum.KeyInterpolationMode.Cubic))
        local fresh = Instance.new("FloatCurve")
        fresh.Name = "Fresh"
        fresh.Parent = fixtures
        local k = FloatCurveKey.new(0.5, 7, Enum.KeyInterpolationMode.Cubic)
        k.LeftTangent = -1.5
        k.RightTangent = 4.5
        local fr = fresh:InsertKey(k)
        print("setup", r[1], r[2], saved.Length, fr[1], fr[2], fresh.Length)
    "#;
    let (source, roots) = curve_source(&[("Saved", None), ("Opaque", Some(OPAQUE_CURVE_BYTES))]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source("Workspace.Script", setup, None).unwrap();
    assert_eq!(
        crate::tests::api::finish(&rt, 0),
        ["setup true 2 3 true 0 1"]
    );
    let saved = writeback_payload(&[
        (0, 1, 1.0, 2.0, 0.0, 0),
        (1, 0, 4.0, 5.0, 0.0, 2400),
        (2, 0, 9.0, 0.0, 0.0, 4800),
    ]);
    let fresh = writeback_payload(&[(2, 3, 7.0, -1.5, 4.5, 1200)]);
    assert_eq!(stored_curve_payload(&rt, "Saved"), saved);
    assert_eq!(stored_curve_payload(&rt, "Fresh"), fresh);
    assert_eq!(stored_curve_payload(&rt, "Opaque"), OPAQUE_CURVE_BYTES);
    let report = r#"
        local f = workspace.CurveFixtures
        local function row(tag, c)
            local keys = c:GetKeys()
            local rows = {}
            for i, k in ipairs(keys) do
                rows[i] = tostring(k.Time) .. ":" .. tostring(k.Value) .. ":" .. k.Interpolation.Name .. ":" .. tostring(k.LeftTangent) .. ":" .. tostring(k.RightTangent)
            end
            print(tag, c.Length, #keys, table.concat(rows, " "), tostring(c:GetValueAtTime(0)), tostring(c:GetValueAtTime(0.5)), tostring(c:GetValueAtTime(1)), tostring(c:GetValueAtTime(1.5)), tostring(c:GetValueAtTime(2)))
        end
        row("Saved", f.Saved)
        row("Fresh", f.Fresh)
        row("Opaque", f.Opaque)
    "#;
    let expected_rows = [
        "Saved 3 3 0:1:Constant:2:nil 1:4:Linear:nil:nil 2:9:Cubic:nil:nil 1 1 4 6.5 9",
        "Fresh 1 1 0.5:7:Cubic:-1.5:4.5 7 7 7 7 7",
        "Opaque 0 0  nil nil nil nil nil",
    ];
    let workspace = rt.world().dom.find_service("Workspace").unwrap();
    for format in [Format::Binary, Format::Xml] {
        let weak = rook_formats::from_dom(&rt.world().dom, &[workspace]);
        let bytes = rook_formats::save(&weak, format).unwrap();
        let loaded = rook_formats::load(&bytes).unwrap();
        let mut dom = Dom::new();
        let root = dom.root();
        rook_formats::into_dom(loaded.dom, &mut dom, root);
        let reloaded = new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        assert_eq!(
            stored_curve_payload(&reloaded, "Saved"),
            saved,
            "{format:?}"
        );
        assert_eq!(
            stored_curve_payload(&reloaded, "Fresh"),
            fresh,
            "{format:?}"
        );
        assert_eq!(
            stored_curve_payload(&reloaded, "Opaque"),
            OPAQUE_CURVE_BYTES,
            "{format:?}"
        );
        reloaded
            .run_source("Workspace.Script", report, None)
            .unwrap();
        assert_eq!(
            crate::tests::api::finish(&reloaded, 0),
            expected_rows,
            "{format:?}"
        );
    }

    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source("Workspace.Script", setup, None).unwrap();
    let _ = crate::tests::api::finish(&rt, 0);
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local service = game:GetService("SerializationService")
        local fixtures = workspace.CurveFixtures
        local data = service:SerializeInstancesAsync({ fixtures })
        fixtures:Destroy()
        local list = service:DeserializeInstancesAsync(data)
        local loaded = list[1]
        loaded.Parent = workspace
        local function sample(c)
            local values = {}
            for _, t in ipairs({ 0, 0.5, 1, 1.5, 2 }) do
                values[#values + 1] = tostring(c:GetValueAtTime(t))
            end
            return table.concat(values, ",")
        end
        print("deserialized", loaded.Saved.Length, sample(loaded.Saved), loaded.Fresh.Length, sample(loaded.Fresh), loaded.Opaque.Length)
        "#,
    )
    .unwrap();
    assert_eq!(
        rt.take_log()
            .into_iter()
            .map(|e| e.message)
            .collect::<Vec<_>>(),
        ["deserialized 3 1,1,4,6.5,9 1 7,7,7,7,7 0"]
    );
    assert_eq!(stored_curve_payload(&rt, "Saved"), saved);
    assert_eq!(stored_curve_payload(&rt, "Fresh"), fresh);
    assert_eq!(stored_curve_payload(&rt, "Opaque"), OPAQUE_CURVE_BYTES);
}
