//! RotationCurve and RotationCurveKey through Luau, against creator-docs
//! RotationCurve and RotationCurveKey
//! (docs/behavior/animation/rotation-curve.md).

use crate::tests::*;

#[test]
fn rotation_curve_key_datatype() {
    expect(
        r#"
        local key = RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0))
        local function status(f) return (pcall(f)) end
        print("new", key.Time, key.Interpolation, key.LeftTangent, key.RightTangent)
        print("type", typeof(key), key == RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)))
        local bad = RotationCurveKey.new(1, "x")
        print("bad cframe", bad.Time, bad.Value == CFrame.identity)
        local linear = RotationCurveKey.new(1, CFrame.identity, Enum.KeyInterpolationMode.Linear)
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
        "#,
        0,
        &[
            "new 1 Enum.KeyInterpolationMode.Cubic 0 0",
            "type RotationCurveKey true",
            "bad cframe 1 true",
            "linear Enum.KeyInterpolationMode.Linear",
            "right on linear false",
            "left on linear 3",
            "cubic 4",
            "cleared 0",
            "bad mode false",
            "bad member false",
        ],
    );
}

#[test]
fn rotation_curve_keys_order_and_length() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        print("empty", c.Length, #c:GetKeys())
        local r1 = c:InsertKey(RotationCurveKey.new(2, CFrame.Angles(0, 2, 0)))
        print("insert first", r1[1], r1[2], c.Length)
        local r2 = c:InsertKey(RotationCurveKey.new(0, CFrame.identity))
        print("insert before", r2[1], r2[2], c.Length)
        local r3 = c:InsertKey(RotationCurveKey.new(1, CFrame.Angles(1, 0, 0), Enum.KeyInterpolationMode.Linear))
        print("insert middle", r3[1], r3[2], c.Length)
        local r4 = c:InsertKey(RotationCurveKey.new(1, CFrame.Angles(0, 0, 1)))
        print("replace", r4[1], r4[2], c.Length)
        local times = {}
        for i, k in c:GetKeys() do times[i] = k.Time end
        print("order", table.concat(times, ","))
        local copy = c:GetKeyAtIndex(1.5)
        copy.Time = 99
        print("copy", c:GetKeyAtIndex(2).Time, c:GetKeyAtIndex(4).Time)
        print("remove two", c:RemoveKeyAtIndex(2, 2), c.Length, c:GetKeys()[1].Time)
        print("remove past end", c:RemoveKeyAtIndex(5), c.Length)
        print("remove zero count", c:RemoveKeyAtIndex(1, 0), c.Length)
        print("remove rest", c:RemoveKeyAtIndex(0.5), c.Length, #c:GetKeys())
        "#,
        0,
        &[
            "empty 0 0",
            "insert first true 0 1",
            "insert before true 0 2",
            "insert middle true 1 3",
            "replace false 1 3",
            "order 0,1,2",
            "copy 0 2",
            "remove two 2 1 0",
            "remove past end 0 1",
            "remove zero count 0 1",
            "remove rest 1 0 0",
        ],
    );
}

#[test]
fn rotation_curve_invalid_inputs() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        c:InsertKey(RotationCurveKey.new(0, CFrame.identity))
        local function status(f) return (pcall(f)) end
        print("get 0", status(function() return c:GetKeyAtIndex(0) end))
        print("get 1", status(function() return c:GetKeyAtIndex(1) end))
        print("get past end", status(function() return c:GetKeyAtIndex(3) end))
        print("remove 0", status(function() return c:RemoveKeyAtIndex(0) end), c.Length)
        print("insert number", status(function() return c:InsertKey(1) end))
        print("insert missing", status(function() return c:InsertKey() end))
        print("set missing", status(function() return c:SetKeys() end), c.Length)
        print("set nil", status(function() return c:SetKeys(nil) end), c.Length)
        print("set string", status(function() return c:SetKeys("x") end), c.Length)
        print("set entry", status(function() return c:SetKeys({ 1 }) end), c.Length)
        print("set wrong datatype", status(function() return c:SetKeys({ FloatCurveKey.new(0, 1) }) end), c.Length)
        print("set dictionary", status(function() return c:SetKeys({ key = RotationCurveKey.new(0, CFrame.identity) }) end), c.Length)
        print("time arg", status(function() return c:GetValueAtTime() end))
        print("indices arg", status(function() return c:GetKeyIndicesAtTime("x") end))
        "#,
        0,
        &[
            "get 0 false",
            "get 1 false",
            "get past end false",
            "remove 0 false 1",
            "insert number false",
            "insert missing false",
            "set missing false 1",
            "set nil false 1",
            "set string false 1",
            "set entry false 1",
            "set wrong datatype false 1",
            "set dictionary false 1",
            "time arg false",
            "indices arg false",
        ],
    );
}

#[test]
fn rotation_curve_insert_order_and_set_keys_refusal() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        local inserted = 0
        for _, key in {
            RotationCurveKey.new(2, CFrame.Angles(0, 1, 0)),
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.Angles(1, 0, 0)),
            RotationCurveKey.new(1, CFrame.Angles(0, 0.5, 0)),
        } do
            local ok, result = pcall(function()
                return c:InsertKey(key)
            end)
            if ok and result ~= nil and result[1] == true then
                inserted = inserted + 1
            end
        end
        print("inserted", inserted, c.Length)
        local out = {}
        for i, k in c:GetKeys() do
            local _, y = k.Value:ToEulerAnglesXYZ()
            out[i] = k.Time .. ":" .. math.floor(y * 100 + 0.5) / 100
        end
        print("sorted", table.concat(out, " "))
        local before = c:GetValueAtTime(1)
        local ok, message = pcall(function()
            return c:SetKeys({
                RotationCurveKey.new(4, CFrame.identity),
                RotationCurveKey.new(3, CFrame.identity),
            })
        end)
        print("setkeys", ok, tostring(message), c.Length)
        print("preserved", #c:GetKeys(), c:GetKeys()[1].Time, c:GetKeys()[3].Time, c:GetValueAtTime(1) == before)
        print("set empty", c:SetKeys({}), c.Length, #c:GetKeys(), c:GetValueAtTime(1) == nil)
        "#,
        0,
        &[
            "inserted 3 3",
            "sorted 0:0 1:0.5 2:1",
            "setkeys false Variant cast failed 3",
            "preserved 3 0 2 true",
            "set empty 0 0 0 true",
        ],
    );
}

#[test]
fn rotation_curve_key_indices_bracket_time() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        local function at(t)
            local r = c:GetKeyIndicesAtTime(t)
            return r[1] .. "," .. r[2]
        end
        print("empty", at(0))
        c:InsertKey(RotationCurveKey.new(1, CFrame.identity))
        print("single", at(0), at(1), at(2))
        for _, key in {
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.identity),
            RotationCurveKey.new(2, CFrame.identity),
        } do
            c:InsertKey(key)
        end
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
            "single 1,1 1,1 1,1",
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
fn rotation_curve_samples_each_interpolation_mode() {
    expect(
        r#"
        local function yaw(cf)
            local v = cf.LookVector
            return math.floor(math.deg(math.atan2(-v.X, -v.Z)) * 1000 + 0.5) / 1000
        end

        local function fill(curve, keys)
            for _, key in keys do
                local ok, result = pcall(function()
                    return curve:InsertKey(key)
                end)
                if not ok or result == nil then
                    error("insert failed")
                end
            end
        end

        local empty = Instance.new("RotationCurve")
        print("empty", empty:GetValueAtTime(0))

        local key = RotationCurveKey.new(0, CFrame.new(1, 2, 3) * CFrame.Angles(0, 1, 0))

        local constant = Instance.new("RotationCurve")
        fill(constant, {
            RotationCurveKey.new(0, CFrame.Angles(0, math.rad(10), 0), Enum.KeyInterpolationMode.Constant),
            RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("constant",
            yaw(constant:GetValueAtTime(-1)),
            yaw(constant:GetValueAtTime(0.5)),
            yaw(constant:GetValueAtTime(1)),
            yaw(constant:GetValueAtTime(2)))

        local linear = Instance.new("RotationCurve")
        fill(linear, {
            RotationCurveKey.new(0, CFrame.identity, Enum.KeyInterpolationMode.Linear),
            RotationCurveKey.new(2, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("linear",
            yaw(linear:GetValueAtTime(0.5)),
            yaw(linear:GetValueAtTime(1)),
            yaw(linear:GetValueAtTime(1.5)))

        local auto = Instance.new("RotationCurve")
        fill(auto, {
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("cubic auto", yaw(auto:GetValueAtTime(0.25)), yaw(auto:GetValueAtTime(0.5)))

        local left = RotationCurveKey.new(0, CFrame.identity)
        left.RightTangent = 1
        local tangent = Instance.new("RotationCurve")
        fill(tangent, { left, RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)) })
        print("tangent faster", yaw(tangent:GetValueAtTime(0.25)) > yaw(auto:GetValueAtTime(0.25)))

        local measured = Instance.new("RotationCurve")
        local t1 = RotationCurveKey.new(0, CFrame.Angles(0, math.rad(10), 0), Enum.KeyInterpolationMode.Cubic)
        t1.RightTangent = 1.5
        local t2 = RotationCurveKey.new(1, CFrame.Angles(0, math.rad(100), 0), Enum.KeyInterpolationMode.Cubic)
        t2.LeftTangent = -1.5
        fill(measured, { t1, t2 })
        print("measured tangent",
            yaw(measured:GetValueAtTime(0.25)),
            yaw(measured:GetValueAtTime(0.5)),
            yaw(measured:GetValueAtTime(0.75)))

        local wrap = Instance.new("RotationCurve")
        fill(wrap, {
            RotationCurveKey.new(0, CFrame.Angles(0, math.rad(350), 0), Enum.KeyInterpolationMode.Linear),
            RotationCurveKey.new(2, CFrame.Angles(0, math.rad(10), 0)),
        })
        print("wrap", yaw(wrap:GetValueAtTime(1)))

        print("nan", yaw(constant:GetValueAtTime(0 / 0)))
        print("boolean time", yaw(constant:GetValueAtTime(true)))

        local positioned = Instance.new("RotationCurve")
        positioned:InsertKey(key)
        local value = positioned:GetValueAtTime(0)
        print("rotation only", value.Position.X, value.Position.Y, value.Position.Z)
        "#,
        0,
        &[
            "empty nil",
            "constant 10 10 90 90",
            "linear 22.5 45 67.5",
            "cubic auto 14.063 45",
            "tangent faster true",
            "measured tangent 49.375 88.75 111.25",
            "wrap 0",
            "nan 10",
            "boolean time 90",
            "rotation only 0 0 0",
        ],
    );
}

#[test]
fn rotation_curve_non_frame_key_value() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        local key = RotationCurveKey.new(0, "x")
        local ok, result = pcall(function()
            return c:InsertKey(key)
        end)
        print("insert", ok, result[1], result[2], c.Length)
        print("value", c:GetKeyAtIndex(2).Value == CFrame.identity)
        print("sample", c:GetValueAtTime(0) == CFrame.identity)
        "#,
        0,
        &["insert true true 0 1", "value true", "sample true"],
    );
}

#[test]
fn rotation_curve_numeric_and_remove_edges() {
    expect(
        r#"
        local function yaw(cf)
            local v = cf.LookVector
            return math.floor(math.deg(math.atan2(-v.X, -v.Z)) * 1000 + 0.5) / 1000
        end
        local c = Instance.new("RotationCurve")
        c:InsertKey(RotationCurveKey.new(-0.75, CFrame.Angles(0, math.rad(10), 0), Enum.KeyInterpolationMode.Constant))
        c:InsertKey(RotationCurveKey.new(0.5, CFrame.Angles(0, math.rad(65), 0)))
        local function span(t)
            local r = c:GetKeyIndicesAtTime(t)
            return r[1] .. "/" .. r[2]
        end
        local function status(f)
            return (pcall(f))
        end
        print("span boolean", span(true))
        print("value boolean", yaw(c:GetValueAtTime(true)))
        print("value nan", yaw(c:GetValueAtTime(0 / 0)))
        print("value inf", yaw(c:GetValueAtTime(1 / 0)))
        print("remove boolean", c:RemoveKeyAtIndex(true), c.Length, c:GetKeys()[1].Time)
        print("remove count boolean", c:RemoveKeyAtIndex(1, true), c.Length)
        print("remove negative count", status(function() return c:RemoveKeyAtIndex(1, -2) end), c.Length)
        c:InsertKey(RotationCurveKey.new(0, CFrame.identity))
        c:InsertKey(RotationCurveKey.new(1, CFrame.identity))
        print("remove inf", c:RemoveKeyAtIndex(1 / 0), c.Length)
        print("remove nan", status(function() return c:RemoveKeyAtIndex(0 / 0) end), c.Length)
        "#,
        0,
        &[
            "span boolean 1/2",
            "value boolean 65",
            "value nan 10",
            "value inf 65",
            "remove boolean 1 1 0.5",
            "remove count boolean 1 0",
            "remove negative count false 0",
            "remove inf 0 2",
            "remove nan false 2",
        ],
    );
}
