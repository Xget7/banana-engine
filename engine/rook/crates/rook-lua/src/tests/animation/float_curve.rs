//! FloatCurve and FloatCurveKey through Luau, against creator-docs
//! FloatCurve and FloatCurveKey (docs/behavior/animation/float-curve.md).

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::{Dom, InstanceId};
use rook_formats::Format;
use rook_types::Value;

const DEFAULT_CURVE_BYTES: &[u8] = &[
    0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const SHORT_CURVE_BYTES: &[u8] = &[0xff];
const OPAQUE_CURVE_BYTES: &[u8] = b"ROOK-OPAQUE-NOT-A-KEY-LAYOUT";
const TRUNCATED_CURVE_BYTES: &[u8] = &[0x02, 0x00, 0x00, 0x00, 0x01];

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
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn curve_id(dom: &Dom, name: &str) -> InstanceId {
    dom.find_descendant(dom.root(), &|id| {
        dom.is_a(id, "FloatCurve") && dom.name(id) == name
    })
    .unwrap()
}

fn reloaded_runtime(rt: &Runtime, format: Format) -> Runtime {
    let workspace = rt.world().dom.find_service("Workspace").unwrap();
    let weak = rook_formats::from_dom(&rt.world().dom, &[workspace]);
    let bytes = rook_formats::save(&weak, format).unwrap();
    let loaded = rook_formats::load(&bytes).unwrap();
    let mut dom = Dom::new();
    let root = dom.root();
    rook_formats::into_dom(loaded.dom, &mut dom, root);
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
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

#[test]
fn float_curve_key_datatype() {
    expect(
        r#"
        local key = FloatCurveKey.new(1, 2)
        local function status(f) return (pcall(f)) end
        print("new", key.Time, key.Value, key.Interpolation, key.LeftTangent, key.RightTangent)
        print("type", typeof(key), key == FloatCurveKey.new(1, 2))
        local linear = FloatCurveKey.new(1, 2, Enum.KeyInterpolationMode.Linear)
        print("linear", linear.Interpolation)
        local ok = pcall(function() linear.RightTangent = 1 end)
        print("right on linear", ok)
        linear.LeftTangent = 3
        print("left on linear", linear.LeftTangent)
        linear.Interpolation = Enum.KeyInterpolationMode.Cubic
        linear.RightTangent = 4
        print("cubic", linear.RightTangent)
        linear.Interpolation = Enum.KeyInterpolationMode.Constant
        print("cleared", linear.RightTangent)
        print("bad mode", status(function() linear.Interpolation = 5 end))
        print("bad member", status(function() return linear.Weight end))
        "#,
        0,
        &[
            "new 1 2 Enum.KeyInterpolationMode.Cubic nil nil",
            "type FloatCurveKey true",
            "linear Enum.KeyInterpolationMode.Linear",
            "right on linear false",
            "left on linear 3",
            "cubic 4",
            "cleared nil",
            "bad mode false",
            "bad member false",
        ],
    );
}

#[test]
fn float_curve_keys_order_and_length() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        print("empty", c.Length, #c:GetKeys())
        local r1 = c:InsertKey(FloatCurveKey.new(2, 20))
        print("insert first", r1[1], r1[2], c.Length)
        local r2 = c:InsertKey(FloatCurveKey.new(0, 0))
        print("insert before", r2[1], r2[2], c.Length)
        local r3 = c:InsertKey(FloatCurveKey.new(1, 10, Enum.KeyInterpolationMode.Linear))
        print("insert middle", r3[1], r3[2], c.Length)
        local r4 = c:InsertKey(FloatCurveKey.new(1, 11))
        print("replace", r4[1], r4[2], c.Length, c:GetKeyAtIndex(2).Value)
        local times = {}
        for i, k in c:GetKeys() do times[i] = k.Time end
        print("order", table.concat(times, ","))
        local copy = c:GetKeyAtIndex(3)
        copy.Value = 99
        print("copy", c:GetKeyAtIndex(3).Value)
        print("remove two", c:RemoveKeyAtIndex(2, 2), c.Length, c:GetKeyAtIndex(1).Time)
        print("remove past end", c:RemoveKeyAtIndex(5), c.Length)
        print("remove zero count", c:RemoveKeyAtIndex(1, 0), c.Length)
        print("remove rest", c:RemoveKeyAtIndex(1), c.Length, #c:GetKeys())
        "#,
        0,
        &[
            "empty 0 0",
            "insert first true 0 1",
            "insert before true 0 2",
            "insert middle true 1 3",
            "replace false 1 3 11",
            "order 0,1,2",
            "copy 20",
            "remove two 2 1 0",
            "remove past end 0 1",
            "remove zero count 0 1",
            "remove rest 1 0 0",
        ],
    );
}

#[test]
fn float_curve_invalid_inputs() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        c:InsertKey(FloatCurveKey.new(0, 5))
        local function status(f) return (pcall(f)) end
        print("get 0", status(function() return c:GetKeyAtIndex(0) end))
        print("get past end", status(function() return c:GetKeyAtIndex(2) end))
        print("insert number", status(function() return c:InsertKey(1) end))
        print("insert missing", status(function() return c:InsertKey() end))
        print("set string", status(function() return c:SetKeys("x") end))
        print("set entry", status(function() return c:SetKeys({ 1 }) end))
        print("time arg", status(function() return c:GetValueAtTime() end))
        print("indices arg", status(function() return c:GetKeyIndicesAtTime("x") end))
        "#,
        0,
        &[
            "get 0 false",
            "get past end false",
            "insert number false",
            "insert missing false",
            "set string false",
            "set entry false",
            "time arg false",
            "indices arg false",
        ],
    );
}

#[test]
fn float_curve_set_keys_rejects_invalid_arguments_and_entries() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        c:InsertKey(FloatCurveKey.new(0, 10, Enum.KeyInterpolationMode.Linear))
        c:InsertKey(FloatCurveKey.new(1, 100, Enum.KeyInterpolationMode.Linear))
        local function keys()
            local out = {}
            for i, k in c:GetKeys() do out[i] = k.Time .. ":" .. k.Value end
            return table.concat(out, " ")
        end
        local function rejected(label, fn)
            local before = keys()
            local ok, message = pcall(fn)
            print(label, ok, tostring(message), keys() == before, c.Length, c:GetValueAtTime(0.25))
        end
        rejected("missing", function() return c:SetKeys() end)
        rejected("nil", function() return c:SetKeys(nil) end)
        rejected("string", function() return c:SetKeys("x") end)
        rejected("number", function() return c:SetKeys(1) end)
        rejected("boolean", function() return c:SetKeys(true) end)
        rejected("number entry", function() return c:SetKeys({ 1 }) end)
        rejected("string entry", function() return c:SetKeys({ "x" }) end)
        rejected("rotation entry", function() return c:SetKeys({ RotationCurveKey.new(2, CFrame.identity) }) end)
        rejected("mixed entry", function() return c:SetKeys({ FloatCurveKey.new(2, 50), 1 }) end)
        rejected("wrong second", function() return c:SetKeys({ FloatCurveKey.new(2, 50), RotationCurveKey.new(2, CFrame.identity) }) end)
        rejected("dictionary", function() return c:SetKeys({ target = FloatCurveKey.new(2, 50) }) end)
        local added = c:InsertKey(FloatCurveKey.new(2, 180, Enum.KeyInterpolationMode.Linear))
        print("after errors", added[1], added[2], c.Length, keys(), c:GetValueAtTime(0.25), c:GetValueAtTime(2))
        print("accepted", c:SetKeys({ FloatCurveKey.new(2, 20), FloatCurveKey.new(1, 11), FloatCurveKey.new(1, 10) }), c.Length, keys())
        print("empty", c:SetKeys({}), c.Length, #c:GetKeys(), tostring(c:GetValueAtTime(0.25)))
        "#,
        0,
        &[
            "missing false Argument 1 missing or nil true 2 32.5",
            "nil false Argument 1 missing or nil true 2 32.5",
            "string false Unable to cast string to Array true 2 32.5",
            "number false Unable to cast double to Array true 2 32.5",
            "boolean false Unable to cast bool to Array true 2 32.5",
            "number entry false Variant cast failed true 2 32.5",
            "string entry false Variant cast failed true 2 32.5",
            "rotation entry false Variant cast failed true 2 32.5",
            "mixed entry false Variant cast failed true 2 32.5",
            "wrong second false Variant cast failed true 2 32.5",
            "dictionary false Unable to cast Dictionary to Array true 2 32.5",
            "after errors true 2 3 0:10 1:100 2:180 32.5 180",
            "accepted 2 2 1:11 2:20",
            "empty 0 0 0 nil",
        ],
    );
}

#[test]
fn float_curve_set_keys_sorts_and_keeps_first_duplicate() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        local n = c:SetKeys({
            FloatCurveKey.new(2, 20),
            FloatCurveKey.new(0, 0),
            FloatCurveKey.new(1, 10),
            FloatCurveKey.new(1, 11),
        })
        print("set", n, c.Length)
        local out = {}
        for i, k in c:GetKeys() do out[i] = k.Time .. ":" .. k.Value end
        print("sorted", table.concat(out, " "))
        print("set empty", c:SetKeys({}), c.Length)
        "#,
        0,
        &["set 3 3", "sorted 0:0 1:10 2:20", "set empty 0 0"],
    );
}

#[test]
fn float_curve_key_indices_bracket_time() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        local function at(t)
            local r = c:GetKeyIndicesAtTime(t)
            return r[1] .. "," .. r[2]
        end
        print("empty", at(0))
        c:SetKeys({
            FloatCurveKey.new(0, 0),
            FloatCurveKey.new(1, 1),
            FloatCurveKey.new(2, 2),
        })
        print("before", at(-1))
        print("at first", at(0))
        print("between", at(0.5))
        print("at middle", at(1))
        print("between 2", at(1.5))
        print("at last", at(2))
        print("after", at(3))
        "#,
        0,
        &[
            "empty 0,0",
            "before 1,2",
            "at first 1,2",
            "between 1,2",
            "at middle 2,3",
            "between 2 2,3",
            "at last 2,3",
            "after 2,3",
        ],
    );
}

#[test]
fn float_curve_samples_each_interpolation_mode() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        print("empty", c:GetValueAtTime(0))

        local constant = Instance.new("FloatCurve")
        constant:SetKeys({
            FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Constant),
            FloatCurveKey.new(1, 3),
        })
        print("constant",
            constant:GetValueAtTime(-1),
            constant:GetValueAtTime(0),
            constant:GetValueAtTime(0.25),
            constant:GetValueAtTime(1),
            constant:GetValueAtTime(2))

        local linear = Instance.new("FloatCurve")
        linear:SetKeys({
            FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(2, 4),
        })
        print("linear",
            linear:GetValueAtTime(0.5),
            linear:GetValueAtTime(1),
            linear:GetValueAtTime(1.5))

        -- Cubic with unset tangents: the Hermite basis with both tangents 0
        -- is smoothstep, 3s^2 - 2s^3.
        local auto = Instance.new("FloatCurve")
        auto:SetKeys({ FloatCurveKey.new(0, 0), FloatCurveKey.new(1, 1) })
        print("cubic auto",
            auto:GetValueAtTime(0.25),
            auto:GetValueAtTime(0.5),
            auto:GetValueAtTime(0.75))

        -- Cubic with tangents: h00*v0 + h10*h*m0 + h01*v1 + h11*h*m1,
        -- h = 1, v0 = 0, v1 = 1, m0 = 1, m1 = 0.
        local left = FloatCurveKey.new(0, 0)
        left.RightTangent = 1
        local right = FloatCurveKey.new(1, 1)
        right.LeftTangent = 0
        local tangent = Instance.new("FloatCurve")
        tangent:SetKeys({ left, right })
        print("cubic tangents",
            tangent:GetValueAtTime(0.25),
            tangent:GetValueAtTime(0.5))
        "#,
        0,
        &[
            "empty nil",
            "constant 1 1 1 3 3",
            "linear 1 2 3",
            "cubic auto 0.15625 0.5 0.84375",
            "cubic tangents 0.296875 0.625",
        ],
    );
}

// Studio Edit 0.751 measured InsertKey returning a 0-based index (see the
// cycle 4 float-extra probe): first insert 0, next 1, a middle insert 1 and a
// duplicate false at the existing 1, while GetKeyAtIndex stays 1-based.
#[test]
fn float_curve_insert_index_is_zero_based() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        local function add(t, v)
            local r = c:InsertKey(FloatCurveKey.new(t, v, Enum.KeyInterpolationMode.Linear))
            return tostring(r[1]) .. "/" .. tostring(r[2])
        end
        print("first", add(0, 2))
        print("second", add(2, 6))
        print("middle", add(1, 4))
        print("duplicate", add(1, 5))
        print("length", c.Length)
        print("lookup", c:GetKeyAtIndex(1).Time, c:GetKeyAtIndex(2).Time, c:GetKeyAtIndex(3).Time)
        "#,
        0,
        &[
            "first true/0",
            "second true/1",
            "middle true/1",
            "duplicate false/1",
            "length 3",
            "lookup 0 1 2",
        ],
    );
}

// Studio Edit 0.751 guarded controls: an empty curve brackets to 0,0, one key
// to 1,1 and two keys to the only segment 1,2 at every time, including an
// exact key time and past the ends.
#[test]
fn float_curve_key_indices_empty_single_and_two_keys() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        local function at(t)
            local r = c:GetKeyIndicesAtTime(t)
            return r[1] .. "," .. r[2]
        end
        print("empty", at(-1), at(0), at(5))
        c:InsertKey(FloatCurveKey.new(2, 0))
        print("single", at(-1), at(0), at(2), at(3))
        c:InsertKey(FloatCurveKey.new(0, 0))
        print("two", at(-1), at(0), at(1), at(2), at(3))
        "#,
        0,
        &[
            "empty 0,0 0,0 0,0",
            "single 1,1 1,1 1,1 1,1",
            "two 1,2 1,2 1,2 1,2 1,2",
        ],
    );
}

// Studio Edit 0.751 names only the class in the out-of-range message.
#[test]
fn float_curve_get_key_at_index_is_one_based_and_names_the_class() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        c:InsertKey(FloatCurveKey.new(0, 5))
        print("valid", c:GetKeyAtIndex(1).Time, c:GetKeyAtIndex(1).Value)
        local ok, message = pcall(function() return c:GetKeyAtIndex(0) end)
        print("zero", ok, message)
        ok, message = pcall(function() return c:GetKeyAtIndex(2) end)
        print("past end", ok, message)
        "#,
        0,
        &[
            "valid 0 5",
            "zero false FloatCurve index is out of range",
            "past end false FloatCurve index is out of range",
        ],
    );
}

// The exact cycle 4 probe, run twice in Studio Edit 0.751.0.7511598 with the
// same output. It pins all three members together against the measured trace.
#[test]
fn float_curve_cycle4_probe_matches_studio() {
    expect(
        r#"
        local c = Instance.new("FloatCurve")
        local function add(t, v)
            local r = c:InsertKey(FloatCurveKey.new(t, v, Enum.KeyInterpolationMode.Linear))
            return tostring(r[1]) .. "/" .. tostring(r[2])
        end
        local rows = { add(0, 2), add(2, 6), add(1, 4), add(1, 5) }
        for _, t in { -1, 0, 0.5, 1, 2, 3 } do
            local r = c:GetKeyIndicesAtTime(t)
            table.insert(rows, tostring(t) .. " " .. tostring(r[1]) .. "/" .. tostring(r[2]))
        end
        for _, i in { 0, 1, 2, 3, 4 } do
            local ok, k = pcall(function() return c:GetKeyAtIndex(i) end)
            table.insert(rows, tostring(i) .. " " .. tostring(ok) .. " " .. tostring(ok and k and k.Time or k))
        end
        c:Destroy()
        for _, row in rows do print(row) end
        "#,
        0,
        &[
            "true/0",
            "true/1",
            "true/1",
            "false/1",
            "-1 1/2",
            "0 1/2",
            "0.5 1/2",
            "1 2/3",
            "2 2/3",
            "3 2/3",
            "0 false FloatCurve index is out of range",
            "1 true 0",
            "2 true 1",
            "3 true 2",
            "4 false FloatCurve index is out of range",
        ],
    );
}

#[test]
fn float_curve_nonfinite_times_match_studio() {
    let out = run(
        r#"
        local nan = 0 / 0
        local c = Instance.new("FloatCurve")
        local function show(v)
            if v == nil then
                return "nil"
            end
            if type(v) == "table" then
                return tostring(v[1]) .. "/" .. tostring(v[2])
            end
            return tostring(v)
        end
        local function capture(label, f)
            local ok, v = pcall(f)
            print(label, tostring(ok), show(v))
        end
        local times = { { "nan", nan }, { "inf", math.huge }, { "-inf", -math.huge }, { "-1", -1 }, { "1", 1 }, { "5", 5 } }
        local function sweep(stage)
            capture(stage .. " length", function()
                return c.Length
            end)
            for _, t in times do
                capture(stage .. " value " .. t[1], function()
                    return c:GetValueAtTime(t[2])
                end)
                capture(stage .. " indices " .. t[1], function()
                    return c:GetKeyIndicesAtTime(t[2])
                end)
            end
        end
        sweep("empty")
        c:InsertKey(FloatCurveKey.new(2, 4, Enum.KeyInterpolationMode.Linear))
        sweep("single")
        c:InsertKey(FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear))
        sweep("pair")
        capture("insert nan key", function()
            return c:InsertKey(FloatCurveKey.new(nan, 9))
        end)
        sweep("after nan insert")
        capture("insert inf key", function()
            return c:InsertKey(FloatCurveKey.new(math.huge, 7, Enum.KeyInterpolationMode.Linear))
        end)
        sweep("after inf insert")
        capture("set nan keys", function()
            return c:SetKeys({
                FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear),
                FloatCurveKey.new(2, 4, Enum.KeyInterpolationMode.Linear),
                FloatCurveKey.new(nan, 9),
            })
        end)
        sweep("after nan set")
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "empty length true 0",
            "empty value nan true nil",
            "empty indices nan true 0/0",
            "empty value inf true nil",
            "empty indices inf true 0/0",
            "empty value -inf true nil",
            "empty indices -inf true 0/0",
            "empty value -1 true nil",
            "empty indices -1 true 0/0",
            "empty value 1 true nil",
            "empty indices 1 true 0/0",
            "empty value 5 true nil",
            "empty indices 5 true 0/0",
            "single length true 1",
            "single value nan true 4",
            "single indices nan true 1/1",
            "single value inf true 4",
            "single indices inf true 1/1",
            "single value -inf true 4",
            "single indices -inf true 1/1",
            "single value -1 true 4",
            "single indices -1 true 1/1",
            "single value 1 true 4",
            "single indices 1 true 1/1",
            "single value 5 true 4",
            "single indices 5 true 1/1",
            "pair length true 2",
            "pair value nan true nan",
            "pair indices nan true 1/2",
            "pair value inf true 4",
            "pair indices inf true 1/2",
            "pair value -inf true 0",
            "pair indices -inf true 1/2",
            "pair value -1 true 0",
            "pair indices -1 true 1/2",
            "pair value 1 true 2",
            "pair indices 1 true 1/2",
            "pair value 5 true 4",
            "pair indices 5 true 1/2",
            "insert nan key true false/0",
            "after nan insert length true 2",
            "after nan insert value nan true nan",
            "after nan insert indices nan true 1/2",
            "after nan insert value inf true 4",
            "after nan insert indices inf true 1/2",
            "after nan insert value -inf true 9",
            "after nan insert indices -inf true 1/2",
            "after nan insert value -1 true 9",
            "after nan insert indices -1 true 1/2",
            "after nan insert value 1 true 6.5",
            "after nan insert indices 1 true 1/2",
            "after nan insert value 5 true 4",
            "after nan insert indices 5 true 1/2",
            "insert inf key true true/2",
            "after inf insert length true 3",
            "after inf insert value nan true nan",
            "after inf insert indices nan true 1/2",
            "after inf insert value inf true 7",
            "after inf insert indices inf true 2/3",
            "after inf insert value -inf true 9",
            "after inf insert indices -inf true 1/2",
            "after inf insert value -1 true 9",
            "after inf insert indices -1 true 1/2",
            "after inf insert value 1 true 6.499999046325684",
            "after inf insert indices 1 true 1/2",
            "after inf insert value 5 true 4.000010013580322",
            "after inf insert indices 5 true 2/3",
            "set nan keys true 3",
            "after nan set length true 3",
            "after nan set value nan true nan",
            "after nan set indices nan true 1/2",
            "after nan set value inf true 4",
            "after nan set indices inf true 2/3",
            "after nan set value -inf true 0",
            "after nan set indices -inf true 1/2",
            "after nan set value -1 true 0",
            "after nan set indices -1 true 1/2",
            "after nan set value 1 true 2",
            "after nan set indices 1 true 1/2",
            "after nan set value 5 true 4",
            "after nan set indices 5 true 2/3",
        ]
    );
}

#[test]
fn float_curve_untouched_bytes_survive_formats_clone_and_scripted_keys_write_back() {
    let entries = [
        ("Unset", None),
        ("Short", Some(SHORT_CURVE_BYTES)),
        ("Opaque", Some(OPAQUE_CURVE_BYTES)),
        ("Truncated", Some(TRUNCATED_CURVE_BYTES)),
    ];
    let (source, roots) = curve_source(&entries);
    let lua_source = r#"
        local fixtures = workspace.CurveFixtures
        local function state(tag, curve)
            print(tag, curve.Length, #curve:GetKeys(), tostring(curve:GetValueAtTime(0)), tostring(curve:GetValueAtTime(1)), tostring(curve:GetValueAtTime(0 / 0)))
            local indices = curve:GetKeyIndicesAtTime(0)
            print(tag .. " indices", indices[1], indices[2])
        end
        for _, name in { "Unset", "Short", "Opaque", "Truncated" } do
            local curve = fixtures[name]
            state(name, curve)
            print(name .. " empty get", pcall(function() return curve:GetKeyAtIndex(1) end))
            local copy = curve:Clone()
            state(name .. " clone", copy)
            curve:SetKeys({
                FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Constant),
                FloatCurveKey.new(2, 5, Enum.KeyInterpolationMode.Linear),
            })
            print(name .. " scripted", curve.Length, curve:GetValueAtTime(1), curve:GetValueAtTime(2), tostring(curve:GetValueAtTime(0 / 0)))
            local after = curve:Clone()
            state(name .. " clone after keys", after)
        end
    "#;
    let mut expected = Vec::new();
    for &(name, _) in &entries {
        expected.push(format!("{name} 0 0 nil nil nil"));
        expected.push(format!("{name} indices 0 0"));
        expected.push(format!(
            "{name} empty get false FloatCurve index is out of range"
        ));
        expected.push(format!("{name} clone 0 0 nil nil nil"));
        expected.push(format!("{name} clone indices 0 0"));
        expected.push(format!("{name} scripted 2 1 5 1"));
        expected.push(format!("{name} clone after keys 2 2 1 1 1"));
        expected.push(format!("{name} clone after keys indices 1 2"));
    }
    let written = writeback_payload(&[(0, 0, 1.0, 0.0, 0.0, 0), (1, 0, 5.0, 0.0, 0.0, 4800)]);
    for format in [Format::Binary, Format::Xml] {
        let rt = saved_runtime(&source, &roots, format);
        let opaque = {
            let world = rt.world();
            for &(name, payload) in &entries {
                let id = curve_id(&world.dom, name);
                let stored = world.dom.binary_property(id, "ValuesAndTimes");
                assert_eq!(
                    stored,
                    Some(payload.unwrap_or(DEFAULT_CURVE_BYTES).to_vec()),
                    "{format:?} {name}"
                );
            }
            curve_id(&world.dom, "Opaque")
        };
        let copy = rt.world_mut().dom.clone_instance(opaque).unwrap();
        assert_eq!(
            rt.world()
                .dom
                .binary_property(copy, "ValuesAndTimes")
                .as_deref(),
            Some(OPAQUE_CURVE_BYTES)
        );
        rt.run_source("Workspace.Script", lua_source, None).unwrap();
        let out = crate::tests::finish(&rt, 0);
        assert_eq!(out, expected, "{format:?}");
        let world = rt.world();
        for &(name, _) in &entries {
            let id = curve_id(&world.dom, name);
            assert_eq!(
                world.dom.binary_property(id, "ValuesAndTimes"),
                Some(written.clone()),
                "{format:?} {name} after script"
            );
        }
    }
}

#[test]
#[ignore = "writes deterministic FloatCurve fixture files"]
#[expect(
    clippy::disallowed_methods,
    reason = "explicit fixture writer, as in rook-formats synthetic_places"
)]
fn float_curve_write_fixtures() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("ROOK_FLOAT_CURVE_FIXTURE_DIR")
            .expect("set ROOK_FLOAT_CURVE_FIXTURE_DIR to the output directory"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let entries = [
        ("Unset", None),
        ("Short", Some(SHORT_CURVE_BYTES)),
        ("Opaque", Some(OPAQUE_CURVE_BYTES)),
        ("Truncated", Some(TRUNCATED_CURVE_BYTES)),
    ];
    let (source, roots) = curve_source(&entries);
    let weak = rook_formats::from_dom(&source, &roots);
    for (format, name) in [
        (Format::Binary, "loaded-curves.rbxl"),
        (Format::Xml, "loaded-curves.rbxlx"),
    ] {
        let bytes = rook_formats::save(&weak, format).unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    let (studio_source, studio_roots) =
        curve_source(&[("Empty", None), ("Studio", None), ("Single", None)]);
    let studio_weak = rook_formats::from_dom(&studio_source, &studio_roots);
    let studio_bytes = rook_formats::save(&studio_weak, Format::Xml).unwrap();
    std::fs::write(dir.join("studio-input.rbxlx"), studio_bytes).unwrap();
}

const STUDIO_RUN1_RBXM_HEX: &str = concat!(
    "3c726f626c6f782189ff0d0a1a0a0000020000000400000000000000000000004d455441240000002200000000000000",
    "f01301000000120000004578706c696369744175746f4a6f696e7473040000007472756553535452110000001c000000",
    "0000000050000000000105000a0200500000000000494e5354240000002300000000000000f005000000000a00000046",
    "6c6f6174437572766500031400b00000000000000000020202494e5354190000001700000000000000f0080100000006",
    "000000466f6c64657200010000000000000050524f50290000002800000000000000f00d000000001300000041747472",
    "69627574657353657269616c697a65011c0080000000000000000050524f50220000002d00000000000000f006000000",
    "000c0000004361706162696c69746965732115000b020050000000000050524f50210000001f00000000000000f01000",
    "00000013000000446566696e65734361706162696c69746965730200000050524f502c0000002a00000000000000f01b",
    "00000000040000004e616d650105000000456d7074790600000053747564696f0600000053696e676c6550524f502900",
    "00002800000000000000f00d000000001300000053657269616c697a65644f7665727269646573011c00800000000000",
    "00000050524f50230000002e00000000000000f007000000000d000000536f75726365417373657449641b16000b0200",
    "50000001010150524f50190000001900000000000000d00000000004000000546167731c0d0080000000000000000050",
    "524f507e0000009b00000000000000f00d000000000e00000056616c756573416e6454696d65730110000000021c0041",
    "00000001060033000046140010030d0050010000803f09000002000122001240120070803f02030000400e0050bf0000",
    "80401c00013200c300000060090000c0120000224a00001c0000660021e0401f00036c008001000000b004000050524f",
    "50220000002000000000000000f01101000000130000004174747269627574657353657269616c697a65010000000050",
    "524f501f0000001d00000000000000f00e010000000c0000004361706162696c69746965732100000000000000005052",
    "4f501f0000001d00000000000000f00e0100000013000000446566696e65734361706162696c6974696573020050524f",
    "50270000002c00000000000000f60e01000000130000004578706c6f72657249636f6e436f6e74656e74220001005000",
    "0000000050524f501f0000001d00000000000000f00e010000000800000049636f6e54696e740c000000000000000000",
    "00000050524f50200000001e00000000000000f00f01000000040000004e616d65010d00000043757276654669787475",
    "72657350524f50220000002000000000000000f011010000001300000053657269616c697a65644f7665727269646573",
    "010000000050524f50200000001e00000000000000f00f010000000d000000536f75726365417373657449641b000000",
    "000000000150524f50130000001100000000000000f0020100000004000000546167731c0000000050524e5413000000",
    "25000000000000003a000400010047020202051200500000000001454e44000000000009000000000000003c2f726f62",
    "6c6f783e",
);

const STUDIO_SAMPLES_RBXM_HEX: &str = concat!(
    "3c726f626c6f782189ff0d0a1a0a0000020000000900000000000000000000004d455441240000002200000000000000",
    "f01301000000120000004578706c696369744175746f4a6f696e7473040000007472756553535452110000001c000000",
    "0000000050000000000105000a0200500000000000494e5354250000003700000000000000f005000000000a00000046",
    "6c6f61744375727665000814000f020004800202020202020202494e5354190000001700000000000000f00801000000",
    "06000000466f6c64657200010000000000000050524f502a0000003c00000000000000f00d0000000013000000417474",
    "7269627574657353657269616c697a65011c000f02000450000000000050524f50230000005500000000000000f00600",
    "0000000c0000004361706162696c69746965732115000f02002450000000000050524f50260000002400000000000000",
    "f0150000000013000000446566696e65734361706162696c697469657302000000000000000050524f50490000005c00",
    "000000000000f11100000000040000004e616d650105000000456d7074790600000053747564696f0a0050696e676c65",
    "0a00654375626963310a0015320a0015330a00b0340600000043756269633550524f502a0000003c00000000000000f0",
    "0d000000001300000053657269616c697a65644f7665727269646573011c000f02000450000000000050524f50270000",
    "005600000000000000f007000000000d000000536f75726365417373657449641b16000f020021800101010101010101",
    "50524f501a0000002d00000000000000d00000000004000000546167731c0d000f02000450000000000050524f50d500",
    "00007d01000000000000f00d000000000e00000056616c756573416e6454696d65730110000000021c00410000000106",
    "0033000046140010030d0050010000803f09000002000122001240120070803f02030000400e0050bf000080401c0001",
    "3200c300000060090000c0120000224a00001c0000660021e0401f00036c000016002eb00426002150c023000726002b",
    "2c0126001f012600121202260011b00400006e000004000d4c00120326002ce03f260008080100be00069800000e0060",
    "000089e4ab3f0400590200000090da0000080100680080441600004038000050524f50220000002000000000000000f0",
    "1101000000130000004174747269627574657353657269616c697a65010000000050524f501f0000001d000000000000",
    "00f00e010000000c0000004361706162696c697469657321000000000000000050524f501f0000001d00000000000000",
    "f00e0100000013000000446566696e65734361706162696c6974696573020050524f50270000002c00000000000000f6",
    "0e01000000130000004578706c6f72657249636f6e436f6e74656e742200010050000000000050524f501f0000001d00",
    "000000000000f00e010000000800000049636f6e54696e740c00000000000000000000000050524f50200000001e0000",
    "0000000000f00f01000000040000004e616d65010d0000004375727665466978747572657350524f5022000000200000",
    "0000000000f011010000001300000053657269616c697a65644f7665727269646573010000000050524f50200000001e",
    "00000000000000f00f010000000d000000536f75726365417373657449641b000000000000000150524f501300000011",
    "00000000000000f0020100000004000000546167731c0000000050524e54180000004d000000000000003f0009000100",
    "0a130201001f0f26000a7000000000000001454e44000000000009000000000000003c2f726f626c6f783e",
);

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

const TICK_CONTROLS_SIGNED_PAYLOAD_HEX: &str = "02000000030000000200e17a20c100000000000000000200f628204134e4473f34e4473f0200cdcc2041000000000000000001000000030000000ffffffff0000000f1000000";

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
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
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

fn curve_payload(bytes: &[u8], name: &str) -> Vec<u8> {
    let loaded = rook_formats::load(bytes).unwrap();
    loaded
        .dom
        .descendants()
        .find_map(|instance| {
            (instance.class.as_str() == "FloatCurve" && instance.name == name).then(|| {
                instance
                    .properties
                    .iter()
                    .find(|(key, _)| key.as_str() == "ValuesAndTimes")
                    .and_then(|(_, value)| match value {
                        rbx_types::Variant::BinaryString(data) => {
                            Some(AsRef::<[u8]>::as_ref(data).to_vec())
                        }
                        _ => None,
                    })
            })?
        })
        .unwrap()
}

#[test]
fn a_linear_key_stores_and_samples_the_slope_after_it_as_its_left_tangent() {
    let studio = curve_payload(&bytes_from_hex(STUDIO_RUN1_RBXM_HEX), "Studio");
    let rt = Runtime::new(writeback_fixture().0, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local source = Instance.new("FloatCurve")
        source.Name = "Scripted"
        source.Parent = workspace
        source:SetKeys({
            FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Cubic),
            FloatCurveKey.new(1, 2, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(2, 3, Enum.KeyInterpolationMode.Cubic),
        })
        print(source:GetValueAtTime(0.5), source:Clone():GetValueAtTime(0.5))
        print(source:GetKeyAtIndex(2).LeftTangent)
        "#,
        None,
    )
    .unwrap();
    let out = crate::tests::finish(&rt, 0);
    let linear_left = |payload: &[u8]| payload[28..32].to_vec();
    assert_eq!(linear_left(&studio), 1.0f32.to_le_bytes());
    assert_eq!(
        linear_left(&stored_curve_payload(&rt, "Scripted")),
        linear_left(&studio)
    );
    assert_eq!(out, ["1.375 1.375", "nil"]);
}

#[test]
fn float_curve_studio_run1_file_matches_studio_rows() {
    let bytes = bytes_from_hex(STUDIO_RUN1_RBXM_HEX);
    assert_eq!(
        sha256_hex(&bytes),
        "dd225f82c41f6fa61dca18d3419b5775e9469e2979b266bef3878438b324df20"
    );
    let rt = studio_runtime(&bytes);
    let source = report_script("workspace.CurveFixtures", &["Empty", "Studio", "Single"]);
    rt.run_source("Workspace.Script", &source, None).unwrap();
    let out = crate::tests::finish(&rt, 0);
    assert_eq!(
        out,
        [
            "studio loaded Empty 0 0  nil nil nil nil nil nil nil",
            "studio loaded Empty-clone 0 0  nil nil nil nil nil nil nil",
            "studio loaded Studio 3 3 0:1:Constant:0:nil 1:2:Linear:nil:nil 2:3:Cubic:-1:4 1 1 1 2 2.5 3 3",
            "studio loaded Studio-clone 3 3 0:1:Constant:0:nil 1:2:Linear:nil:nil 2:3:Cubic:-1:4 1 1 1 2 2.5 3 3",
            "studio loaded Single 1 1 0.5:7:Cubic:nil:nil 7 7 7 7 7 7 7",
            "studio loaded Single-clone 1 1 0.5:7:Cubic:nil:nil 7 7 7 7 7 7 7",
        ]
    );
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
    let out = crate::tests::finish(&rt, 0);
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

    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
fn float_curve_values_and_times_decoder_rejects_malformed_input() {
    use crate::api::methods::animation::float_curve::decode_values_and_times;

    assert_eq!(
        decode_values_and_times(DEFAULT_CURVE_BYTES),
        Some(Vec::new())
    );
    let run1 = bytes_from_hex(STUDIO_RUN1_RBXM_HEX);
    let studio = curve_payload(&run1, "Studio");
    let single = curve_payload(&run1, "Single");
    assert_eq!(decode_values_and_times(&studio).unwrap().len(), 3);
    assert_eq!(decode_values_and_times(&single).unwrap().len(), 1);
    for cut in 0..studio.len() {
        assert!(
            decode_values_and_times(&studio[..cut]).is_none(),
            "accepted truncated length {cut}"
        );
    }

    let mut unknown_version = studio.clone();
    unknown_version[0..4].copy_from_slice(&3u32.to_le_bytes());
    assert!(decode_values_and_times(&unknown_version).is_none());

    let mut unknown_interpolation = studio.clone();
    unknown_interpolation[8] = 3;
    assert!(decode_values_and_times(&unknown_interpolation).is_none());

    let mut unknown_flags = studio.clone();
    unknown_flags[9] = 4;
    assert!(decode_values_and_times(&unknown_flags).is_none());

    let mut unknown_trailer = single.clone();
    unknown_trailer[22..26].copy_from_slice(&2u32.to_le_bytes());
    assert!(decode_values_and_times(&unknown_trailer).is_none());

    let mut wrong_time_count = single;
    wrong_time_count[26..30].copy_from_slice(&2u32.to_le_bytes());
    assert!(decode_values_and_times(&wrong_time_count).is_none());

    let mut oversized_count = studio.clone();
    oversized_count[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode_values_and_times(&oversized_count).is_none());

    let mut trailing = studio.clone();
    trailing.push(0);
    assert!(decode_values_and_times(&trailing).is_none());

    let mut invalid_second_record = studio;
    invalid_second_record[22] = 7;
    assert!(decode_values_and_times(&invalid_second_record).is_none());
}

fn writeback_fixture() -> (Dom, Vec<InstanceId>) {
    curve_source(&[
        ("Life", Some(OPAQUE_CURVE_BYTES)),
        ("Opaque", Some(OPAQUE_CURVE_BYTES)),
    ])
}

#[test]
fn float_curve_writeback_insert_change_remove_and_clear() {
    let (source, roots) = writeback_fixture();
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        local a = FloatCurveKey.new(1, 10, Enum.KeyInterpolationMode.Linear)
        local r = c:InsertKey(a)
        print("insert", r[1], r[2], c.Length)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["insert true 0 1"]);
    assert_eq!(
        stored_curve_payload(&rt, "Life"),
        writeback_payload(&[(1, 0, 10.0, 0.0, 0.0, 2400)])
    );
    assert_eq!(stored_curve_payload(&rt, "Opaque"), OPAQUE_CURVE_BYTES);

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        local k = FloatCurveKey.new(0.5, 5, Enum.KeyInterpolationMode.Cubic)
        k.LeftTangent = 1.25
        k.RightTangent = -2
        local r = c:InsertKey(k)
        print("insert cubic", r[1], r[2], c.Length)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["insert cubic true 0 2"]);
    assert_eq!(
        stored_curve_payload(&rt, "Life"),
        writeback_payload(&[(2, 3, 5.0, 1.25, -2.0, 1200), (1, 0, 10.0, 0.0, 0.0, 2400),])
    );

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        local k = FloatCurveKey.new(0.5, 7, Enum.KeyInterpolationMode.Constant)
        k.LeftTangent = 3
        local r = c:InsertKey(k)
        print("change", r[1], r[2], c.Length, c:GetKeyAtIndex(1).Value)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["change false 0 2 7"]);
    let changed = writeback_payload(&[(0, 1, 7.0, 3.0, 0.0, 1200), (1, 0, 10.0, 0.0, 0.0, 2400)]);
    assert_eq!(stored_curve_payload(&rt, "Life"), changed);

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        print("noop", c:RemoveKeyAtIndex(5), c:RemoveKeyAtIndex(1, 0))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["noop 0 0"]);
    assert_eq!(stored_curve_payload(&rt, "Life"), changed);

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        print("remove", c:RemoveKeyAtIndex(1), c.Length, c:GetKeyAtIndex(1).Time)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["remove 1 1 1"]);
    assert_eq!(
        stored_curve_payload(&rt, "Life"),
        writeback_payload(&[(1, 0, 10.0, 0.0, 0.0, 2400)])
    );

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        print("remove all", c:RemoveKeyAtIndex(1, 5), c.Length)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["remove all 1 0"]);
    assert_eq!(stored_curve_payload(&rt, "Life"), DEFAULT_CURVE_BYTES);

    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        c:InsertKey(FloatCurveKey.new(2, 9, Enum.KeyInterpolationMode.Linear))
        print("refill", c.Length, c:GetValueAtTime(2))
        print("clear", c:SetKeys({}), c.Length, #c:GetKeys())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), ["refill 1 9", "clear 0 0 0"]);
    assert_eq!(stored_curve_payload(&rt, "Life"), DEFAULT_CURVE_BYTES);
    assert_eq!(stored_curve_payload(&rt, "Opaque"), OPAQUE_CURVE_BYTES);
}

#[test]
fn float_curve_encode_matches_measured_studio_payloads() {
    use crate::api::methods::animation::float_curve::{
        decode_values_and_times, encode_values_and_times,
    };

    let run1 = bytes_from_hex(STUDIO_RUN1_RBXM_HEX);
    for name in ["Empty", "Studio", "Single"] {
        let payload = curve_payload(&run1, name);
        let keys = decode_values_and_times(&payload).unwrap();
        assert_eq!(
            encode_values_and_times(&keys).unwrap(),
            payload,
            "run1 {name}"
        );
    }
    let samples = bytes_from_hex(STUDIO_SAMPLES_RBXM_HEX);
    for name in ["Empty", "Cubic1", "Cubic2", "Cubic3", "Cubic4", "Cubic5"] {
        let payload = curve_payload(&samples, name);
        let keys = decode_values_and_times(&payload).unwrap();
        assert_eq!(
            encode_values_and_times(&keys).unwrap(),
            payload,
            "samples {name}"
        );
    }
    assert_eq!(encode_values_and_times(&[]).unwrap(), DEFAULT_CURVE_BYTES);
}

#[test]
fn float_curve_writeback_preserves_hidden_tangents_and_clone_isolation() {
    use crate::api::methods::animation::float_curve::decode_values_and_times;

    let samples = bytes_from_hex(STUDIO_SAMPLES_RBXM_HEX);
    let original = curve_payload(&samples, "Cubic5");
    let rt = studio_runtime(&samples);
    rt.run_source(
        "Workspace.Script",
        r#"
        local fixtures = workspace.CurveFixtures
        local c = fixtures.Cubic5
        local r = c:InsertKey(FloatCurveKey.new(3, 2, Enum.KeyInterpolationMode.Cubic))
        print("edit", r[1], r[2], c.Length, c:GetValueAtTime(1))
        local copy = c:Clone()
        copy.Name = "Cubic5Clone"
        copy.Parent = fixtures
        print("clone", copy.Length, copy:GetKeyAtIndex(2).Time, copy:GetValueAtTime(1))
        c:RemoveKeyAtIndex(4)
        print("isolated", c.Length, copy.Length, c:GetValueAtTime(1))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        crate::tests::finish(&rt, 0),
        [
            "edit true 2 4 -2.4370055198669434",
            "clone 4 2.375 -2.4370055198669434",
            "isolated 3 4 -2.4370055198669434",
        ]
    );
    let edited = stored_curve_payload(&rt, "Cubic5");
    let clone = stored_curve_payload(&rt, "Cubic5Clone");
    assert_ne!(edited, original);
    assert_ne!(edited, clone);
    let edited_keys = decode_values_and_times(&edited).unwrap();
    let clone_keys = decode_values_and_times(&clone).unwrap();
    assert_eq!(edited_keys.len(), 3);
    assert_eq!(clone_keys.len(), 4);
    assert_eq!(edited_keys[1].time, 2.375);
    assert_eq!(edited_keys[1].left_tangent, None);
    assert_eq!(edited_keys[1].right_tangent, None);
    assert_eq!(
        edited_keys[1].sampling_left_tangent,
        Some(1.3429118394851685)
    );
    assert_eq!(
        edited_keys[1].sampling_right_tangent,
        Some(1.3429118394851685)
    );
    assert_eq!(
        clone_keys[1].sampling_left_tangent,
        Some(1.3429118394851685)
    );
    assert_eq!(
        clone_keys[1].sampling_right_tangent,
        Some(1.3429118394851685)
    );
    assert_eq!(clone_keys[2].time, 3.0);
    assert_eq!(clone_keys[2].left_tangent, None);
    assert_eq!(clone_keys[2].right_tangent, None);
    assert_eq!(clone_keys[2].sampling_left_tangent, Some(0.0));
    assert_eq!(clone_keys[2].sampling_right_tangent, Some(0.0));
}

#[test]
fn float_curve_scripted_keys_match_grounded_studio_bytes_without_automatic_tangents() {
    let (source, roots) = curve_source(&[
        ("Single", None),
        ("Cubic1", None),
        ("Cubic4", None),
        ("Studio", None),
    ]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local f = workspace.CurveFixtures
        f.Single:SetKeys({ FloatCurveKey.new(0.5, 7, Enum.KeyInterpolationMode.Cubic) })
        f.Cubic1:SetKeys({ FloatCurveKey.new(0.125, -3.25, Enum.KeyInterpolationMode.Cubic) })
        local k = FloatCurveKey.new(0.125, -3.25, Enum.KeyInterpolationMode.Cubic)
        k.LeftTangent = 1.75
        k.RightTangent = -5.5
        f.Cubic4:SetKeys({ k })
        local constant = FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Constant)
        constant.LeftTangent = 5
        local linear = FloatCurveKey.new(1, 2, Enum.KeyInterpolationMode.Linear)
        linear.LeftTangent = -3
        local cubic = FloatCurveKey.new(2, 3, Enum.KeyInterpolationMode.Cubic)
        cubic.LeftTangent = -1
        cubic.RightTangent = 4
        f.Studio:SetKeys({ cubic, linear, constant })
        "#,
        None,
    )
    .unwrap();
    assert!(crate::tests::finish(&rt, 0).is_empty());
    let run1 = bytes_from_hex(STUDIO_RUN1_RBXM_HEX);
    let samples = bytes_from_hex(STUDIO_SAMPLES_RBXM_HEX);
    assert_eq!(
        stored_curve_payload(&rt, "Single"),
        curve_payload(&run1, "Single")
    );
    assert_eq!(
        stored_curve_payload(&rt, "Cubic1"),
        curve_payload(&samples, "Cubic1")
    );
    assert_eq!(
        stored_curve_payload(&rt, "Cubic4"),
        curve_payload(&samples, "Cubic4")
    );
    assert_eq!(
        stored_curve_payload(&rt, "Studio"),
        writeback_payload(&[
            (0, 1, 1.0, 5.0, 0.0, 0),
            (1, 1, 2.0, -3.0, 0.0, 2400),
            (2, 3, 3.0, -1.0, 4.0, 4800),
        ])
    );
}

#[test]
fn float_curve_writeback_rejects_unrepresentable_scripted_keys_atomically() {
    use crate::api::methods::animation::float_curve::{
        decode_values_and_times, encode_values_and_times,
    };
    use crate::types::float_curve::{FloatKey, interpolation_value};

    let (source, roots) = curve_source(&[
        ("Read", Some(OPAQUE_CURVE_BYTES)),
        ("InfiniteValue", Some(OPAQUE_CURVE_BYTES)),
        ("NanValue", Some(OPAQUE_CURVE_BYTES)),
        ("OverflowValue", Some(OPAQUE_CURVE_BYTES)),
        ("NanTangent", Some(OPAQUE_CURVE_BYTES)),
        ("OverflowTangent", Some(OPAQUE_CURVE_BYTES)),
    ]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local f = workspace.CurveFixtures
        local read = f.Read
        local ok1 = pcall(function() return read:GetKeyAtIndex(1) end)
        local ok2 = pcall(function() return read:InsertKey(5) end)
        local ok3 = pcall(function() return read:SetKeys("x") end)
        print("read", read.Length, #read:GetKeys(), tostring(read:GetValueAtTime(0)), ok1, ok2, ok3, read:RemoveKeyAtIndex(1), read:RemoveKeyAtIndex(0), read:RemoveKeyAtIndex(1, 0))
        local function report(tag, curve, ok, message)
            print(tag, ok, message, curve.Length, #curve:GetKeys(), tostring(curve:GetValueAtTime(0)))
        end
        local c = f.InfiniteValue
        local ok, message = pcall(function() c:InsertKey(FloatCurveKey.new(0, 1 / 0, Enum.KeyInterpolationMode.Cubic)) end)
        report("infinite", c, ok, message)
        c = f.NanValue
        ok, message = pcall(function() c:InsertKey(FloatCurveKey.new(0, 0 / 0, Enum.KeyInterpolationMode.Cubic)) end)
        report("nan value", c, ok, message)
        c = f.OverflowValue
        ok, message = pcall(function() c:InsertKey(FloatCurveKey.new(0, 1e300, Enum.KeyInterpolationMode.Linear)) end)
        report("overflow value", c, ok, message)
        c = f.NanTangent
        local t = FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Cubic)
        t.LeftTangent = 0 / 0
        ok, message = pcall(function() c:InsertKey(t) end)
        report("nan tangent", c, ok, message)
        c = f.OverflowTangent
        t = FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Cubic)
        t.RightTangent = 1e300
        ok, message = pcall(function() c:InsertKey(t) end)
        report("overflow tangent", c, ok, message)
        "#,
        None,
    )
    .unwrap();
    let rejected_insert = [
        (
            "infinite",
            "FloatCurve:InsertKey: keys cannot be serialized",
        ),
        (
            "nan value",
            "FloatCurve:InsertKey: keys cannot be serialized",
        ),
        (
            "overflow value",
            "FloatCurve:InsertKey: keys cannot be serialized",
        ),
        (
            "nan tangent",
            "FloatCurve:InsertKey: keys cannot be serialized",
        ),
        (
            "overflow tangent",
            "FloatCurve:InsertKey: keys cannot be serialized",
        ),
    ];
    let mut expected = vec!["read 0 0 nil false false false 0 0 0".to_owned()];
    for (tag, message) in rejected_insert {
        expected.push(format!("{tag} false {message} 0 0 nil"));
    }
    assert_eq!(crate::tests::finish(&rt, 0), expected);
    for name in [
        "Read",
        "InfiniteValue",
        "NanValue",
        "OverflowValue",
        "NanTangent",
        "OverflowTangent",
    ] {
        assert_eq!(
            stored_curve_payload(&rt, name),
            OPAQUE_CURVE_BYTES,
            "{name}"
        );
    }
    let ok = FloatKey::new(0.0, 1.0, interpolation_value("Constant"));
    assert_eq!(
        encode_values_and_times(std::slice::from_ref(&ok)).unwrap(),
        writeback_payload(&[(0, 0, 1.0, 0.0, 0.0, 0)])
    );
    let mut unknown = ok;
    unknown.interpolation = 99;
    assert!(encode_values_and_times(&[unknown]).is_none());
    assert!(decode_values_and_times(OPAQUE_CURVE_BYTES).is_none());
}

#[test]
fn float_curve_tick_times_match_studio_controls() {
    expect(
        r#"
        local function summary(c)
            local rows = {}
            for _, k in c:GetKeys() do
                table.insert(rows, string.format("%.8f=%g", k.Time, k.Value))
            end
            return tostring(c.Length) .. "[" .. table.concat(rows, ",") .. "]"
        end
        for _, m in { "InsertKey", "SetKeys" } do
            for _, t in { 0.1, 0.1001, 0.1002, 0.10021, 0.1003, 0.1005, 0.101, -0.1 } do
                local c = Instance.new("FloatCurve")
                local a = FloatCurveKey.new(0.1, 1)
                c:InsertKey(a)
                local ok = pcall(function()
                    local b = FloatCurveKey.new(t, 2)
                    if m == "InsertKey" then return c:InsertKey(b) else return c:SetKeys({ a, b }) end
                end)
                print(m, string.format("%.5f", t), tostring(ok), summary(c))
                c:Destroy()
            end
        end
        "#,
        0,
        &[
            "InsertKey 0.10000 true 1[0.10000000=2]",
            "InsertKey 0.10010 true 1[0.10000000=2]",
            "InsertKey 0.10020 true 1[0.10000000=2]",
            "InsertKey 0.10021 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.10030 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.10050 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.10100 true 2[0.10000000=1,0.10083333=2]",
            "InsertKey -0.10000 true 2[-0.10000000=2,0.10000000=1]",
            "SetKeys 0.10000 true 1[0.10000000=1]",
            "SetKeys 0.10010 true 1[0.10000000=1]",
            "SetKeys 0.10020 true 1[0.10000000=1]",
            "SetKeys 0.10021 true 1[0.10000000=1]",
            "SetKeys 0.10030 true 1[0.10000000=1]",
            "SetKeys 0.10050 true 2[0.10000000=1,0.10041667=2]",
            "SetKeys 0.10100 true 2[0.10000000=1,0.10083333=2]",
            "SetKeys -0.10000 true 2[-0.10000000=2,0.10000000=1]",
        ],
    );
}

#[test]
fn float_curve_tick_edges_match_studio_controls() {
    expect(
        r#"
        local function summary(c)
            local rows = {}
            for _, k in c:GetKeys() do
                table.insert(rows, string.format("%.8f=%g", k.Time, k.Value))
            end
            return tostring(c.Length) .. "[" .. table.concat(rows, ",") .. "]"
        end
        for _, m in { "InsertKey", "SetKeys" } do
            for _, t in { 0.0994, 0.0996, 0.0998, 0.1004, 0.10041, 0.10041666667, 0.10042, 0.10065, 0.1008, 0.1012, -0.1003 } do
                local c = Instance.new("FloatCurve")
                local a = FloatCurveKey.new(0.1, 1)
                c:InsertKey(a)
                local ok = pcall(function()
                    local b = FloatCurveKey.new(t, 2)
                    if m == "InsertKey" then return c:InsertKey(b) else return c:SetKeys({ a, b }) end
                end)
                print(m, string.format("%.9f", t), tostring(ok), summary(c))
                c:Destroy()
            end
        end
        "#,
        0,
        &[
            "InsertKey 0.099400000 true 2[0.09958334=2,0.10000000=1]",
            "InsertKey 0.099600000 true 2[0.09958334=2,0.10000000=1]",
            "InsertKey 0.099800000 true 1[0.10000000=2]",
            "InsertKey 0.100400000 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.100410000 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.100416667 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.100420000 true 2[0.10000000=1,0.10041667=2]",
            "InsertKey 0.100650000 true 2[0.10000000=1,0.10083333=2]",
            "InsertKey 0.100800000 true 2[0.10000000=1,0.10083333=2]",
            "InsertKey 0.101200000 true 2[0.10000000=1,0.10125000=2]",
            "InsertKey -0.100300000 true 2[-0.10041667=2,0.10000000=1]",
            "SetKeys 0.099400000 true 2[0.09958334=2,0.10000000=1]",
            "SetKeys 0.099600000 true 1[0.09958334=2]",
            "SetKeys 0.099800000 true 1[0.10000000=2]",
            "SetKeys 0.100400000 true 1[0.10000000=1]",
            "SetKeys 0.100410000 true 1[0.10000000=1]",
            "SetKeys 0.100416667 true 1[0.10000000=1]",
            "SetKeys 0.100420000 true 2[0.10000000=1,0.10041667=2]",
            "SetKeys 0.100650000 true 2[0.10000000=1,0.10083333=2]",
            "SetKeys 0.100800000 true 2[0.10000000=1,0.10083333=2]",
            "SetKeys 0.101200000 true 2[0.10000000=1,0.10125000=2]",
            "SetKeys -0.100300000 true 2[-0.10041667=2,0.10000000=1]",
        ],
    );
}

#[test]
fn float_curve_quantizes_and_writes_signed_ticks_with_reload_controls() {
    let (source, roots) = curve_source(&[
        ("Life", Some(OPAQUE_CURVE_BYTES)),
        ("Opaque", Some(OPAQUE_CURVE_BYTES)),
    ]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Life
        local a = FloatCurveKey.new(0.1, 1, Enum.KeyInterpolationMode.Linear)
        local r1 = c:InsertKey(a)
        local r2 = c:InsertKey(FloatCurveKey.new(0.1001, 2, Enum.KeyInterpolationMode.Linear))
        print("same tick", r1[1], r1[2], r2[1], r2[2], c.Length, string.format("%.8f", c:GetKeyAtIndex(1).Time), c:GetKeyAtIndex(1).Value)
        print("set close", c:SetKeys({ a, FloatCurveKey.new(0.1001, 3, Enum.KeyInterpolationMode.Linear) }), c.Length, c:GetKeyAtIndex(1).Value)
        print("set next", c:SetKeys({ a, FloatCurveKey.new(0.1005, 4, Enum.KeyInterpolationMode.Linear) }), c.Length, string.format("%.8f", c:GetKeyAtIndex(2).Time))
        local r3 = c:InsertKey(FloatCurveKey.new(-0.1003, 5, Enum.KeyInterpolationMode.Linear))
        print("negative", r3[1], r3[2], c.Length, string.format("%.8f", c:GetKeyAtIndex(1).Time))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        crate::tests::finish(&rt, 0),
        [
            "same tick true 0 false 0 1 0.10000000 2",
            "set close 1 1 1",
            "set next 2 2 0.10041667",
            "negative true 0 3 -0.10041667",
        ]
    );
    let written = writeback_payload(&[
        (
            1,
            0,
            5.0,
            (1.0 - 5.0) / (240.0 / 2400.0 + 241.0 / 2400.0),
            0.0,
            -241,
        ),
        (
            1,
            0,
            1.0,
            (4.0 - 1.0) / (241.0 / 2400.0 - 240.0 / 2400.0),
            0.0,
            240,
        ),
        (1, 0, 4.0, 0.0, 0.0, 241),
    ]);
    assert_eq!(stored_curve_payload(&rt, "Life"), written);
    assert_eq!(stored_curve_payload(&rt, "Opaque"), OPAQUE_CURVE_BYTES);
    for format in [Format::Binary, Format::Xml] {
        let reloaded = reloaded_runtime(&rt, format);
        assert_eq!(
            stored_curve_payload(&reloaded, "Life"),
            written,
            "{format:?}"
        );
        assert_eq!(
            stored_curve_payload(&reloaded, "Opaque"),
            OPAQUE_CURVE_BYTES,
            "{format:?}"
        );
        reloaded
            .run_source(
                "Workspace.Script",
                r#"
                local c = workspace.CurveFixtures.Life
                local rows = {}
                for _, k in c:GetKeys() do
                    table.insert(rows, string.format("%.8f=%g", k.Time, k.Value))
                end
                print("reloaded", c.Length, table.concat(rows, ","), string.format("%.8f", c:GetValueAtTime(c:GetKeyAtIndex(2).Time)))
                "#,
                None,
            )
            .unwrap();
        assert_eq!(
            crate::tests::finish(&reloaded, 0),
            ["reloaded 3 -0.10041667=5,0.10000000=1,0.10041667=4 1.00000000"],
            "{format:?}"
        );
    }
}

#[test]
fn float_curve_signed_studio_file_round_trips_measured_bytes() {
    use crate::api::methods::animation::float_curve::{
        decode_values_and_times, encode_values_and_times,
    };

    let bytes = bytes_from_hex(TICK_CONTROLS_SIGNED_RBXM_HEX);
    assert_eq!(
        sha256_hex(&bytes),
        "b7e5f7f9c5dea640e3d72c93ad941ff807790217105c06469c80a8a58874c23e"
    );
    let payload = curve_payload(&bytes, "Instance");
    assert_eq!(payload, bytes_from_hex(TICK_CONTROLS_SIGNED_PAYLOAD_HEX));
    let keys = decode_values_and_times(&payload).unwrap();
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[0].value, -10.03f32 as f64);
    assert_eq!(keys[1].value, 10.01f32 as f64);
    assert_eq!(keys[2].value, 10.05f32 as f64);
    assert_eq!(encode_values_and_times(&keys).unwrap(), payload);

    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
fn float_curve_writeback_rejects_removal_leaving_unrepresentable_loaded_key() {
    let payload = writeback_payload(&[(1, 0, 1.0, 0.0, 0.0, 0), (1, 0, f32::NAN, 0.0, 0.0, 2400)]);
    let (source, roots) = curve_source(&[("Loaded", Some(payload.as_slice()))]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    assert_eq!(stored_curve_payload(&rt, "Loaded"), payload);
    rt.run_source(
        "Workspace.Script",
        r#"
        local c = workspace.CurveFixtures.Loaded
        local ok, message = pcall(function() return c:RemoveKeyAtIndex(1) end)
        print("remove leaving nan", ok, message, c.Length, c:GetKeyAtIndex(1).Value)
        print("remove nan", c:RemoveKeyAtIndex(2), c.Length, c:GetValueAtTime(1))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        crate::tests::finish(&rt, 0),
        [
            "remove leaving nan false FloatCurve:RemoveKeyAtIndex: keys cannot be serialized 2 1",
            "remove nan 1 1 1",
        ]
    );
    assert_eq!(
        stored_curve_payload(&rt, "Loaded"),
        writeback_payload(&[(1, 0, 1.0, 0.0, 0.0, 0)])
    );
    let reloaded = reloaded_runtime(&rt, Format::Binary);
    assert_eq!(
        stored_curve_payload(&reloaded, "Loaded"),
        writeback_payload(&[(1, 0, 1.0, 0.0, 0.0, 0)])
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
    assert_eq!(crate::tests::finish(&rt, 0), ["setup true 2 3 true 0 1"]);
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
        let reloaded = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
            crate::tests::finish(&reloaded, 0),
            expected_rows,
            "{format:?}"
        );
    }

    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source("Workspace.Script", setup, None).unwrap();
    let _ = crate::tests::finish(&rt, 0);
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

#[test]
fn float_curve_scripted_keys_clone_isolation() {
    let (source, roots) = curve_source(&[("Origin", None)]);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local f = workspace.CurveFixtures
        local origin = f.Origin
        local k = FloatCurveKey.new(0.25, -2, Enum.KeyInterpolationMode.Cubic)
        k.LeftTangent = 1.5
        k.RightTangent = -0.5
        origin:SetKeys({ k, FloatCurveKey.new(1, 4, Enum.KeyInterpolationMode.Linear) })
        local copy = origin:Clone()
        copy.Name = "Copy"
        copy.Parent = f
        print("before", origin.Length, copy.Length, origin:GetValueAtTime(0.25), copy:GetValueAtTime(0.25))
        origin:InsertKey(FloatCurveKey.new(2, 8, Enum.KeyInterpolationMode.Linear))
        copy:RemoveKeyAtIndex(2)
        print("isolated", origin.Length, copy.Length, origin:GetValueAtTime(2), copy:GetValueAtTime(1.25))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        crate::tests::finish(&rt, 0),
        ["before 2 2 -2 -2", "isolated 3 1 8 -2"]
    );
    assert_eq!(
        stored_curve_payload(&rt, "Origin"),
        writeback_payload(&[
            (2, 3, -2.0, 1.5, -0.5, 600),
            (1, 0, 4.0, 4.0, 0.0, 2400),
            (1, 0, 8.0, 0.0, 0.0, 4800),
        ])
    );
    assert_eq!(
        stored_curve_payload(&rt, "Copy"),
        writeback_payload(&[(2, 3, -2.0, 1.5, -0.5, 600)])
    );
}

#[test]
#[ignore = "writes deterministic FloatCurve writeback fixture files"]
#[expect(
    clippy::disallowed_methods,
    reason = "explicit fixture writer, as in rook-formats synthetic_places"
)]
fn float_curve_write_writeback_fixture() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("ROOK_FLOAT_WRITEBACK_DIR")
            .expect("set ROOK_FLOAT_WRITEBACK_DIR to the output directory"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let samples = bytes_from_hex(STUDIO_SAMPLES_RBXM_HEX);
    let hidden = curve_payload(&samples, "Cubic5");
    let entries = [
        ("Inserted", None),
        ("Replaced", None),
        ("Removed", None),
        ("Cleared", None),
        ("Hidden", Some(hidden.as_slice())),
    ];
    let (source, roots) = curve_source(&entries);
    let rt = saved_runtime(&source, &roots, Format::Binary);
    rt.run_source(
        "Workspace.Script",
        r#"
        local f = workspace.CurveFixtures
        local inserted = f.Inserted
        inserted:InsertKey(FloatCurveKey.new(0.5, 4, Enum.KeyInterpolationMode.Linear))
        local k = FloatCurveKey.new(0.25, -2, Enum.KeyInterpolationMode.Cubic)
        k.LeftTangent = 1.5
        k.RightTangent = -0.5
        inserted:InsertKey(k)
        local replaced = f.Replaced
        replaced:InsertKey(FloatCurveKey.new(0.5, 1, Enum.KeyInterpolationMode.Cubic))
        local ck = FloatCurveKey.new(0.5, 3, Enum.KeyInterpolationMode.Cubic)
        ck.LeftTangent = 2
        ck.RightTangent = -1
        replaced:InsertKey(ck)
        local removed = f.Removed
        removed:SetKeys({
            FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Constant),
            FloatCurveKey.new(1, 2, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(2, 4, Enum.KeyInterpolationMode.Cubic),
        })
        removed:RemoveKeyAtIndex(2)
        local cleared = f.Cleared
        cleared:SetKeys({ FloatCurveKey.new(1, 5, Enum.KeyInterpolationMode.Linear) })
        cleared:SetKeys({})
        f.Hidden:InsertKey(FloatCurveKey.new(3, 2, Enum.KeyInterpolationMode.Cubic))
        "#,
        None,
    )
    .unwrap();
    let setup_out = crate::tests::finish(&rt, 0);
    assert!(setup_out.is_empty(), "{setup_out:?}");
    let workspace = rt.world().dom.find_service("Workspace").unwrap();
    let weak = rook_formats::from_dom(&rt.world().dom, &[workspace]);
    let report = r#"
        local function report(name)
            local c = workspace.CurveFixtures[name]
            local keys = c:GetKeys()
            local parts = {}
            for i, k in ipairs(keys) do
                parts[i] = table.concat({
                    tostring(k.Time),
                    tostring(k.Value),
                    k.Interpolation.Name,
                    tostring(k.LeftTangent),
                    tostring(k.RightTangent),
                }, ":")
            end
            local samples = {}
            for _, t in ipairs({ -1, 0, 0.25, 0.5, 1, 1.5, 2, 3, 6 }) do
                samples[#samples + 1] = tostring(c:GetValueAtTime(t))
            end
            print("row", name, c.Length, #keys, table.concat(parts, " "), table.concat(samples, " "))
        end
        for _, name in ipairs({ "Inserted", "Replaced", "Removed", "Cleared", "Hidden" }) do
            report(name)
        end
    "#;
    let names = ["Inserted", "Replaced", "Removed", "Cleared", "Hidden"];
    let mut expected = Vec::new();
    for name in names {
        let id = curve_id(&rt.world().dom, name);
        let bytes = rt
            .world()
            .dom
            .binary_property(id, "ValuesAndTimes")
            .unwrap();
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        expected.push(format!("payload {name} {hex}"));
    }
    let mut rows = None;
    for (format, file) in [
        (Format::Binary, "writeback-curves.rbxl"),
        (Format::Xml, "writeback-curves.rbxlx"),
    ] {
        let bytes = rook_formats::save(&weak, format).unwrap();
        std::fs::write(dir.join(file), &bytes).unwrap();
        let loaded = rook_formats::load(&bytes).unwrap();
        let mut dom = Dom::new();
        let root = dom.root();
        rook_formats::into_dom(loaded.dom, &mut dom, root);
        let reloaded = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        reloaded
            .run_source("Workspace.Script", report, None)
            .unwrap();
        let out = crate::tests::finish(&reloaded, 0);
        assert_eq!(rows.get_or_insert_with(|| out.clone()), &out, "{format:?}");
    }
    expected.extend(rows.unwrap());
    std::fs::write(dir.join("expected.txt"), expected.join("\n") + "\n").unwrap();
}

#[test]
fn float_curve_nonfinite_key_times_survive_a_clone() {
    expect(
        r#"
        local curve = Instance.new("FloatCurve")
        curve:SetKeys({
            FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(2, 4, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(0 / 0, 9),
        })
        curve:InsertKey(FloatCurveKey.new(math.huge, 7))
        local function times(c)
            local out = {}
            for i, key in c:GetKeys() do out[i] = tostring(key.Time) end
            return table.concat(out, " ")
        end
        print(times(curve))
        print(times(curve:Clone()) == times(curve))
        "#,
        0,
        &["0 2 0 894784.875", "true"],
    );
}
