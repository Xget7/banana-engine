//! Vector3Curve through Luau, against creator-docs Vector3Curve
//! (docs/behavior/animation/vector3-curve.md): the X, Y and Z channel
//! curves and sampling all three at a time.

use crate::tests::*;

#[test]
fn vector3_curve_channels_find_or_create() {
    expect(
        r#"
        local v = Instance.new("Vector3Curve")
        print("class", v.ClassName)
        local x = v:X()
        print("x", x.ClassName, x.Name, x.Parent == v, v:X() == x)
        local y = v:Y()
        local z = v:Z()
        print("axes", y.Name, z.Name, #v:GetChildren())
        local folder = Instance.new("Folder")
        folder.Name = "X"
        folder.Parent = v
        print("folder", v:X() == x, #v:GetChildren())
        local elsewhere = Instance.new("FloatCurve")
        elsewhere.Name = "X"
        print("elsewhere", v:X() == x, elsewhere.Parent)
        local second = Instance.new("FloatCurve")
        second.Name = "X"
        second.Parent = v
        print("first", v:X() == x, #v:GetChildren())
        second.Name = "x"
        print("case", v:X() == x)
        "#,
        0,
        &[
            "class Vector3Curve",
            "x FloatCurve X true true",
            "axes Y Z 3",
            "folder true 4",
            "elsewhere true nil",
            "first true 5",
            "case true",
        ],
    );
}

#[test]
fn vector3_curve_samples_three_channels() {
    expect(
        r#"
        local v = Instance.new("Vector3Curve")
        local empty = v:GetValueAtTime(0)
        print("empty", empty[1], empty[2], empty[3], #empty, #v:GetChildren())
        v:X():SetKeys({ FloatCurveKey.new(0, 1), FloatCurveKey.new(2, 5) })
        v:Y():SetKeys({
            FloatCurveKey.new(0, 10, Enum.KeyInterpolationMode.Linear),
            FloatCurveKey.new(2, 30),
        })
        v:Z()
        local mid = v:GetValueAtTime(1)
        print("mid", mid[1], mid[2], mid[3])
        local before = v:GetValueAtTime(-1)
        print("before", before[1], before[2], before[3])
        local after = v:GetValueAtTime(3)
        print("after", after[1], after[2], after[3])
        local nan = v:GetValueAtTime(0 / 0)
        print("nan", nan[1], nan[2], nan[3])
        local inf = v:GetValueAtTime(math.huge)
        local neg = v:GetValueAtTime(-math.huge)
        print("inf", inf[1], inf[2], neg[1], neg[2])
        v:X():SetKeys({})
        local cleared = v:GetValueAtTime(1)
        print("cleared", cleared[1], cleared[2], cleared[3])
        "#,
        0,
        &[
            "empty nil nil nil 0 0",
            "mid 3 20 nil",
            "before 1 10 nil",
            "after 5 30 nil",
            "nan nil nil nil",
            "inf 5 30 1 10",
            "cleared nil 20 nil",
        ],
    );
}

#[test]
fn vector3_curve_invalid_inputs() {
    expect(
        r#"
        local v = Instance.new("Vector3Curve")
        local function status(f)
            local ok = pcall(f)
            return ok
        end
        print("time missing", status(function() return v:GetValueAtTime() end))
        print("time table", status(function() return v:GetValueAtTime({}) end))
        print("dot x", status(function() return v.X() end))
        print("dot y", status(function() return v.Y() end))
        print("dot z", status(function() return v.Z() end))
        print("wrong self", status(function() return v.X(workspace) end))
        "#,
        0,
        &[
            "time missing false",
            "time table false",
            "dot x false",
            "dot y false",
            "dot z false",
            "wrong self false",
        ],
    );
}
