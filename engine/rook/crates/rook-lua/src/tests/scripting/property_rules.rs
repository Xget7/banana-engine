use crate::tests::*;

#[test]
fn refused_enum_values_are_worded_by_what_was_given() {
    expect(
        r#"
        local c = Instance.new("HingeConstraint")
        local function try(v)
            local ok, e = pcall(function() c.ActuatorType = v end)
            print((e:gsub("^.-:%d+: ", "")))
        end
        try(Enum.Material.Wood)
        try(nil)
        try(true)
        try({})
        try("nope")
        try(99)
        "#,
        0,
        &[
            "Unable to assign property ActuatorType. EnumItem of type ActuatorType expected, got an EnumItem of type Material",
            "Unable to assign property ActuatorType. EnumItem, number, or string expected, got nil",
            "Unable to assign property ActuatorType. EnumItem, number, or string expected, got boolean",
            "Unable to assign property ActuatorType. EnumItem, number, or string expected, got table",
            r#"Unable to assign property ActuatorType. Invalid value "nope" for enum ActuatorType"#,
            "Unable to assign property ActuatorType. Invalid value 99 for enum ActuatorType",
        ],
    );
}

#[test]
fn refused_instance_values_name_the_referent_class_and_written_key() {
    expect(
        r#"
        local function try(f)
            local ok, e = pcall(f)
            print((e:gsub("^.-:%d+: ", "")))
        end
        local h = Instance.new("HingeConstraint")
        try(function() h.Attachment0 = "x" end)
        try(function() h.Attachment0 = Instance.new("Folder") end)
        local w = Instance.new("Weld")
        try(function() w.part1 = "x" end)
        try(function() w.part1 = Instance.new("Folder") end)
        try(function() workspace.Terrain = Instance.new("Folder") end)
        "#,
        0,
        &[
            "Unable to assign property Attachment0. Attachment expected, got string",
            "Expected Attachment got Folder for HingeConstraint.Attachment0.",
            "Unable to assign property part1. BasePart expected, got string",
            "Expected BasePart got Folder for Weld.part1.",
            "Expected Terrain got Folder for Workspace.Terrain.",
        ],
    );
}

#[test]
fn numbers_are_bounded_as_studio_bounds_them() {
    expect(
        r#"
        local nan, inf = 0/0, math.huge
        local function row(class, prop, ...)
            local o = Instance.new(class)
            local out = {}
            for _, v in {...} do
                o[prop] = v
                local n = o[prop]
                table.insert(out, if n ~= n then "nan" else string.format("%.6g", n))
            end
            print(prop, table.concat(out, " "))
        end
        row("AlignPosition", "Responsiveness", 1, 500, -5)
        row("AlignPosition", "MaxForce", -5, nan, "abc", inf)
        row("BallSocketConstraint", "Restitution", -5, 2, nan)
        row("HingeConstraint", "LowerAngle", -500, 500, nan)
        row("RopeConstraint", "Length", -5, nan)
        row("SpringConstraint", "FreeLength", -5, nan)
        row("RodConstraint", "Length", 0)
        row("UniversalConstraint", "MaxAngle", -5, 500, nan)
        row("ControllerPartSensor", "SearchDistance", -5, 1e12, nan)
        row("ControllerManager", "BaseMoveSpeed", 4, nan, inf, -5)
        row("AirController", "MoveMaxForce", 4, nan, inf, -5)
        row("AirController", "BalanceSpeed", 4, nan, inf, -5)
        row("GroundController", "Friction", -5, 5)
        row("GroundController", "FrictionWeight", -5, 500, nan)
        row("PointLight", "Range", -5, 500)
        row("UITextSizeConstraint", "MaxTextSize", nan, 1e12, -5)
        row("Explosion", "BlastRadius", -5, 500)
        row("Explosion", "LocalTransparencyModifier", -5, 5)
        local a = Instance.new("UIAspectRatioConstraint")
        local ok, e = pcall(function() a.AspectRatio = 0 end)
        print((e:gsub("^.-:%d+: ", "")))
        print(a.AspectRatio)
        "#,
        0,
        &[
            "Responsiveness 5 200 5",
            "MaxForce 0 0 0 inf",
            "Restitution 0 1 nan",
            "LowerAngle -180 180 nan",
            "Length 0 0",
            "FreeLength 0.1 0.1",
            "Length 0.2",
            "MaxAngle -5 180 nan",
            "SearchDistance -5 15000 15000",
            "BaseMoveSpeed 4 4 4 0",
            "MoveMaxForce 4 4 inf 0",
            "BalanceSpeed 4 4 4 0",
            "Friction 0 2",
            "FrictionWeight 0 100 100",
            "Range 0 120",
            "MaxTextSize 1 100 1",
            "BlastRadius 0 100",
            "LocalTransparencyModifier 0 1",
            "UIAspectRatioConstraint.AspectRatio set to a non-positive value. Value must be a positive.",
            "1",
        ],
    );
}

#[test]
fn a_tween_reports_its_info_as_studio_does() {
    expect(
        r#"
        local Tweens = game:GetService("TweenService")
        local info = TweenInfo.new(2, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 3, true, 0.5)
        local tween = Tweens:Create(Instance.new("Folder"), info, {})
        print(tween.TweenInfo == info, rawequal(tween.TweenInfo, info), tween.TweenInfo.Time)
        for _, value in {TweenInfo.new(1), 1} do
            print(select(2, pcall(function() tween.TweenInfo = value end)))
        end
        print(select(2, pcall(function() tween.TweenInfo = nil end)))
        print(typeof(tween:GetPropertyChangedSignal("TweenInfo")))
        print(select(2, pcall(tween.IsPropertyModified, tween, "TweenInfo")))
        local bare = Instance.new("Tween").TweenInfo
        print(bare.Time, bare.DelayTime, bare.RepeatCount, bare.Reverses, bare.EasingDirection.Name, bare.EasingStyle.Name)
        "#,
        0,
        &[
            "true false 2",
            "Unable to assign property TweenInfo. Property is read only",
            "Unable to assign property TweenInfo. TweenInfo expected, got number",
            "Unable to assign property TweenInfo. TweenInfo expected, got nil",
            "RBXScriptSignal",
            "Invalid argument to IsPropertyModified(): Tween.TweenInfo is read-only",
            "1 0 0 false Out Quad",
        ],
    );
}

#[test]
fn lenient_and_saturating_numbers_match_studio() {
    expect(
        r#"
        local generator = Instance.new("TextGenerator")
        generator.Temperature, generator.TopP = 0/0, 0/0
        print(generator.Temperature, generator.TopP)
        generator.Seed = 2 ^ 31
        print(generator.Seed)
        generator.Seed = 2.5
        print(generator.Seed)
        local haze = Instance.new("Atmosphere")
        for _, value in {Vector3.new(1, 2, 3), "far", true} do
            haze.StartDistance = 5
            haze.StartDistance = value
            print(haze.StartDistance)
        end
        "#,
        0,
        &["1 1", "2147483647", "2", "0", "0", "0"],
    );
}

#[test]
fn wrap_world_origins_follow_the_part_and_rule_aliases_round() {
    expect(
        r#"
        local mesh = Instance.new("MeshPart")
        mesh.CFrame = CFrame.new(5, 2000, 0)
        local wrap = Instance.new("WrapLayer")
        wrap.Parent = mesh
        print(wrap.CageOriginWorld.Position, wrap.ImportOriginWorld.Position, wrap.ReferenceOriginWorld.Position)
        print(wrap.CageOrigin.Position)
        local rules = Instance.new("AvatarClothingRules")
        rules.ClassicPantsOverride, rules.ClassicShirtOverride, rules.ClassicTShirtOverride = 1.75, 1.75, 1.75
        print(rules.ClassicPantsOverride, rules.ClassicShirtOverride, rules.ClassicTShirtOverride)
        print(tostring(Instance.new("Tween").TweenInfo))
        "#,
        0,
        &[
            "5, 2000, 0 5, 2000, 0 5, 2000, 0",
            "0, 0, 0",
            "2 2 2",
            "Time:1 DelayTime:0 RepeatCount:0 Reverses:False EasingDirection:Out EasingStyle:Quad",
        ],
    );
}
