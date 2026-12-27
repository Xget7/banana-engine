use crate::tests::api::*;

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
