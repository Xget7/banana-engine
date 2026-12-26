use crate::Runtime;
use crate::characters_area::AT;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use crate::types::float_curve::interpolation_value;
use crate::types::value_curve::ValueKey;
use rook_dom::Dom;
use rook_types::{UDim2, Value, Vector3};

fn key(time: f64, value: Value, mode: &str) -> ValueKey {
    ValueKey {
        time,
        value: Some(value),
        interpolation: interpolation_value(mode),
        left_tangent: None,
        right_tangent: None,
    }
}

fn nil_key(time: f64) -> ValueKey {
    ValueKey {
        time,
        value: None,
        interpolation: interpolation_value("Constant"),
        left_tangent: None,
        right_tangent: None,
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    let id = rook_reflection::database()
        .enum_by_name(enum_name)
        .unwrap()
        .id;
    Value::EnumItem {
        enum_type: enum_name.to_owned(),
        value: rook_reflection::enum_item_value(id, item).unwrap(),
    }
}

fn expect_typed(curves: &[(&str, Vec<ValueKey>)], source: &str, lines: &[&str]) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    for (name, keys) in curves {
        let workspace = rt.world_mut().dom.get_service("Workspace").unwrap();
        let curve = rt.world_mut().dom.create_by_name("ValueCurve").unwrap();
        rt.world_mut()
            .dom
            .set_name(curve, (*name).to_owned())
            .unwrap();
        rt.world_mut()
            .dom
            .set_parent(curve, Some(workspace))
            .unwrap();
        rt.world_mut().area[AT]
            .value_curves
            .keep(curve, keys.clone());
    }
    rt.run_source("Workspace.Script", source, None).unwrap();
    let out = crate::tests::finish(&rt, 0);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn value_curve_key_datatype() {
    expect(
        r#"
        local key = ValueCurveKey.new(1, 2)
        local function status(f) return (pcall(f)) end
        print("new", key.Time, key.Value, key.Interpolation, key.LeftTangent, key.RightTangent)
        print("type", typeof(key), key == ValueCurveKey.new(1, 2))
        local linear = ValueCurveKey.new(1, 2, Enum.KeyInterpolationMode.Linear)
        print("linear", linear.Interpolation)
        print("right on linear", status(function() linear.RightTangent = 1 end))
        linear.LeftTangent = 3
        print("left on linear", linear.LeftTangent)
        linear.Interpolation = Enum.KeyInterpolationMode.Cubic
        linear.RightTangent = 4
        print("cubic", linear.RightTangent)
        linear.Interpolation = Enum.KeyInterpolationMode.Constant
        print("cleared", linear.RightTangent)
        print("bad mode", status(function() linear.Interpolation = 5 end))
        print("bad member", status(function() return linear.Weight end))
        print("value set", status(function() linear.Value = "x" end), linear.Value)
        print("value refused", status(function() linear.Value = {} end), linear.Value)
        print(
            "values",
            typeof(ValueCurveKey.new(0, Vector3.new()).Value),
            typeof(ValueCurveKey.new(0, Color3.new()).Value),
            typeof(ValueCurveKey.new(0, Enum.Material.Wood).Value),
            typeof(ValueCurveKey.new(0).Value)
        )
        print("bad value", status(function() ValueCurveKey.new(0, {}) end))
        "#,
        0,
        &[
            "new 1 2 Enum.KeyInterpolationMode.Constant nil nil",
            "type ValueCurveKey true",
            "linear Enum.KeyInterpolationMode.Linear",
            "right on linear false",
            "left on linear 3",
            "cubic 4",
            "cleared nil",
            "bad mode false",
            "bad member false",
            "value set true x",
            "value refused false x",
            "values Vector3 Color3 EnumItem nil",
            "bad value false",
        ],
    );
}

#[test]
fn value_curve_fresh_default_refuses_keys() {
    expect(
        r#"
        local c = Instance.new("ValueCurve")
        local function pair(result)
            return #result .. " " .. tostring(result[1]) .. "/" .. tostring(result[2])
        end
        print("empty", c.Length, c.ValueType, #c:GetKeys())
        local wrote, write_message = pcall(function() c.ValueType = "number" end)
        print("type write", wrote, write_message)
        for i = 0, 3 do
            local k = c:GetKeyAtIndex(i)
            print("empty key", i, k.Time, k.Value, k.Interpolation)
        end
        print("insert value", pair(c:InsertKeyValue(0, 2, Enum.KeyInterpolationMode.Linear)))
        print("insert key", pair(c:InsertKey(ValueCurveKey.new(2, 6, Enum.KeyInterpolationMode.Linear))))
        print("filled", c.Length, c.ValueType, #c:GetKeys())
        local indices = c:GetKeyIndicesAtTime(1)
        print("indices", indices[1], indices[2])
        for _, t in { -1, 0, 1, 2, 3 } do
            print("sample", t, c:GetValueAtTime(t))
        end
        local ok, message = pcall(function() return c:GetValueAtTime("invalid") end)
        print("invalid", ok, message)
        local key = c:GetKeyAtIndex(1)
        print("at index", key.Time, key.Value, key.Interpolation)
        print("remove", c:RemoveKeyAtIndex(2), c.Length)
        print("set", c:SetKeys({
            ValueCurveKey.new(2, 6),
            ValueCurveKey.new(0, 2, Enum.KeyInterpolationMode.Linear),
        }), c.Length, c.ValueType)
        print("after set", c:GetKeyAtIndex(1).Time, c:GetValueAtTime(1))
        "#,
        0,
        &[
            "empty 0 nil 0",
            "type write false Unable to assign property ValueType. Property is read only",
            "empty key 0 0 nil Enum.KeyInterpolationMode.Constant",
            "empty key 1 0 nil Enum.KeyInterpolationMode.Constant",
            "empty key 2 0 nil Enum.KeyInterpolationMode.Constant",
            "empty key 3 0 nil Enum.KeyInterpolationMode.Constant",
            "insert value 0 nil/nil",
            "insert key 0 nil/nil",
            "filled 0 nil 0",
            "indices nil nil",
            "sample -1 nil",
            "sample 0 nil",
            "sample 1 nil",
            "sample 2 nil",
            "sample 3 nil",
            "invalid false Unable to cast string to float",
            "at index 0 nil Enum.KeyInterpolationMode.Constant",
            "remove 0 0",
            "set 0 0 nil",
            "after set 0 nil",
        ],
    );
}

#[test]
fn value_curve_keys_order_and_length() {
    expect_typed(
        &[("Typed", vec![key(4.0, Value::Float64(40.0), "Constant")])],
        r#"
        local c = workspace.Typed
        local r1 = c:InsertKey(ValueCurveKey.new(2, 20))
        print("insert first", r1[1], r1[2], c.Length)
        local r2 = c:InsertKey(ValueCurveKey.new(0, 0))
        print("insert before", r2[1], r2[2], c.Length)
        local r3 = c:InsertKey(ValueCurveKey.new(1, 10, Enum.KeyInterpolationMode.Linear))
        print("insert middle", r3[1], r3[2], c.Length)
        local r4 = c:InsertKey(ValueCurveKey.new(1, 11))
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
        print("remove rest", c:RemoveKeyAtIndex(1, 5), c.Length, #c:GetKeys(), c.ValueType)
        print("reinsert after clear", #c:InsertKey(ValueCurveKey.new(0, 1)), c.Length)
        "#,
        &[
            "insert first true 1 2",
            "insert before true 1 3",
            "insert middle true 2 4",
            "replace false 2 4 11",
            "order 0,1,2,4",
            "copy 20",
            "remove two 2 2 0",
            "remove past end 0 2",
            "remove zero count 0 2",
            "remove rest 2 0 0 nil",
            "reinsert after clear 0 0",
        ],
    );
}

#[test]
fn value_curve_typed_set_keys_keeps_working() {
    expect_typed(
        &[("Typed", vec![key(4.0, Value::Float64(40.0), "Constant")])],
        r#"
        local c = workspace.Typed
        print("seed", c.Length, c.ValueType)
        print("set", c:SetKeys({
            ValueCurveKey.new(2, 6),
            ValueCurveKey.new(0, 2, Enum.KeyInterpolationMode.Linear),
        }), c.Length, c.ValueType)
        print("sample", c:GetValueAtTime(1))
        print("clear", c:SetKeys({}), c.Length, c.ValueType)
        print("reinsert", #c:InsertKeyValue(0, 7, Enum.KeyInterpolationMode.Linear), c.Length)
        "#,
        &[
            "seed 1 number",
            "set 2 2 number",
            "sample 4",
            "clear 0 0 nil",
            "reinsert 0 0",
        ],
    );
}

#[test]
fn value_curve_rejects_mixed_types() {
    expect_typed(
        &[("Typed", vec![key(0.0, Value::Float64(1.0), "Constant")])],
        r#"
        local c = workspace.Typed
        local mixed = c:InsertKey(ValueCurveKey.new(1, "x"))
        print("insert mixed", mixed[1], mixed[2], c.Length)
        local other = c:InsertKeyValue(2, "y", Enum.KeyInterpolationMode.Linear)
        print("insert value mixed", other[1], other[2], c.Length)
        local set = c:SetKeys({ ValueCurveKey.new(0, 1), ValueCurveKey.new(1, "x") })
        print("set mixed", set, c.Length)
        local against = c:SetKeys({ ValueCurveKey.new(0, "x") })
        print("set against existing", against, c.Length, c:GetKeyAtIndex(1).Value)
        local same = c:SetKeys({
            ValueCurveKey.new(2, 22),
            ValueCurveKey.new(0, 0),
            ValueCurveKey.new(1, 10),
            ValueCurveKey.new(1, 11),
        })
        local out = {}
        for i, k in c:GetKeys() do out[i] = k.Time .. ":" .. k.Value end
        print("set same", same, c.Length, table.concat(out, " "))
        local added = c:InsertKeyValue(3, 33, Enum.KeyInterpolationMode.Linear)
        print("insert value", added[1], added[2], c.Length, c:GetKeyAtIndex(4).Value)
        local d = Instance.new("ValueCurve")
        print("fresh mode", d:GetKeyAtIndex(1).Interpolation, d:GetValueAtTime(0))
        "#,
        &[
            "WARN ValueCurve:InsertKey: cannot insert string value into a curve of number values",
            "insert mixed false -1 1",
            "WARN ValueCurve:InsertKeyValue: cannot insert string value into a curve of number values",
            "insert value mixed false -1 1",
            "WARN ValueCurve:SetKeys: cannot mix number and string values in one curve",
            "set mixed 0 1",
            "WARN ValueCurve:SetKeys: cannot set string values on a curve of number values",
            "set against existing 0 1 1",
            "set same 3 3 0:0 1:11 2:22",
            "insert value true 4 4 33",
            "fresh mode Enum.KeyInterpolationMode.Constant nil",
        ],
    );
}

#[test]
fn value_curve_key_indices_bracket_time() {
    expect_typed(
        &[(
            "Typed",
            vec![
                key(0.0, Value::Float64(0.0), "Constant"),
                key(1.0, Value::Float64(1.0), "Constant"),
                key(2.0, Value::Float64(2.0), "Constant"),
            ],
        )],
        r#"
        local empty = Instance.new("ValueCurve")
        local e = empty:GetKeyIndicesAtTime(0)
        print("empty", tostring(e[1]) .. "," .. tostring(e[2]))
        local c = workspace.Typed
        local function at(t)
            local r = c:GetKeyIndicesAtTime(t)
            return tostring(r[1]) .. "," .. tostring(r[2])
        end
        print("before", at(-1))
        print("at first", at(0))
        print("between", at(0.5))
        print("at middle", at(1))
        print("between 2", at(1.5))
        print("at last", at(2))
        print("after", at(3))
        "#,
        &[
            "empty nil,nil",
            "before 1,1",
            "at first 1,1",
            "between 1,2",
            "at middle 2,2",
            "between 2 2,3",
            "at last 3,3",
            "after 3,3",
        ],
    );
}

#[test]
fn value_curve_samples_interpolation() {
    let mut left = key(0.0, Value::Float64(0.0), "Cubic");
    left.right_tangent = Some(1.0);
    let mut right = key(1.0, Value::Float64(1.0), "Constant");
    right.left_tangent = Some(0.0);
    expect_typed(
        &[
            (
                "Single",
                vec![key(1.0, Value::String("only".into()), "Constant")],
            ),
            (
                "Constant",
                vec![
                    key(0.0, Value::String("a".into()), "Constant"),
                    key(1.0, Value::String("b".into()), "Constant"),
                ],
            ),
            (
                "Linear",
                vec![
                    key(0.0, Value::Float64(0.0), "Linear"),
                    key(2.0, Value::Float64(4.0), "Constant"),
                ],
            ),
            (
                "Auto",
                vec![
                    key(0.0, Value::Float64(0.0), "Cubic"),
                    key(1.0, Value::Float64(1.0), "Constant"),
                ],
            ),
            ("Tangent", vec![left, right]),
            (
                "Vector",
                vec![
                    key(0.0, Value::Vector3(Vector3::new(0.0, 0.0, 0.0)), "Linear"),
                    key(2.0, Value::Vector3(Vector3::new(2.0, 4.0, 6.0)), "Constant"),
                ],
            ),
            (
                "Udim2",
                vec![
                    key(0.0, Value::UDim2(UDim2::new(0.0, 0, 0.0, 0)), "Linear"),
                    key(2.0, Value::UDim2(UDim2::new(1.0, 10, 2.0, 20)), "Constant"),
                ],
            ),
            (
                "Str",
                vec![
                    key(0.0, Value::String("a".into()), "Linear"),
                    key(1.0, Value::String("b".into()), "Constant"),
                ],
            ),
            (
                "EnumCurve",
                vec![
                    key(0.0, enum_value("Material", "Wood"), "Linear"),
                    key(1.0, enum_value("Material", "Slate"), "Constant"),
                ],
            ),
            ("NilCurve", vec![nil_key(0.0)]),
        ],
        r#"
        local empty = Instance.new("ValueCurve")
        print("empty", empty:GetValueAtTime(0))

        local single = workspace.Single
        print("single", single:GetValueAtTime(-5), single:GetValueAtTime(1), single:GetValueAtTime(5))

        local constant = workspace.Constant
        print("constant",
            constant:GetValueAtTime(-1),
            constant:GetValueAtTime(0),
            constant:GetValueAtTime(0.25),
            constant:GetValueAtTime(1),
            constant:GetValueAtTime(2))

        local linear = workspace.Linear
        print("linear",
            linear:GetValueAtTime(0.5),
            linear:GetValueAtTime(1),
            linear:GetValueAtTime(1.5))

        local auto = workspace.Auto
        print("cubic auto",
            auto:GetValueAtTime(0.25),
            auto:GetValueAtTime(0.5),
            auto:GetValueAtTime(0.75))

        local tangent = workspace.Tangent
        print("cubic tangents",
            tangent:GetValueAtTime(0.25),
            tangent:GetValueAtTime(0.5))

        local vector = workspace.Vector
        local v = vector:GetValueAtTime(1)
        print("vector", v.X, v.Y, v.Z)

        local udim2 = workspace.Udim2
        local u = udim2:GetValueAtTime(1)
        print("udim2", u.X.Scale, u.X.Offset, u.Y.Scale, u.Y.Offset)

        local string = workspace.Str
        print("string linear", string:GetValueAtTime(0.5))

        local enum = workspace.EnumCurve
        print("enum", enum:GetValueAtTime(0.5))

        local nil_curve = workspace.NilCurve
        print("nil value", nil_curve.Length, nil_curve.ValueType, nil_curve:GetValueAtTime(0))
        print("nan", linear:GetValueAtTime(0/0))
        "#,
        &[
            "empty nil",
            "single only only only",
            "constant a a a b b",
            "linear 1 2 3",
            "cubic auto 0.15625 0.5 0.84375",
            "cubic tangents 0.296875 0.625",
            "vector 1 2 3",
            "udim2 0.5 5 1 10",
            "string linear a",
            "enum Enum.Material.Wood",
            "nil value 1 nil nil",
            "nan nil",
        ],
    );
}

#[test]
fn value_curve_invalid_inputs() {
    expect_typed(
        &[("Typed", vec![key(0.0, Value::Float64(5.0), "Constant")])],
        r#"
        local c = workspace.Typed
        local function status(f) return (pcall(f)) end
        print("get 0", status(function() return c:GetKeyAtIndex(0) end))
        print("get past end", status(function() return c:GetKeyAtIndex(2) end))
        print("insert number", status(function() return c:InsertKey(1) end))
        print("insert missing", status(function() return c:InsertKey() end))
        print("insert value time", status(function() return c:InsertKeyValue() end))
        print("insert value mode", status(function() return c:InsertKeyValue(0, 1, 5) end))
        print("set string", status(function() return c:SetKeys("x") end))
        print("set entry", status(function() return c:SetKeys({ 1 }) end))
        print("time arg", status(function() return c:GetValueAtTime() end))
        print("indices arg", status(function() return c:GetKeyIndicesAtTime("x") end))
        print("remove arg", status(function() return c:RemoveKeyAtIndex() end))
        "#,
        &[
            "get 0 false",
            "get past end false",
            "insert number false",
            "insert missing false",
            "insert value time false",
            "insert value mode false",
            "set string false",
            "set entry false",
            "time arg false",
            "indices arg false",
            "remove arg false",
        ],
    );
}
