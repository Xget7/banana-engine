//! Humanoid members: limb queries, movement velocity, floor-relative
//! velocity, statuses, emote playback, R15 body-part replacement and rig
//! building from attachments.

use crate::tests::*;

const RIGS: &str = r#"
local function part(parent, name, class)
    local p = Instance.new(class or "Part")
    p.Name = name
    p.Parent = parent
    return p
end
local function rig(rigType, names)
    local m = Instance.new("Model")
    local h = Instance.new("Humanoid")
    h.RigType = rigType
    h.Parent = m
    local parts = {}
    for _, name in names do
        parts[name] = part(m, name)
    end
    m.Parent = workspace
    return m, h, parts
end
local function vec(v) return string.format("%.2f,%.2f,%.2f", v.X, v.Y, v.Z) end
local R6 = {"Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg", "HumanoidRootPart"}
local R15 = {
    "Head", "UpperTorso", "LowerTorso",
    "LeftUpperArm", "LeftLowerArm", "LeftHand",
    "RightUpperArm", "RightLowerArm", "RightHand",
    "LeftUpperLeg", "LeftLowerLeg", "LeftFoot",
    "RightUpperLeg", "RightLowerLeg", "RightFoot",
    "HumanoidRootPart",
}
"#;

#[track_caller]
fn expect_rigs(source: &str, lines: &[&str]) {
    expect(&format!("{RIGS}{source}"), 0, lines);
}

#[test]
fn get_limb_maps_r6_and_r15_parts_and_rejects_outsiders() {
    expect_rigs(
        r#"
        local m6, h6, p6 = rig(Enum.HumanoidRigType.R6, R6)
        print(h6:GetLimb(p6.Head), h6:GetLimb(p6.Torso), h6:GetLimb(p6["Left Arm"]),
            h6:GetLimb(p6["Right Arm"]), h6:GetLimb(p6["Left Leg"]),
            h6:GetLimb(p6["Right Leg"]), h6:GetLimb(p6.HumanoidRootPart))
        local m15, h15, p15 = rig(Enum.HumanoidRigType.R15, R15)
        print(h15:GetLimb(p15.Head), h15:GetLimb(p15.UpperTorso), h15:GetLimb(p15.LowerTorso),
            h15:GetLimb(p15.LeftUpperArm), h15:GetLimb(p15.LeftLowerArm), h15:GetLimb(p15.LeftHand),
            h15:GetLimb(p15.RightUpperArm), h15:GetLimb(p15.RightLowerArm), h15:GetLimb(p15.RightHand))
        print(h15:GetLimb(p15.LeftUpperLeg), h15:GetLimb(p15.LeftLowerLeg), h15:GetLimb(p15.LeftFoot),
            h15:GetLimb(p15.RightUpperLeg), h15:GetLimb(p15.RightLowerLeg), h15:GetLimb(p15.RightFoot),
            h15:GetLimb(p15.HumanoidRootPart))
        local folder = Instance.new("Folder")
        folder.Name = "Head"
        folder.Parent = m15
        local accessory = Instance.new("Accessory")
        accessory.Name = "Hat"
        accessory.Parent = m15
        print(h15:GetLimb(folder), h15:GetLimb(accessory))
        local outside = Instance.new("Part")
        outside.Name = "Head"
        outside.Parent = workspace
        print((pcall(h15.GetLimb, h15, outside)))
        print(pcall(function() return h15:GetLimb(nil) end))
        print(pcall(function() return h15:GetLimb("Head") end))
        local detached = p6.Head
        detached.Parent = nil
        print((pcall(h6.GetLimb, h6, detached)))
        print(pcall(function() return h6:GetLimb(p6["Left Leg"].Parent and p6["Left Leg"]) end))
        print(h6:GetLimb(p6.Torso) == Enum.Limb.Torso, h15:GetLimb(p15.LeftFoot) == Enum.Limb.LeftLeg)
        p6["Left Leg"]:Destroy()
        print((pcall(h6.GetLimb, h6, p6["Left Leg"])))
        "#,
        &[
            "Enum.Limb.Head Enum.Limb.Torso Enum.Limb.LeftArm Enum.Limb.RightArm Enum.Limb.LeftLeg Enum.Limb.RightLeg Enum.Limb.Unknown",
            "Enum.Limb.Head Enum.Limb.Torso Enum.Limb.Torso Enum.Limb.LeftArm Enum.Limb.LeftArm Enum.Limb.LeftArm Enum.Limb.RightArm Enum.Limb.RightArm Enum.Limb.RightArm",
            "Enum.Limb.LeftLeg Enum.Limb.LeftLeg Enum.Limb.LeftLeg Enum.Limb.RightLeg Enum.Limb.RightLeg Enum.Limb.RightLeg Enum.Limb.Unknown",
            "Enum.Limb.Unknown Enum.Limb.Unknown",
            "false",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "false",
            "true Enum.Limb.LeftLeg",
            "true true",
            "false",
        ],
    );
}

#[test]
fn get_limb_accepts_a_detached_model_and_rejects_an_unparented_part() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R6, R6)
        m.Parent = nil
        print(h:GetLimb(p.Head))
        local other = Instance.new("Part")
        other.Name = "Head"
        print((pcall(h.GetLimb, h, other)))
        "#,
        &["Enum.Limb.Head", "false"],
    );
}

#[test]
fn limb_queries_classify_names_independently_of_rig_type() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R6, {"Left Arm", "UpperTorso", "RightHand", "LeftFoot"})
        m.Parent = nil
        for _, rigType in Enum.HumanoidRigType:GetEnumItems() do
            h.RigType = rigType
            print(h:GetLimb(p["Left Arm"]), h:GetLimb(p.UpperTorso), h:GetLimb(p.RightHand), h:GetLimb(p.LeftFoot))
            print(h:GetBodyPartR15(p["Left Arm"]), h:GetBodyPartR15(p.UpperTorso),
                h:GetBodyPartR15(p.RightHand), h:GetBodyPartR15(p.LeftFoot))
        end
        "#,
        &[
            "Enum.Limb.LeftArm Enum.Limb.Torso Enum.Limb.RightArm Enum.Limb.LeftLeg",
            "Enum.BodyPartR15.Unknown Enum.BodyPartR15.UpperTorso Enum.BodyPartR15.RightHand Enum.BodyPartR15.LeftFoot",
            "Enum.Limb.LeftArm Enum.Limb.Torso Enum.Limb.RightArm Enum.Limb.LeftLeg",
            "Enum.BodyPartR15.Unknown Enum.BodyPartR15.UpperTorso Enum.BodyPartR15.RightHand Enum.BodyPartR15.LeftFoot",
        ],
    );
}

#[test]
fn get_body_part_r15_maps_r15_names_and_rejects_outsiders() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        print(h:GetBodyPartR15(p.Head), h:GetBodyPartR15(p.UpperTorso), h:GetBodyPartR15(p.LowerTorso),
            h:GetBodyPartR15(p.LeftFoot), h:GetBodyPartR15(p.LeftLowerLeg), h:GetBodyPartR15(p.LeftUpperLeg))
        print(h:GetBodyPartR15(p.RightFoot), h:GetBodyPartR15(p.RightLowerLeg), h:GetBodyPartR15(p.RightUpperLeg),
            h:GetBodyPartR15(p.LeftHand), h:GetBodyPartR15(p.LeftLowerArm), h:GetBodyPartR15(p.LeftUpperArm))
        print(h:GetBodyPartR15(p.RightHand), h:GetBodyPartR15(p.RightLowerArm), h:GetBodyPartR15(p.RightUpperArm),
            h:GetBodyPartR15(p.HumanoidRootPart))
        local extra = part(m, "Left Wing")
        local folder = Instance.new("Folder")
        folder.Name = "Head"
        folder.Parent = m
        local outside = part(workspace, "Head")
        print(h:GetBodyPartR15(extra), h:GetBodyPartR15(folder), (pcall(h.GetBodyPartR15, h, outside)))
        local owned = part(m, "Head")
        owned.Parent = nil
        print((pcall(h.GetBodyPartR15, h, owned)))
        owned:Destroy()
        print((pcall(h.GetBodyPartR15, h, owned)))
        print(pcall(function() return h:GetBodyPartR15(nil) end))
        print(pcall(function() return h:GetBodyPartR15(5) end))
        local m6, h6, p6 = rig(Enum.HumanoidRigType.R6, R6)
        print(h6:GetBodyPartR15(p6.Head), h6:GetBodyPartR15(p6.Torso),
            h6:GetBodyPartR15(p6["Left Arm"]), h6:GetBodyPartR15(p6.HumanoidRootPart))
        "#,
        &[
            "Enum.BodyPartR15.Head Enum.BodyPartR15.UpperTorso Enum.BodyPartR15.LowerTorso Enum.BodyPartR15.LeftFoot Enum.BodyPartR15.LeftLowerLeg Enum.BodyPartR15.LeftUpperLeg",
            "Enum.BodyPartR15.RightFoot Enum.BodyPartR15.RightLowerLeg Enum.BodyPartR15.RightUpperLeg Enum.BodyPartR15.LeftHand Enum.BodyPartR15.LeftLowerArm Enum.BodyPartR15.LeftUpperArm",
            "Enum.BodyPartR15.RightHand Enum.BodyPartR15.RightLowerArm Enum.BodyPartR15.RightUpperArm Enum.BodyPartR15.RootPart",
            "Enum.BodyPartR15.Unknown Enum.BodyPartR15.Unknown false",
            "false",
            "false",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "Enum.BodyPartR15.Head Enum.BodyPartR15.Unknown Enum.BodyPartR15.Unknown Enum.BodyPartR15.RootPart",
        ],
    );
}

#[test]
fn humanoid_property_bounds_apply_to_script_writes() {
    expect(
        r#"
        local h = Instance.new("Humanoid")
        local health = {}
        h:GetPropertyChangedSignal("Health"):Connect(function()
            table.insert(health, h.Health)
        end)
        h.Health = 125
        print(h.Health, h.MaxHealth)
        h.MaxHealth = 25
        print(h.Health, h.MaxHealth)
        h.Health = 120
        h.MaxHealth = -5
        print(h.Health, h.MaxHealth)
        h.Health = 120
        print(h.Health, h.MaxHealth)
        h.MaxHealth = 40
        h.Health = -1
        h.Health = 12.5
        print(h.Health, h.MaxHealth, table.concat(health, "/"))
        for _, name in {"WalkSpeed", "JumpHeight", "JumpPower", "MaxSlopeAngle", "HipHeight"} do
            h[name] = -1
            local lower = h[name]
            h[name] = 1001
            print(name, lower, math.round(h[name] * 1000))
        end
        "#,
        0,
        &[
            "100 100",
            "100 25",
            "25 0",
            "0 0",
            "12.5 40 25/0/12.5",
            "WalkSpeed 0 1001000",
            "JumpHeight 0 1001000",
            "JumpPower 0 1000000",
            "MaxSlopeAngle 0 89900",
            "HipHeight -1 1001000",
        ],
    );
}

#[test]
fn humanoid_property_bounds_apply_on_server_and_client() {
    let source = r#"
        local h = Instance.new("Humanoid")
        h.Health = 125
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth))
        h.MaxHealth = 60
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth))
        h.Health = 50
        h.MaxHealth = 25
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth))
        h.MaxHealth = -5
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth))
        h.MaxHealth = 80
        h.Health = 120
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth))
        h.WalkSpeed = -1
        h.JumpPower = 1001
        h.JumpHeight = -5
        h.MaxSlopeAngle = 1001
        h.HipHeight = -5
        h.Health = 12.5
        print(tostring(h.Health) .. "/" .. tostring(h.MaxHealth), h.WalkSpeed,
            h.JumpPower, h.JumpHeight, math.round(h.MaxSlopeAngle * 1000), h.HipHeight)
        "#;
    let expected = [
        "100/100",
        "100/60",
        "50/25",
        "50/0",
        "80/80",
        "12.5/80 0 1000 0 89900 -5",
    ];
    for client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        assert_eq!(finish(&rt, 0), expected, "client={client}");
    }
}

#[test]
fn get_move_velocity_is_intended_direction_times_walkspeed() {
    expect_rigs(
        r#"
        local m, h = rig(Enum.HumanoidRigType.R6, R6)
        print(vec(h:GetMoveVelocity()))
        h.WalkSpeed = 16
        h:Move(Vector3.new(1, 0, 0))
        print(vec(h:GetMoveVelocity()), vec(h:GetMoveVelocity()))
        h:Move(Vector3.new(0, 1, -0.5))
        print(vec(h:GetMoveVelocity()))
        h:Move(Vector3.new(0, 0, 0))
        print(vec(h:GetMoveVelocity()))
        h.WalkSpeed = 0
        h:Move(Vector3.new(1, 0, 0))
        print(vec(h:GetMoveVelocity()))
        h.WalkSpeed = -4
        print(vec(h:GetMoveVelocity()))
        h.WalkSpeed = 24
        h:Move(Vector3.new(-1, 0, 0))
        print(vec(h:GetMoveVelocity()))
        local m2, h2 = rig(Enum.HumanoidRigType.R15, R15)
        print(vec(h2:GetMoveVelocity()))
        "#,
        &[
            "0.00,0.00,0.00",
            "16.00,0.00,0.00 16.00,0.00,0.00",
            "0.00,0.00,-8.00",
            "0.00,0.00,0.00",
            "0.00,0.00,0.00",
            "0.00,0.00,0.00",
            "-24.00,0.00,0.00",
            "0.00,0.00,0.00",
        ],
    );
}

#[test]
fn status_members_keep_a_status_model_and_fire_events() {
    expect_rigs(
        r#"
        local m, h = rig(Enum.HumanoidRigType.R6, R6)
        local log = {}
        h.StatusAdded:Connect(function(s) table.insert(log, "added " .. s.Name) end)
        h.StatusRemoved:Connect(function(s) table.insert(log, "removed " .. s.Name) end)
        h.CustomStatusAdded:Connect(function(s) table.insert(log, "cadded " .. s) end)
        h.CustomStatusRemoved:Connect(function(s) table.insert(log, "cremoved " .. s) end)
        local function statuses()
            local out = {}
            for _, s in h:GetStatuses() do table.insert(out, s) end
            return table.concat(out, ",")
        end
        print(statuses(), h:HasStatus(), h:HasStatus(Enum.Status.Poison),
            h:HasCustomStatus("Bleed"), h:FindFirstChild("Status"))
        print(h:AddStatus(), h:AddStatus(Enum.Status.Poison), statuses(),
            h:HasStatus(Enum.Status.Poison), h:HasStatus())
        print(h:AddStatus(Enum.Status.Poison), h:AddStatus(Enum.Status.Confusion),
            h:AddCustomStatus("Bleed"), h:AddCustomStatus("Poison"))
        print(statuses(), h:HasStatus(Enum.Status.Confusion), h:HasCustomStatus("Bleed"))
        local status = h:FindFirstChild("Status")
        print(status.ClassName, status.Name, status.Poison.ClassName, status.Poison.Value)
        print(pcall(function() return h:AddStatus("Nope") end))
        print(pcall(function() return h:AddStatus(9) end))
        print(pcall(function() return h:AddCustomStatus(nil) end))
        print(h:RemoveCustomStatus("Bleed"), h:RemoveCustomStatus("Bleed"),
            h:HasCustomStatus("Bleed"), statuses())
        print(h:RemoveStatus(Enum.Status.Confusion), h:RemoveStatus(Enum.Status.Confusion),
            h:HasStatus(Enum.Status.Confusion), statuses())
        print(h:RemoveStatus(), h:HasStatus(Enum.Status.Poison), #h:GetStatuses())
        print(table.concat(log, "|"))
        status:Destroy()
        print(h:GetStatuses()[1], h:AddStatus(Enum.Status.Poison),
            h:FindFirstChild("Status") ~= status, h:HasStatus(Enum.Status.Poison))
        h:Destroy()
        print(pcall(function() return h:HasStatus(Enum.Status.Poison) end))
        "#,
        &[
            " false false false nil",
            "true false Poison true true",
            "false true true false",
            "Poison,Confusion,Bleed true true",
            "Status Status BoolValue true",
            "false Unable to cast string to Status",
            "false Unable to cast double to Status",
            "false Argument 1 missing or nil",
            "true false false Poison,Confusion",
            "true false false Poison",
            "true false 0",
            "added Poison|added Confusion|cadded Bleed|cremoved Bleed|removed Confusion|removed Poison",
            "nil true true true",
            "true false",
        ],
    );
}

#[test]
fn replace_body_part_r15_swaps_rig_part_and_scales_it() {
    expect_rigs(
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.Parent = m
        local root = part(m, "HumanoidRootPart")
        root.CFrame = CFrame.new(0, 3, 0)
        local leg = part(m, "LeftUpperLeg")
        leg.Color = Color3.new(1, 0, 0)
        leg.CanCollide = false
        leg.CFrame = CFrame.new(0.5, 2, 0)
        local decal = part(leg, "Damage", "Decal")
        local hip = part(leg, "LeftHip", "Motor6D")
        hip.C0 = root.CFrame:ToObjectSpace(leg.CFrame)
        hip.Part0 = root
        hip.Part1 = leg
        local d = Instance.new("HumanoidDescription")
        d.BodyTypeScale = 0
        d.HeightScale = 2
        d.Parent = h
        m.Parent = workspace
        local replacement = part(workspace, "LeftUpperLeg")
        replacement.Size = Vector3.new(1, 3, 1)
        print(h:GetBodyPartR15(leg), h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, replacement))
        print(leg.Parent, replacement.Parent == m, replacement == leg)
        print(replacement.Size == Vector3.new(1, 6, 1), replacement.Color == Color3.new(1, 0, 0),
            replacement.CanCollide, replacement.CFrame.Position == Vector3.new(0.5, 2, 0))
        print(decal.Parent == replacement, hip.Parent == replacement,
            hip.Part1 == replacement, hip.Part0 == root, h:GetBodyPartR15(replacement))
        local again = part(workspace, "LeftUpperLeg")
        again.Size = Vector3.new(1, 1, 1)
        print(h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, again))
        local wrong = part(workspace, "Head")
        print(h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, wrong),
            h:ReplaceBodyPartR15(Enum.BodyPartR15.Unknown, wrong),
            h:ReplaceBodyPartR15(Enum.BodyPartR15.RightHand, part(workspace, "RightHand")))
        print(pcall(function() return h:ReplaceBodyPartR15(Enum.BodyPartR15.Head, nil) end))
        print((pcall(h.ReplaceBodyPartR15,h,Enum.BodyPartR15.Head,Instance.new("Folder"))))
        print(pcall(function() return h:ReplaceBodyPartR15("NotABodyPart", wrong) end))
        print(h:ReplaceBodyPartR15("LeftUpperLeg", again), h:ReplaceBodyPartR15("LeftUpperLeg", leg), again.Parent == m)
        local m6 = Instance.new("Model")
        local h6 = Instance.new("Humanoid")
        h6.RigType = Enum.HumanoidRigType.R6
        h6.Parent = m6
        part(m6, "Head")
        m6.Parent = workspace
        local head = part(workspace, "Head")
        print(h6:ReplaceBodyPartR15(Enum.BodyPartR15.Head, head), head.Parent == m6)
        "#,
        &[
            "Enum.BodyPartR15.LeftUpperLeg true",
            "nil true false",
            "true true false true",
            "true true true true Enum.BodyPartR15.LeftUpperLeg",
            "true",
            "false false false",
            "false Argument 2 missing or nil",
            "false",
            "false Unable to cast string to BodyPartR15",
            "false false true",
            "false false",
        ],
    );
}

#[test]
fn play_emote_uses_the_applied_description_and_reports_missing_emotes() {
    expect_rigs(
        r#"
        local m, h = rig(Enum.HumanoidRigType.R15, R15)
        local d = Instance.new("HumanoidDescription")
        d:SetEmotes({Wave = {12345}, Point = {77, 88}, Invalid = {0}})
        h:ApplyDescriptionAsync(d)
        d:RemoveEmote("Wave")
        local played = {}
        h.AnimationPlayed:Connect(function(track) table.insert(played, track.Name) end)
        print((pcall(h.PlayEmoteAsync,h,"Nope")), (pcall(h.PlayEmote,h,"Nope")), h:PlayEmoteAsync("Invalid"))
        print(h:PlayEmote("Point"), h:PlayEmoteAsync("Wave"))
        local animator = h:FindFirstChildOfClass("Animator")
        local tracks = h:GetPlayingAnimationTracks()
        print(animator ~= nil, #tracks, tracks[1].Name, tracks[1].IsPlaying,
            tracks[1].Animation.AnimationId, tracks[2].Name, tracks[2].Animation.AnimationId)
        print(table.concat(played, ","))
        print((pcall(h.PlayEmoteAsync,h,nil)), (pcall(h.PlayEmoteAsync,h,{})))
        local _, h2 = rig(Enum.HumanoidRigType.R6, R6)
        print((pcall(h2.PlayEmoteAsync,h2,"Wave")))
        "#,
        &[
            "false false false",
            "true true",
            "true 2 Point true rbxassetid://77 Wave rbxassetid://12345",
            "Point,Wave",
            "false false",
            "false",
        ],
    );
}

#[test]
fn play_emote_reports_unknown_names_per_method_and_environment() {
    let source = r#"
        local h = Instance.new("Humanoid")
        local names = {"BananaAbsentEmote", "Missing Emote", "Wave"}
        for _, method in {"PlayEmote", "PlayEmoteAsync"} do
            local ok, err = pcall(function() return h[method](h) end)
            print(method, "missing", ok, err)
            ok, err = pcall(function() return h[method](h, nil) end)
            print(method, "nil", ok, err)
            for _, name in names do
                ok, err = pcall(function() return h[method](h, name) end)
                print(method, name, ok, err)
            end
        end
        h:Destroy()
        print("done")
        "#;
    let expected = [
        "PlayEmote missing false Argument 1 missing or nil",
        "PlayEmote nil false Argument 1 missing or nil",
        "PlayEmote BananaAbsentEmote false No emote exists with name BananaAbsentEmote",
        "PlayEmote Missing Emote false No emote exists with name Missing Emote",
        "PlayEmote Wave false No emote exists with name Wave",
        "PlayEmoteAsync missing false Argument 1 missing or nil",
        "PlayEmoteAsync nil false Argument 1 missing or nil",
        "PlayEmoteAsync BananaAbsentEmote false No emote exists with name BananaAbsentEmote",
        "PlayEmoteAsync Missing Emote false No emote exists with name Missing Emote",
        "PlayEmoteAsync Wave false No emote exists with name Wave",
        "done",
    ];
    for client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        assert_eq!(finish(&rt, 0), expected, "client={client}");
    }
}

#[test]
fn build_rig_from_attachments_creates_motor6d_tree_once() {
    expect_rigs(
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.Parent = m
        local root = part(m, "HumanoidRootPart")
        root.CFrame = CFrame.new(0, 3, 0)
        local lower = part(m, "LowerTorso")
        lower.CFrame = CFrame.new(0, 4, 0)
        local head = part(m, "Head")
        head.CFrame = CFrame.new(0, 6, 0)
        local function attachment(owner, name, y)
            local a = part(owner, name, "Attachment")
            a.CFrame = CFrame.new(0, y, 0)
            return a
        end
        local rootWaist = attachment(root, "WaistRigAttachment", 0)
        local lowerWaist = attachment(lower, "WaistRigAttachment", 1)
        local lowerNeck = attachment(lower, "NeckRigAttachment", 1)
        local headNeck = attachment(head, "NeckRigAttachment", -0.5)
        attachment(head, "HairAttachment", 0.6)
        m.Parent = workspace
        h:BuildRigFromAttachments()
        local waist = lower:FindFirstChild("Waist")
        local neck = head:FindFirstChild("Neck")
        print(waist and waist.ClassName, waist.Parent == lower,
            waist.Part0 == root, waist.Part1 == lower,
            waist.C0.Position == rootWaist.Position, waist.C1.Position == lowerWaist.Position)
        print(neck and neck.ClassName, neck.Parent == head,
            neck.Part0 == lower, neck.Part1 == head,
            neck.C0.Position == lowerNeck.Position, neck.C1.Position == headNeck.Position)
        print(#root:GetChildren() == 1, #lower:GetChildren(), #head:GetChildren())
        h:BuildRigFromAttachments()
        print(#lower:GetChildren(), #head:GetChildren(),
            lower:FindFirstChild("Waist").Part0 == root)
        local m2 = Instance.new("Model")
        local h2 = Instance.new("Humanoid")
        h2.Parent = m2
        m2.Parent = workspace
        print(pcall(function() return h2:BuildRigFromAttachments() end))
        "#,
        &[
            "Motor6D true true true true true",
            "Motor6D true true true true true",
            "true 3 3",
            "3 3 true",
            "false Humanoid has no HumanoidRootPart.",
        ],
    );
}

#[test]
fn all_humanoid_calls_reach_their_own_validation() {
    expect_rigs(
        r#"
        local _, h = rig(Enum.HumanoidRigType.R15, R15)
        for _, method in {"AddCustomStatus", "AddStatus", "HasCustomStatus", "HasStatus",
            "RemoveCustomStatus", "RemoveStatus", "GetLimb", "GetBodyPartR15",
            "PlayEmote", "PlayEmoteAsync", "ReplaceBodyPartR15", "ApplyAvatarRulesAsync"} do
            local ok, err = pcall(h[method], h, false)
            if ok or string.find(tostring(err), "not implemented") then print(method, ok, err) end
        end
        for _, method in {"GetMoveVelocity", "GetRelativeVelocityAtFloor", "GetStatuses", "BuildRigFromAttachments"} do
            local ok, err = pcall(h[method], h)
            if not ok then print(method, err) end
            assert(not pcall(h[method], workspace))
        end
        "#,
        &[],
    );
}

#[test]
fn actual_velocity_uses_the_root_and_intent_tracks_a_moving_goal() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, {"HumanoidRootPart"})
        local root = p.HumanoidRootPart
        root.CFrame = CFrame.new()
        root.AssemblyLinearVelocity = Vector3.new(-1, 3, 2)
        local target = part(workspace,"Goal")
        target.Position = Vector3.new(0, 5, 10)
        h:MoveTo(target.Position,target)
        print(h:GetMoveVelocity(), h:GetRelativeVelocityAtFloor())
        target.Position = Vector3.new(20, 5, 0)
        print(h:GetMoveVelocity(), h:GetRelativeVelocityAtFloor())
        root:Destroy()
        print(h:GetRelativeVelocityAtFloor())
        "#,
        &["0, 0, 16 -1, 3, 2", "16, 0, 0 -1, 3, 2", "0, 0, 0"],
    );
}

#[test]
fn rig_rebuild_recolors_and_scales_without_compounding() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, {"HumanoidRootPart","LeftFoot"})
        local foot, root = p.LeftFoot, p.HumanoidRootPart
        local a = part(root,"AnkleRigAttachment","Attachment")
        local b = part(foot,"AnkleRigAttachment","Attachment")
        b.CFrame = CFrame.new(0, 1, 0)
        local size = foot.Size
        local height = part(h,"BodyHeightScale","NumberValue")
        height.Value = 2
        local color = part(m,"Body Colors","BodyColors")
        color.LeftLegColor3 = Color3.new(1,0,0)
        h:BuildRigFromAttachments()
        local motor = foot.Ankle
        h:BuildRigFromAttachments()
        print(foot.Size.Y == size.Y * 2, motor.C1.Position.Y, motor == foot.Ankle, foot.Color == color.LeftLegColor3)
        height.Value = 1
        h:BuildRigFromAttachments()
        print(foot.Size == size, motor.C1.Position.Y, motor == foot.Ankle)
        "#,
        &["true 2 true true", "true 1 true"],
    );
}

#[test]
fn avatar_collision_rules_validate_before_mutation_and_restore_flags() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15,R15)
        p.Head.CanTouch = false
        local rules = {CollisionMode=Enum.AvatarSettingsCollisionMode.SingleCollider,
            SingleColliderSize=Vector3.new(2,4,1), TouchAndQueryDetectionMode="UseHitbox"}
        local tree = {AvatarRules={AvatarCollisionRules=rules}}
        h:ApplyAvatarRulesAsync(tree)
        local box = m.CollisionPart
        print(box.Size, box.Weld.Part0 == p.HumanoidRootPart, box.Weld.Part1 == box)
        print(box.CanCollide, box.CanTouch, m.HitboxPart.CanQuery, m.HitboxPart.CanCollide, p.Head.CanCollide, p.Head.CanQuery)
        local ok, err = pcall(h.ApplyAvatarRulesAsync,h,{AvatarRules={AvatarCollisionRules={
            CollisionMode="Invalid", SingleColliderSize=-5, BadProperty=true}}})
        print(ok, string.find(err,"CollisionMode")~=nil, string.find(err,"SingleColliderSize")~=nil,
            string.find(err,"BadProperty")~=nil, box==m.CollisionPart)
        rules.CollisionMode="SingleCollider"
        rules.TouchAndQueryDetectionMode=1
        h:ApplyAvatarRulesAsync(tree)
        print(box.Parent,m.CollisionPart.CanTouch,m:FindFirstChild("HitboxPart"))
        h:ApplyAvatarRulesAsync()
        print(m:FindFirstChild("CollisionPart"),p.Head.CanCollide,p.Head.CanTouch,p.Head.CanQuery)
        p.HumanoidRootPart:Destroy()
        print((pcall(h.ApplyAvatarRulesAsync,h,tree)))
        local r6, old = rig(Enum.HumanoidRigType.R6,R6)
        old:ApplyAvatarRulesAsync(tree)
        print(r6:FindFirstChild("CollisionPart"))
        "#,
        &[
            "2, 4, 1 true true",
            "true false true false false false",
            "false true true true true",
            "nil true nil",
            "nil true false true",
            "false",
            "nil",
        ],
    );
}

#[test]
fn avatar_rules_instances_are_snapshots_and_reject_malformed_trees() {
    expect_rigs(
        r#"
        local m,h=rig(Enum.HumanoidRigType.R15,R15)
        local tree=Instance.new("AvatarRules")
        print((pcall(h.ApplyAvatarRulesAsync,h,tree)))
        local category=Instance.new("AvatarCollisionRules",tree)
        category.CollisionMode=Enum.AvatarSettingsCollisionMode.SingleCollider
        category.SingleColliderSize=Vector3.new(3,4,2)
        h:ApplyAvatarRulesAsync(tree)
        category.SingleColliderSize=Vector3.new(2,2,2)
        print(m.CollisionPart.Size)
        local duplicate=Instance.new("AvatarCollisionRules",tree)
        print((pcall(h.ApplyAvatarRulesAsync,h,tree)),m.CollisionPart.Size)
        duplicate:Destroy()
        h:ApplyAvatarRulesAsync(tree)
        print(m.CollisionPart.Size)
        "#,
        &["false", "3, 4, 2", "false 3, 4, 2", "2, 2, 2"],
    );
}

#[test]
fn client_can_only_apply_rules_to_humanoids_it_created() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        &format!("{RIGS} local m,h=rig(Enum.HumanoidRigType.R15,R15) m.Name='ServerRig'"),
        None,
    )
    .unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.Client",&format!("{RIGS} {}",r#"
        local tree={AvatarRules={AvatarCollisionRules={CollisionMode="SingleCollider"}}}
        local server=workspace.ServerRig
        local clone=server:Clone()
        clone.Parent=workspace
        local m,h=rig(Enum.HumanoidRigType.R15,R15)
        print((pcall(server.Humanoid.ApplyAvatarRulesAsync,server.Humanoid,tree)),server:FindFirstChild("CollisionPart"))
        clone.Humanoid:ApplyAvatarRulesAsync(tree)
        h:ApplyAvatarRulesAsync(tree)
        print(clone.CollisionPart.CanCollide,m.CollisionPart.CanCollide)
        "#),None).unwrap();
    assert_eq!(finish(&rt, 0), ["false nil", "true true"]);
}

#[test]
fn dead_controller_releases_hitbox_and_applies_body_collision_decision() {
    use rook_physics::humanoid::{Report, State};
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Setup",&format!("{RIGS} {}",r#"
        local m,h,p=rig(Enum.HumanoidRigType.R15,R15)
        m.Name="Rig"
        h.BreakJointsOnDeath=true
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider",TouchAndQueryDetectionMode="UseHitbox",BodyPartsCollidableOnDeath=false}}})
        print(m.HitboxPart.CanTouch,m.CollisionPart.CanCollide)
    "#),None).unwrap();
    let humanoid = {
        let w = rt.world();
        let m = w.dom.find_first_child(w.dom.root(), "Rig", true).unwrap();
        w.dom.find_first_child_of_class(m, "Humanoid").unwrap()
    };
    rt.humanoids_stepped(vec![Report {
        humanoid,
        state: State::Dead,
        changes: vec![(State::Running, State::Dead)],
        floor_material: None,
        speed: 0.0,
        clear_jump: false,
        clear_sit: false,
    }]);
    rt.run_source("Workspace.Check",r#"
        local m=workspace.Rig
        print(m:FindFirstChild("HitboxPart"),m:FindFirstChild("CollisionPart"),m.Head.CanCollide,m.HumanoidRootPart.CanCollide)
    "#,None).unwrap();
    assert_eq!(finish(&rt, 0), ["true true", "nil nil false false"]);
}
