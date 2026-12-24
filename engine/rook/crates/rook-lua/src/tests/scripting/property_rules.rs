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

#[test]
fn a_colour_out_of_range_overflows_into_the_neighbouring_channel() {
    expect(
        r#"
        local part = Instance.new("Part")
        for _, colour in {
            Color3.new(2, -1, 0.5),
            Color3.new(2, 2, 2),
            Color3.new(-1, -1, -1),
            Color3.new(1.5, 0.5, 0.5),
            Color3.new(-0.5, 0.5, 0.5),
            Color3.new(1.001, 0.2, 0.3),
            Color3.new(0 / 0, 0.5, 0.5),
            Color3.new(math.huge, 0.5, 0.5),
        } do
            part.Color = colour
            local c = part.Color
            print(math.floor(c.R * 255 + 0.5), math.floor(c.G * 255 + 0.5), math.floor(c.B * 255 + 0.5))
        end
        "#,
        0,
        &[
            "254 1 255",
            "254 255 255",
            "1 255 255",
            "126 127 127",
            "129 255 255",
            "255 51 76",
            "0 127 127",
            "255 255 255",
        ],
    );
}

#[test]
fn a_parallel_secondary_axis_turns_a_quarter_about_z() {
    expect(
        r#"
        for _, class in { "AlignOrientation", "LinearVelocity" } do
            local first = class == "AlignOrientation" and "PrimaryAxis" or "PrimaryTangentAxis"
            local second = class == "AlignOrientation" and "SecondaryAxis" or "SecondaryTangentAxis"
            local object = Instance.new(class)
            local function row()
                local v = object[second]
                print(string.format("%.6f,%.6f,%.6f", v.X, v.Y, v.Z))
            end
            object[second] = Vector3.new(1, 1, 0)
            object[first] = Vector3.new(0, 1, 0)
            row()
            object[first] = Vector3.new(1, 0, 0)
            row()
            object[second] = Vector3.new(1, 0, 0)
            row()
            object[first] = Vector3.new(0, 0, 1)
            row()
        end
        "#,
        0,
        &[
            "-1.000000,0.000000,0.000000",
            "0.000000,1.000000,0.000000",
            "0.000000,1.000000,0.000000",
            "0.000000,1.000000,-0.000000",
            "-1.000000,0.000000,0.000000",
            "0.000000,1.000000,0.000000",
            "0.000000,1.000000,0.000000",
            "0.000000,1.000000,0.000000",
        ],
    );
}

#[test]
fn a_new_current_camera_takes_the_previous_one_out() {
    expect(
        r#"
        local before = workspace.CurrentCamera
        if not before then
            before = Instance.new("Camera")
            before.Parent = workspace
            workspace.CurrentCamera = before
        end
        local camera = Instance.new("Camera")
        camera.Parent = workspace
        local removed = 0
        workspace.ChildRemoved:Connect(function(child)
            if child == before then removed += 1 end
        end)
        workspace.CurrentCamera = camera
        task.wait()
        print(before.Parent == nil, workspace.CurrentCamera == camera, removed)
        workspace.CurrentCamera = camera
        print(camera.Parent == workspace)
        "#,
        5,
        &["true true 1", "true"],
    );
}

#[test]
fn a_humanoid_entering_workspace_stops_its_limbs_colliding() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local names = { "HumanoidRootPart", "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftFoot", "Extra" }
        local model = Instance.new("Model")
        local parts = {}
        for i, name in names do
            local part = Instance.new("Part", model)
            part.Name = name
            part.Size = Vector3.one
            part.CFrame = CFrame.new(0, 1500 + i, 0)
            parts[name] = part
            if i > 1 then
                local motor = Instance.new("Motor6D", part)
                motor.Part0 = parts.HumanoidRootPart
                motor.Part1 = part
                motor.C0 = CFrame.new(0, i - 1, 0)
            end
        end
        model.PrimaryPart = parts.HumanoidRootPart
        local hat = Instance.new("Accessory", model)
        local handle = Instance.new("Part", hat)
        handle.Name = "Handle"
        handle.Anchored = true
        local humanoid = Instance.new("Humanoid")
        humanoid.RigType = Enum.HumanoidRigType.R15
        humanoid.RequiresNeck = false
        humanoid.BreakJointsOnDeath = false
        humanoid.Parent = model
        local function show()
            local seen = {}
            for i, name in names do
                seen[i] = parts[name].CanCollide and "1" or "0"
            end
            print(table.concat(seen), humanoid:GetState().Name)
        end
        show()
        print(handle.CanCollide)
        model.Parent = workspace
        show()
        print(handle.CanCollide)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 10),
        ["1111111 None", "true", "1111001 Running", "false",]
    );
}

#[test]
fn non_finite_components_print_as_studio_prints_them() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local nan, inf = 0 / 0, math.huge
        print(CFrame.new(nan, -inf, 0).X, tostring(CFrame.new(-inf, 2, 0)))
        print(Vector2.new(nan, inf))
        print(Color3.new(nan, inf, 1.5e-7))
        print(UDim2.new(nan, 0, inf, 0))
        print(Ray.new(Vector3.new(nan, inf, 1.5e-7), Vector3.zero))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 2),
        [
            "nan -INF, 2, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "NAN, INF",
            "nan, inf, 1.5e-07",
            "{NAN, 0}, {INF, 0}",
            "{NAN, INF, 1.50000005e-07}, {0, 0, 0}",
        ]
    );
}

#[test]
fn a_joint_frame_written_with_a_rotation_that_is_not_a_number_is_identity() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local nan = 0 / 0
        local weld = Instance.new("Weld")
        weld.C0 = CFrame.new(0, 2, 0, nan, nan, nan, nan, nan, nan, nan, nan, nan)
        print(weld.C0)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 1), ["0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1"]);
}

#[test]
fn a_wrap_is_refused_a_part_that_is_no_mesh_part() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local layer = Instance.new("WrapLayer")
        print(select(2, pcall(function() layer.Parent = Instance.new("Part") end)))
        print(select(2, pcall(Instance.new, "WrapTarget", Instance.new("Part"))))
        layer.Parent = Instance.new("MeshPart")
        print(layer.Parent.ClassName)
        "#,
        None,
    )
    .unwrap();
    let out = finish(&rt, 1);
    assert!(
        out[0].ends_with("BaseWrap must be parented to a MeshPart."),
        "{out:?}"
    );
    assert_eq!(out[1], "BaseWrap must be parented to a MeshPart.");
    assert_eq!(out[2], "MeshPart");
}

#[test]
fn writes_are_bounded_dropped_or_refused_as_studio_probes_show() {
    expect_holding(
        "ChatWindowConfiguration",
        "TextChatService",
        r#"
        local function new(class)
            local ok, made = pcall(Instance.new, class)
            if ok then return made end
            local found, service = pcall(function() return game:GetService(class) end)
            return if found and service then service
                else game:GetService("TextChatService"):FindFirstChildOfClass(class)
        end
        local function show(v)
            if typeof(v) == "number" then return string.format("%.6g", v) end
            if typeof(v) == "Instance" then return v.ClassName end
            return tostring(v)
        end
        local function take(class, prop, ...)
            local o = new(class)
            local initial, out = o[prop], {}
            for _, v in { ... } do
                pcall(function() o[prop] = initial end)
                local ok, e = pcall(function() o[prop] = v end)
                table.insert(out, if ok then show(o[prop]) else (e:gsub("^.-:%d+: ", "")))
            end
            print(prop, table.concat(out, " "))
        end
        take("AudioGate", "Attack", -1, "x", 9)
        take("ChatWindowConfiguration", "TextSize", 1.5, "x", 500)
        take("Beam", "Segments", 2.5, -1, 1e9)
        take("StarterPlayer", "CameraMinZoomDistance", "x", 1e9)
        take("InputBinding", "ReleasedThreshold", 1, -1)
        take("Decal", "Shiny", -1, "x", 0.5)
        take("Pose", "MaskWeight", 1)
        take("Sound", "MinDistance", 11, -1, math.huge)
        take("Frame", "AnchorPoint", Vector2.new(-2, 3))
        take("UIDragDetector", "DragAxis", Vector2.new(0, 2), Vector2.zero)
        take("Camera", "OrthographicSize", 2)
        take("HumanoidDescription", "HatAccessory", " 7 ,-2,1.5,x,7")
        take("Accessory", "AttachmentForward", Vector3.new(0, 5, 0), Vector3.zero)
        take("TextLabel", "TextColor", BrickColor.new("Bright blue"))
        take("CompressorSoundEffect", "SideChain", Instance.new("Folder"), Instance.new("Sound"))
        take("BillboardGui", "PlayerToHideFrom", Instance.new("Folder"))
        take("Humanoid", "LeftLeg", Instance.new("Part"))
        local box = Instance.new("TextBox")
        box.Text = "abcde"
        for _, at in { -5, -1, 2.5, 100 } do
            box.CursorPosition = at
            print(box.CursorPosition)
        end
        local sided, why = pcall(function() game:GetService("TextChatService").OnBubbleAdded = print end)
        print(sided, (why:gsub("^.-:%d+: ", "")))
        "#,
        0,
        &[
            "Attack 0.001 0.001 5",
            "TextSize 2 1 100",
            "Segments 2 1 1000",
            "CameraMinZoomDistance 0.5 400",
            "ReleasedThreshold 0.5 0",
            "Shiny 20 20 0.5",
            "MaskWeight 0",
            "MinDistance 11 0 3.40282e+38",
            "AnchorPoint 0, 1",
            "DragAxis 0, 1 1, 0",
            "OrthographicSize 35",
            "HatAccessory 7,1",
            "AttachmentForward 0, 1, 0 1, 0, 0",
            "TextColor Bright blue",
            "SideChain nil Sound",
            "PlayerToHideFrom HideFromPlayer can only be of type Player",
            "LeftLeg nil",
            "1",
            "-1",
            "2",
            "6",
            "false TextChatService.OnBubbleAdded can only be implemented on the client",
        ],
    );
}
