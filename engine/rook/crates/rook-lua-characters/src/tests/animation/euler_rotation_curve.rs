//! EulerRotationCurve through Luau, against creator-docs
//! EulerRotationCurve (docs/behavior/animation/euler-rotation-curve.md).

use crate::tests::*;

#[test]
fn euler_rotation_curve_channels() {
    expect(
        r#"
        local c = Instance.new("EulerRotationCurve")
        print("default order", c.RotationOrder)
        local x = c:X()
        print("x", x.ClassName, x.Name, x.Parent == c)
        print("same x", c:X() == x)
        local y = c:Y()
        local z = c:Z()
        print("children", #c:GetChildren(), c:Y() == y, c:Z() == z)

        local fake = Instance.new("Part")
        fake.Name = "X"
        fake.Parent = c
        local decoy = Instance.new("FloatCurve")
        decoy.Name = "X"
        decoy.Parent = workspace
        print("first match", c:X() == x)
        fake:Destroy()
        decoy:Destroy()
        "#,
        0,
        &[
            "default order Enum.RotationOrder.XYZ",
            "x FloatCurve X true",
            "same x true",
            "children 3 true true",
            "first match true",
        ],
    );
}

#[test]
fn euler_rotation_curve_angles_and_rotation() {
    expect(
        r#"
        local function rounded(x)
            return math.floor(x * 1000 + 0.5) / 1000
        end
        local c = Instance.new("EulerRotationCurve")
        local x, y, z = c:X(), c:Y(), c:Z()
        local empty = c:GetAnglesAtTime(0)
        print("empty angles", empty[1], empty[2], empty[3])
        x:SetKeys({ FloatCurveKey.new(0, math.rad(30)), FloatCurveKey.new(1, math.rad(60)) })
        y:SetKeys({ FloatCurveKey.new(0, math.rad(45)) })
        local angles = c:GetAnglesAtTime(0.5)
        print("angles", rounded(math.deg(angles[1])), rounded(math.deg(angles[2])), angles[3])
        z:SetKeys({ FloatCurveKey.new(0, 0) })

        print("xyz", c:GetRotationAtTime(0) == CFrame.fromEulerAngles(math.rad(30), math.rad(45), 0, Enum.RotationOrder.XYZ))
        c.RotationOrder = Enum.RotationOrder.ZYX
        print("zyx", c:GetRotationAtTime(0) == CFrame.fromEulerAngles(math.rad(30), math.rad(45), 0, Enum.RotationOrder.ZYX))
        c.RotationOrder = Enum.RotationOrder.XYZ
        print("orders differ", c:GetRotationAtTime(0) ~= CFrame.fromEulerAngles(math.rad(30), math.rad(45), 0, Enum.RotationOrder.ZYX))

        local function status(f) return (pcall(f)) end
        print("angles arg", status(function() return c:GetAnglesAtTime() end))
        print("angles string", status(function() return c:GetAnglesAtTime("x") end))
        print("rotation arg", status(function() return c:GetRotationAtTime() end))
        print("bad order", status(function() c.RotationOrder = "x" end))
        "#,
        0,
        &[
            "empty angles nil nil nil",
            "angles 45 45 nil",
            "xyz true",
            "zyx true",
            "orders differ true",
            "angles arg false",
            "angles string false",
            "rotation arg false",
            "bad order false",
        ],
    );
}

#[test]
fn euler_rotation_curve_empty_channels_count_as_zero() {
    expect(
        r#"
        local c = Instance.new("EulerRotationCurve")
        c:X():SetKeys({ FloatCurveKey.new(0, math.rad(90)) })
        local with_x = c:GetRotationAtTime(0)
        print("x only", with_x == CFrame.fromEulerAngles(math.rad(90), 0, 0, Enum.RotationOrder.XYZ))
        local none = Instance.new("EulerRotationCurve")
        print("none", none:GetRotationAtTime(0) == CFrame.identity)
        "#,
        0,
        &["x only true", "none true"],
    );
}
