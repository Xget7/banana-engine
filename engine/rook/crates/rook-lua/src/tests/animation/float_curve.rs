//! FloatCurve and FloatCurveKey through Luau, against creator-docs
//! FloatCurve and FloatCurveKey (docs/behavior/animation/float-curve.md).

use crate::tests::*;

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
            "insert first true 1 1",
            "insert before true 1 2",
            "insert middle true 2 3",
            "replace false 2 3 11",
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
fn float_curve_set_keys_sorts_and_drops_duplicates() {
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
        &["set 3 3", "sorted 0:0 1:11 2:20", "set empty 0 0"],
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
