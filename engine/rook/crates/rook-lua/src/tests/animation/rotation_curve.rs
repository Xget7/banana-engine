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
        print("bad cframe", status(function() RotationCurveKey.new(1, 2) end))
        "#,
        0,
        &[
            "new 1 Enum.KeyInterpolationMode.Cubic nil nil",
            "type RotationCurveKey true",
            "linear Enum.KeyInterpolationMode.Linear",
            "right on linear false",
            "left on linear 3",
            "cubic 4",
            "cleared nil",
            "bad mode false",
            "bad member false",
            "bad cframe false",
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
        local copy = c:GetKeyAtIndex(1)
        copy.Time = 99
        print("copy", c:GetKeyAtIndex(1).Time)
        print("remove two", c:RemoveKeyAtIndex(2, 2), c.Length, c:GetKeyAtIndex(1).Time)
        print("remove past end", c:RemoveKeyAtIndex(5), c.Length)
        print("remove zero count", c:RemoveKeyAtIndex(1, 0), c.Length)
        print("remove rest", c:RemoveKeyAtIndex(1), c.Length, #c:GetKeys())
        "#,
        0,
        &[
            "empty 0 0",
            "insert first true 1 1",
            "insert before true 1 2",
            "insert middle true 2 3",
            "replace false 2 3",
            "order 0,1,2",
            "copy 0",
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
        print("get past end", status(function() return c:GetKeyAtIndex(2) end))
        print("insert number", status(function() return c:InsertKey(1) end))
        print("insert missing", status(function() return c:InsertKey() end))
        print("set string", status(function() return c:SetKeys("x") end))
        print("set entry", status(function() return c:SetKeys({ 1 }) end))
        print("set wrong datatype", status(function() return c:SetKeys({ FloatCurveKey.new(0, 1) }) end))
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
            "set wrong datatype false",
            "time arg false",
            "indices arg false",
        ],
    );
}

#[test]
fn rotation_curve_set_keys_sorts_and_drops_duplicates() {
    expect(
        r#"
        local c = Instance.new("RotationCurve")
        local n = c:SetKeys({
            RotationCurveKey.new(2, CFrame.Angles(0, 1, 0)),
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.Angles(1, 0, 0)),
            RotationCurveKey.new(1, CFrame.Angles(0, 0.5, 0)),
        })
        print("set", n, c.Length)
        local out = {}
        for i, k in c:GetKeys() do
            local _, y = k.Value:ToEulerAnglesXYZ()
            out[i] = k.Time .. ":" .. math.floor(y * 100 + 0.5) / 100
        end
        print("sorted", table.concat(out, " "))
        print("set empty", c:SetKeys({}), c.Length)
        "#,
        0,
        &["set 3 3", "sorted 0:0 1:0.5 2:1", "set empty 0 0"],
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
        c:SetKeys({
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.identity),
            RotationCurveKey.new(2, CFrame.identity),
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
fn rotation_curve_samples_each_interpolation_mode() {
    expect(
        r#"
        local function yaw(cf)
            local _, y = cf:ToEulerAnglesXYZ()
            return math.floor(math.deg(y) * 1000 + 0.5) / 1000
        end

        local empty = Instance.new("RotationCurve")
        local key = RotationCurveKey.new(0, CFrame.new(1, 2, 3) * CFrame.Angles(0, 1, 0))
        print("empty", empty:GetValueAtTime(0) == CFrame.identity)

        local constant = Instance.new("RotationCurve")
        constant:SetKeys({
            RotationCurveKey.new(0, CFrame.Angles(0, math.rad(10), 0), Enum.KeyInterpolationMode.Constant),
            RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("constant",
            yaw(constant:GetValueAtTime(-1)),
            yaw(constant:GetValueAtTime(0.5)),
            yaw(constant:GetValueAtTime(1)),
            yaw(constant:GetValueAtTime(2)))

        local linear = Instance.new("RotationCurve")
        linear:SetKeys({
            RotationCurveKey.new(0, CFrame.identity, Enum.KeyInterpolationMode.Linear),
            RotationCurveKey.new(2, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("linear",
            yaw(linear:GetValueAtTime(0.5)),
            yaw(linear:GetValueAtTime(1)),
            yaw(linear:GetValueAtTime(1.5)))

        -- Cubic with unset tangents: the Hermite basis with both tangents 0
        -- is smoothstep, so the angle follows h01(s).
        local auto = Instance.new("RotationCurve")
        auto:SetKeys({
            RotationCurveKey.new(0, CFrame.identity),
            RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)),
        })
        print("cubic auto", yaw(auto:GetValueAtTime(0.25)), yaw(auto:GetValueAtTime(0.5)))

        local left = RotationCurveKey.new(0, CFrame.identity)
        left.RightTangent = 1
        local tangent = Instance.new("RotationCurve")
        tangent:SetKeys({ left, RotationCurveKey.new(1, CFrame.Angles(0, math.rad(90), 0)) })
        print("tangent faster", yaw(tangent:GetValueAtTime(0.25)) > yaw(auto:GetValueAtTime(0.25)))

        local positioned = Instance.new("RotationCurve")
        positioned:InsertKey(key)
        local value = positioned:GetValueAtTime(0)
        print("rotation only", value.Position.X, value.Position.Y, value.Position.Z)
        "#,
        0,
        &[
            "empty true",
            "constant 10 10 90 90",
            "linear 22.5 45 67.5",
            "cubic auto 14.063 45",
            "tangent faster true",
            "rotation only 0 0 0",
        ],
    );
}
