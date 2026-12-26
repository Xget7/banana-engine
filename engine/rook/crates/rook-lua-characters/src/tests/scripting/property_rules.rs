use crate::tests::*;

#[test]
fn a_humanoid_entering_workspace_stops_its_limbs_colliding() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
