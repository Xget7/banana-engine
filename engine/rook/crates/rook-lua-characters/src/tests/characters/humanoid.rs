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
            "false GetLimb must be passed a non-nil part.",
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
            "false GetBodyPartR15 must be passed a non-nil part.",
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
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
fn status_methods_keep_nothing_and_answer_false() {
    expect_rigs(
        r#"
        local m, h = rig(Enum.HumanoidRigType.R6, R6)
        local events = {}
        for _, name in {"StatusAdded", "StatusRemoved", "CustomStatusAdded", "CustomStatusRemoved"} do
            h[name]:Connect(function() table.insert(events, name) end)
        end
        print("initial", #h:GetStatuses(), h:HasStatus(), h:HasStatus(Enum.Status.Poison), h:HasCustomStatus("Bleed"))
        print("add", h:AddStatus(), h:AddStatus(Enum.Status.Poison), h:AddStatus(Enum.Status.Confusion),
            h:AddCustomStatus("Bleed"), h:AddCustomStatus(7))
        print("kept", #h:GetStatuses(), h:HasStatus(Enum.Status.Poison), h:HasCustomStatus("Bleed"), h:FindFirstChild("Status"))
        print("remove", h:RemoveStatus(), h:RemoveStatus(Enum.Status.Poison), h:RemoveCustomStatus("Bleed"))
        print("string", h:AddStatus("Nope"), h:HasStatus("Nope"), h:RemoveStatus("Nope"))
        print("number", pcall(function() return h:AddStatus(9) end))
        print("table", pcall(function() return h:AddStatus({}) end))
        print("missing", pcall(function() return h:AddCustomStatus() end))
        print("nil", pcall(function() return h:AddCustomStatus(nil) end))
        print("events", #events)
        "#,
        &[
            "initial 0 false false false",
            "add false false false false false",
            "kept 0 false false nil",
            "remove false false false",
            "string false false false",
            "number false Unable to cast double to Status",
            "table false Unable to cast Array to Status",
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "events 0",
        ],
    );
}

#[test]
fn limb_queries_name_a_nil_part() {
    expect_rigs(
        r#"
        local m, h = rig(Enum.HumanoidRigType.R15, R15)
        for _, method in {"GetLimb", "GetBodyPartR15"} do
            print(pcall(function() return h[method](h, nil) end))
            print(pcall(function() return h[method](h) end))
        end
        "#,
        &[
            "false GetLimb must be passed a non-nil part.",
            "false Argument 1 missing or nil",
            "false GetBodyPartR15 must be passed a non-nil part.",
            "false Argument 1 missing or nil",
        ],
    );
}

#[test]
fn replace_body_part_r15_puts_the_part_in_as_it_is() {
    expect_rigs(
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.Parent = m
        local root = part(m, "HumanoidRootPart")
        root.CFrame = CFrame.new(0, 3, 0)
        m.PrimaryPart = root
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
        print("swap", h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, replacement))
        print("swapped", leg.Parent == nil, replacement.Parent == m, replacement.Size, replacement.Color == leg.Color,
            replacement.CanCollide, replacement.Position)
        print("left", decal.Parent == replacement, hip.Parent == replacement, hip.Part1 == replacement, hip.Part0 == root,
            h:GetBodyPartR15(replacement).Name)
        local again = part(workspace, "LeftUpperLeg")
        print("again", h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, again))
        local other = part(workspace, "Head")
        print("other name", h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, other), other.Parent == m, again.Parent)
        print("unknown", h:ReplaceBodyPartR15(Enum.BodyPartR15.Unknown, other))
        print("absent", h:ReplaceBodyPartR15(Enum.BodyPartR15.RightHand, Instance.new("Part")))
        print("nil", pcall(function() return h:ReplaceBodyPartR15(Enum.BodyPartR15.Head, nil) end))
        print("folder", pcall(function() return h:ReplaceBodyPartR15(Enum.BodyPartR15.Head, Instance.new("Folder")) end))
        print("enum", pcall(function() return h:ReplaceBodyPartR15("NotABodyPart", other) end))
        print("missing", pcall(function() return h:ReplaceBodyPartR15() end))
        local r6, h6 = rig(Enum.HumanoidRigType.R6, R6)
        local head = part(workspace, "Head")
        print("r6", h6:ReplaceBodyPartR15(Enum.BodyPartR15.Head, head), head.Parent == r6)
        "#,
        &[
            "swap true",
            "swapped true true 1, 3, 1 false false 0, 0, 0",
            "left false false false true LeftUpperLeg",
            "again true",
            "other name true true nil",
            "unknown false",
            "absent false",
            "nil false ReplaceBodyPartR15 must be passed a non-nil BasePart.",
            "folder false ReplaceBodyPartR15 must be passed a non-nil BasePart.",
            "enum false Unable to cast string to BodyPartR15",
            "missing false Argument 1 missing or nil",
            "r6 false false",
        ],
    );
}

#[test]
fn replace_body_part_r15_joins_a_part_with_rig_attachments() {
    expect_rigs(
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.Parent = m
        local root = part(m, "HumanoidRootPart")
        root.CFrame = CFrame.new(0, 3, 0)
        local leg, foot = part(m, "LeftUpperLeg"), part(m, "LeftFoot")
        local function attachment(owner, name, y)
            local a = part(owner, name, "Attachment")
            a.CFrame = CFrame.new(0, y, 0)
        end
        attachment(root, "LeftHipRigAttachment", -1)
        attachment(leg, "LeftHipRigAttachment", 1)
        attachment(leg, "LeftAnkleRigAttachment", -1)
        attachment(foot, "LeftAnkleRigAttachment", 0.5)
        m.Parent = workspace
        h:BuildRigFromAttachments()
        local longer = part(workspace, "LeftUpperLeg")
        attachment(longer, "LeftHipRigAttachment", 2)
        attachment(longer, "LeftAnkleRigAttachment", -2)
        print(h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, longer))
        local hip, ankle = longer:FindFirstChild("LeftHip"), foot:FindFirstChild("LeftAnkle")
        print(hip.Part0 == root, hip.Part1 == longer, ankle.Part0 == longer, ankle.Part1 == foot)
        print(longer.Position, foot.Position)
        "#,
        &["true", "true true true true", "0, 0, 0 0, -2.5, 0"],
    );
}

#[test]
fn a_joint_frame_with_nan_never_reaches_a_part_a_body_refit_places() {
    expect_rigs(
        r#"
        local m = Instance.new("Model")
        local h = Instance.new("Humanoid")
        h.RigType = Enum.HumanoidRigType.R15
        h.Parent = m
        local root, leg, held = part(m, "HumanoidRootPart"), part(m, "LeftUpperLeg"), part(m, "Held")
        root.CFrame = CFrame.new(0, 3, 0)
        for _, p in {root, leg} do part(p, "LeftHipRigAttachment", "Attachment") end
        h:BuildRigFromAttachments()
        local weld = Instance.new("Weld")
        weld.Part0, weld.Part1, weld.Parent = root, held, root
        local flat = CFrame.new(0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0)
        local lost = CFrame.new(0/0, 1, 0)
        for _, frames in {{flat, CFrame.identity}, {CFrame.identity, flat}, {lost, CFrame.identity}} do
            weld.C0, weld.C1 = frames[1], frames[2]
            local new = part(nil, "LeftUpperLeg")
            part(new, "LeftHipRigAttachment", "Attachment")
            print(h:ReplaceBodyPartR15(Enum.BodyPartR15.LeftUpperLeg, new), held.CFrame)
        end
        "#,
        &[
            "true 0, 4, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "true 0, 2, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "true 0, 3, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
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
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
        &[
            "AddCustomStatus true false",
            "HasCustomStatus true false",
            "RemoveCustomStatus true false",
        ],
    );
}

#[test]
fn actual_velocity_uses_the_root_and_a_walk_is_no_move_velocity() {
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
        &["0, 0, 0 -1, 3, 2", "0, 0, 0 -1, 3, 2", "0, 0, 0"],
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
fn get_can_collide_on_death_is_reachable_while_absent_from_pinned_reflection() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        local reflection = game:GetService("ReflectionService")
        local listed = false
        for _, method in reflection:GetMethodsOfClass("Humanoid") do
            if method.Name == "GetCanCollideOnDeath" then listed = true end
        end
        local memberOk, member = pcall(function() return h.GetCanCollideOnDeath end)
        print(listed, memberOk, memberOk and type(member) or "missing")
        print(h:GetCanCollideOnDeath(p.Head, true), h:GetCanCollideOnDeath(p.Head, false))
        "#,
        &["false true function", "true false"],
    );
}

#[test]
fn get_can_collide_on_death_follows_r15_avatar_collision_rules() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        local names = {"Head","UpperTorso","LowerTorso","LeftUpperArm","LeftHand","LeftFoot","RightFoot","HumanoidRootPart"}
        local function all(fallback)
            local values = {}
            for _, name in ipairs(names) do
                values[#values + 1] = tostring(h:GetCanCollideOnDeath(p[name], fallback))
            end
            return table.concat(values, "/")
        end
        print("baseline", all(true), all(false))
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="Default", BodyPartsCollidableOnDeath=false, TouchAndQueryDetectionMode="UseParts"}}})
        print("default-off", all(true), all(false))
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="Default", BodyPartsCollidableOnDeath=true}}})
        print("default-on", all(true), all(false))
        for _, mode in ipairs({"UseParts","UseCollider","UseHitbox"}) do
            h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
                CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=true, TouchAndQueryDetectionMode=mode}}})
            local before = p.Head.CanCollide
            print("single-on-" .. mode, all(true), all(false), before == p.Head.CanCollide)
        end
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=false}}})
        print("single-off", all(true), all(false))
        h:ApplyAvatarRulesAsync()
        print("reset", all(true), all(false), m:FindFirstChild("CollisionPart"))
        local tree = Instance.new("AvatarRules")
        local category = Instance.new("AvatarCollisionRules", tree)
        category.CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider
        h:ApplyAvatarRulesAsync(tree)
        print("instance-on", all(true), all(false))
        tree:Destroy()
        h:ApplyAvatarRulesAsync()
        local legacyOk = pcall(h.ApplyAvatarRulesAsync, h, {AvatarRules={AvatarCollisionRules={
            CollisionMode="Legacy"}}})
        print("legacy", legacyOk, all(true), m:FindFirstChild("CollisionPart"))
        "#,
        &[
            "baseline true/true/true/true/true/true/true/true false/false/false/false/false/false/false/false",
            "default-off false/false/false/false/false/false/false/false false/false/false/false/false/false/false/false",
            "default-on true/true/true/true/true/true/true/true false/false/false/false/false/false/false/false",
            "single-on-UseParts true/true/true/true/true/true/true/false true/true/true/true/true/true/true/false true",
            "single-on-UseCollider true/true/true/true/true/true/true/false true/true/true/true/true/true/true/false true",
            "single-on-UseHitbox true/true/true/true/true/true/true/false true/true/true/true/true/true/true/false true",
            "single-off false/false/false/false/false/false/false/false false/false/false/false/false/false/false/false",
            "reset true/true/true/true/true/true/true/true false/false/false/false/false/false/false/false nil",
            "instance-on true/true/true/true/true/true/true/false true/true/true/true/true/true/true/false",
            "legacy true true/true/true/true/true/true/true/true nil",
        ],
    );
}

#[test]
fn get_can_collide_on_death_returns_fallback_for_r6_and_other_parts() {
    expect_rigs(
        r#"
        local m6, h6, p6 = rig(Enum.HumanoidRigType.R6, R6)
        local function r6(fallback)
            return table.concat({
                tostring(h6:GetCanCollideOnDeath(p6.Head, fallback)),
                tostring(h6:GetCanCollideOnDeath(p6.Torso, fallback)),
                tostring(h6:GetCanCollideOnDeath(p6["Left Arm"], fallback)),
                tostring(h6:GetCanCollideOnDeath(p6["Left Leg"], fallback)),
                tostring(h6:GetCanCollideOnDeath(p6.HumanoidRootPart, fallback)),
            }, "/")
        end
        print("r6-baseline", r6(true), r6(false))
        h6:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=false}}})
        print("r6-rules", r6(true), m6:FindFirstChild("CollisionPart"))
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        local accessory = Instance.new("Accessory")
        accessory.Name = "Hat"
        accessory.Parent = m
        local accessoryHandle = part(accessory, "Handle")
        local tool = Instance.new("Tool")
        tool.Name = "Gear"
        tool.Parent = m
        local toolHandle = part(tool, "Handle")
        local custom = part(m, "Tail")
        local torso = part(m, "Torso")
        local holder = Instance.new("Folder")
        holder.Name = "Holder"
        holder.Parent = m
        local nested = part(holder, "Head")
        local outside = part(workspace, "Head")
        local other = Instance.new("Model")
        local foreign = part(other, "Head")
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=true}}})
        local function row(id)
            return tostring(h:GetCanCollideOnDeath(id, true)) .. "/"
                .. tostring(h:GetCanCollideOnDeath(id, false))
        end
        print("extras", row(accessoryHandle), row(toolHandle), row(custom), row(torso),
            row(nested), row(outside), row(foreign))
        print("body", row(p.Head), row(p.HumanoidRootPart))
        local detached = part(m, "Head")
        detached.Parent = nil
        print("detached", row(detached))
        detached:Destroy()
        local nilPart = pcall(function() return h:GetCanCollideOnDeath(nil, true) end)
        local missingPart = pcall(function() return h:GetCanCollideOnDeath() end)
        local missingFallback = pcall(function() return h:GetCanCollideOnDeath(p.Head) end)
        local nilFallback = pcall(function() return h:GetCanCollideOnDeath(p.Head, nil) end)
        local stringFallback = pcall(function() return h:GetCanCollideOnDeath(p.Head, "yes") end)
        local numberFallback = pcall(function() return h:GetCanCollideOnDeath(p.Head, 5) end)
        local folder = Instance.new("Folder")
        folder.Name = "Head"
        folder.Parent = m
        local nonPart = pcall(function() return h:GetCanCollideOnDeath(folder, true) end)
        local nonInstance = pcall(function() return h:GetCanCollideOnDeath("Head", true) end)
        print("invalid", nilPart, missingPart, missingFallback, nilFallback,
            stringFallback, numberFallback, nonPart, nonInstance)
        print("nilPartError", select(2, pcall(function() return h:GetCanCollideOnDeath(nil, true) end)))
        print("missingFallbackError", select(2, pcall(function() return h:GetCanCollideOnDeath(p.Head) end)))
        print("stringFallbackError", select(2, pcall(function() return h:GetCanCollideOnDeath(p.Head, "yes") end)))
        print("numericFallback", h:GetCanCollideOnDeath(custom, 0), h:GetCanCollideOnDeath(custom, 2))
        print("nonPartError", select(2, pcall(function() return h:GetCanCollideOnDeath(folder, true) end)))
        print("nonInstanceError", select(2, pcall(function() return h:GetCanCollideOnDeath("Head", true) end)))
        "#,
        &[
            "r6-baseline true/true/true/true/true false/false/false/false/false",
            "r6-rules true/true/true/true/true nil",
            "extras true/false true/false true/false true/false true/false true/false true/false",
            "body true/true false/false",
            "detached true/false",
            "invalid false false false false false true false false",
            "nilPartError Argument 1 missing or nil",
            "missingFallbackError Argument 2 missing or nil",
            "stringFallbackError Unable to cast string to bool",
            "numericFallback false true",
            "nonPartError Argument 1 is invalid: expected 'BasePart' instance type",
            "nonInstanceError Unable to cast value to Object",
        ],
    );
}

#[test]
fn get_can_collide_on_death_does_not_change_when_the_humanoid_dies() {
    use rook_physics::humanoid::{Report, State};
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        &format!(
            "{RIGS} {}",
            r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        m.Name = "Rig"
        h.BreakJointsOnDeath = true
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", TouchAndQueryDetectionMode="UseHitbox",
            BodyPartsCollidableOnDeath=true}}})
        print("before", h:GetCanCollideOnDeath(p.Head, false),
            h:GetCanCollideOnDeath(p.UpperTorso, false),
            h:GetCanCollideOnDeath(p.HumanoidRootPart, true), p.Head.CanCollide)
    "#
        ),
        None,
    )
    .unwrap();
    let humanoid = {
        let w = rt.world();
        let m = w.dom.find_first_child(w.dom.root(), "Rig", true).unwrap();
        w.dom.find_first_child_of_class(m, "Humanoid").unwrap()
    };
    rt.humanoids_stepped(&[Report {
        humanoid,
        state: State::Dead,
        changes: vec![(State::Running, State::Dead)],
        floor_material: None,
        speed: 0.0,
        clear_jump: false,
        clear_sit: false,
    }]);
    rt.run_source(
        "Workspace.Check",
        r#"
        local m = workspace.Rig
        local h = m.Humanoid
        print("after", h:GetCanCollideOnDeath(m.Head, false),
            h:GetCanCollideOnDeath(m.UpperTorso, false),
            h:GetCanCollideOnDeath(m.HumanoidRootPart, true),
            m.Head.CanCollide, m:FindFirstChild("HitboxPart"), m:FindFirstChild("CollisionPart"))
    "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "before true true false false",
            "after true true false true nil nil",
        ]
    );
}

#[test]
fn client_get_can_collide_on_death_reads_local_and_server_rules_without_bypassing_apply_denial() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        &format!(
            "{RIGS} {}",
            r#"
        local m, h = rig(Enum.HumanoidRigType.R15, R15)
        m.Name = "ServerRig"
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=true}}})
    "#
        ),
        None,
    )
    .unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        &format!(
            "{RIGS} {}",
            r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        h:ApplyAvatarRulesAsync({AvatarRules={AvatarCollisionRules={
            CollisionMode="SingleCollider", BodyPartsCollidableOnDeath=true}}})
        print("local", h:GetCanCollideOnDeath(p.Head, false),
            h:GetCanCollideOnDeath(p.HumanoidRootPart, true))
        local server = workspace.ServerRig
        print("server", server.Humanoid:GetCanCollideOnDeath(server.Head, false),
            server.Humanoid:GetCanCollideOnDeath(server.HumanoidRootPart, true))
        local denied = pcall(server.Humanoid.ApplyAvatarRulesAsync, server.Humanoid, {
            AvatarRules={AvatarCollisionRules={
                CollisionMode="Default", BodyPartsCollidableOnDeath=false}}})
        print("denied", denied, server.Humanoid:GetCanCollideOnDeath(server.Head, true))
    "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["local true false", "server true false", "denied false true",]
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
            "nil false true true",
            "false",
            "nil",
        ],
    );
}

#[test]
fn avatar_rules_arguments_and_missing_roots_are_named() {
    expect_rigs(
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        local function call(label, target, rules)
            print(label, pcall(target.ApplyAvatarRulesAsync, target, rules))
        end
        call("number", h, 5)
        call("string", h, "rules")
        call("part", h, p.Head)
        call("empty", h, {AvatarRules = {}})
        p.HumanoidRootPart:Destroy()
        local tree = {AvatarRules = {AvatarCollisionRules = {CollisionMode = "SingleCollider"}}}
        call("rootless", h, tree)
        call("loose", Instance.new("Humanoid"), tree)
        "#,
        &[
            "number false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
            "string false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
            "part false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
            "empty false Humanoid::ApplyAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category",
            "rootless false Humanoid::ApplyAvatarRulesAsync() Humanoid has no HumanoidRootPart",
            "loose false AvatarSettings service not found",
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
fn apply_avatar_rules_requires_datamodel_ancestry_and_preserves_state() {
    let source = format!(
        "{RIGS} {}",
        r#"
        local m, h, p = rig(Enum.HumanoidRigType.R15, R15)
        local tableRules = {AvatarRules={AvatarCollisionRules={
            CollisionMode=Enum.AvatarSettingsCollisionMode.SingleCollider,
            SingleColliderSize=Vector3.new(2,4,1),
            BodyPartsCollidableOnDeath=false,
            TouchAndQueryDetectionMode="UseHitbox",
        }}}
        local tree = Instance.new("AvatarRules")
        local category = Instance.new("AvatarCollisionRules", tree)
        category.CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider
        category.SingleColliderSize = Vector3.new(3,5,2)
        local function state()
            local box = m:FindFirstChild("CollisionPart")
            local hit = m:FindFirstChild("HitboxPart")
            return tostring(box ~= nil) .. "/"
                .. tostring(hit ~= nil) .. "/"
                .. tostring(h:GetCanCollideOnDeath(p.Head, true)) .. "/"
                .. tostring(h:GetCanCollideOnDeath(p.HumanoidRootPart, true)) .. "/"
                .. tostring(box and box.Size) .. "/"
                .. tostring(p.Head.CanCollide)
        end
        local function call(label, rules)
            local ok, err = pcall(h.ApplyAvatarRulesAsync, h, rules)
            print(label, ok, tostring(err), state())
        end
        m.Parent = nil
        call("detached-table", tableRules)
        call("detached-instance", tree)
        call("detached-nil", nil)
        local folder = Instance.new("Folder")
        m.Parent = folder
        call("detached-folder", tableRules)
        m.Parent = game:GetService("ReplicatedStorage")
        call("stored", tableRules)
        local box = m.CollisionPart
        m.Parent = workspace
        call("workspace", tree)
        local treeBox = m.CollisionPart
        m.Parent = nil
        call("removed-nil", nil)
        print("kept", box ~= treeBox, treeBox.Parent == m,
            treeBox.Size == Vector3.new(3,5,2), p.Head.CanCollide)
        m.Parent = workspace
        call("reattached", tableRules)
        print("restored", m.CollisionPart ~= treeBox,
            m.CollisionPart.Size == Vector3.new(2,4,1),
            p.Head.CanCollide, m:FindFirstChild("HitboxPart") ~= nil)
        "#
    );
    let expected = [
        "detached-table false AvatarSettings service not found false/false/true/true/nil/true",
        "detached-instance false AvatarSettings service not found false/false/true/true/nil/true",
        "detached-nil false AvatarSettings service not found false/false/true/true/nil/true",
        "detached-folder false AvatarSettings service not found false/false/true/true/nil/true",
        "stored true nil true/true/false/false/2, 4, 1/false",
        "workspace true nil true/false/true/false/3, 5, 2/false",
        "removed-nil false AvatarSettings service not found true/false/true/false/3, 5, 2/false",
        "kept true true true false",
        "reattached true nil true/true/false/false/2, 4, 1/false",
        "restored true true false true",
    ];
    for client in [false, true] {
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", &source, None).unwrap();
        assert_eq!(finish(&rt, 0), expected, "client={client}");
    }
}

#[test]
fn client_can_only_apply_rules_to_humanoids_it_created() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    rt.humanoids_stepped(&[Report {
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

#[test]
fn health_changed_fires_when_max_health_changes() {
    expect(
        r#"
        local h = Instance.new("Humanoid")
        h.HealthChanged:Connect(function(health) print("h", health) end)
        h.MaxHealth = 200
        h.MaxHealth = 200
        h.MaxHealth = 50
        "#,
        0,
        &["h 100", "h 100"],
    );
}

const JOINT_UPGRADE: &str = r#"
local JOINTS = {
    {"Root", "HumanoidRootPart", "LowerTorso"}, {"Waist", "LowerTorso", "UpperTorso"},
    {"Neck", "UpperTorso", "Head"},
}
for _, side in {"Left", "Right"} do
    for _, joint in {
        {"Shoulder", "UpperTorso", "UpperArm"}, {"Elbow", "UpperArm", "LowerArm"},
        {"Wrist", "LowerArm", "Hand"}, {"Hip", "LowerTorso", "UpperLeg"},
        {"Knee", "UpperLeg", "LowerLeg"}, {"Ankle", "LowerLeg", "Foot"},
    } do
        local from = string.find(joint[2], "Torso") and joint[2] or side .. joint[2]
        table.insert(JOINTS, {side .. joint[1], from, side .. joint[3]})
    end
end
local m, h, parts = Instance.new("Model"), Instance.new("Humanoid"), {}
h.RigType = Enum.HumanoidRigType.R15
h.Parent = m
local SIZES = {
    HumanoidRootPart = Vector3.new(2, 2, 1), LowerTorso = Vector3.new(2.25, 0.5, 1.25),
    UpperTorso = Vector3.new(2.25, 1.5, 1.25), Head = Vector3.new(1.25, 1.25, 1.25),
    UpperArm = Vector3.new(0.75, 1.25, 0.75), LowerArm = Vector3.new(0.75, 1, 0.75),
    Hand = Vector3.new(0.75, 0.25, 0.75), UpperLeg = Vector3.new(0.75, 1.25, 0.75),
    LowerLeg = Vector3.new(0.75, 1.25, 0.75), Foot = Vector3.new(0.75, 0.25, 0.75),
}
local function part(name)
    if not parts[name] then
        local p = Instance.new("Part")
        p.Size = SIZES[name] or SIZES[(string.gsub(string.gsub(name, "^Left", ""), "^Right", ""))]
        p.Name, p.Parent, parts[name] = name, m, p
    end
    return parts[name]
end
for i, joint in JOINTS do
    for end_, name in {joint[2], joint[3]} do
        local a = Instance.new("Attachment")
        a.Name = joint[1] .. "RigAttachment"
        a.Position = Vector3.new(0, 3 - 2 * end_, 0)
        a.Parent = part(name)
    end
end
parts.HumanoidRootPart.Anchored = true
m.Parent = workspace
local function all()
    local found = {}
    for _, d in m:GetDescendants() do
        if d:IsA("Motor6D") or d:IsA("Constraint") or d:IsA("NoCollisionConstraint")
            or d.Name == "JointRotation" then
            table.insert(found, d)
        end
    end
    return found
end
local function report(label)
    local counts = {Motor6D = 0, AnimationConstraint = 0, BallSocketConstraint = 0,
        NoCollisionConstraint = 0, Attachment = 0}
    for _, d in all() do
        counts[d.ClassName] += 1
    end
    local joined = 0
    for _, p in parts do
        joined += if p.AssemblyRootPart == parts.HumanoidRootPart then 1 else 0
    end
    print(label, counts.Motor6D, counts.AnimationConstraint, counts.BallSocketConstraint,
        counts.NoCollisionConstraint, joined)
end
local function rebuild(label)
    h:BuildRigFromAttachments()
    local first = all()
    h:BuildRigFromAttachments()
    local same = #first == #all()
    for _, d in first do
        same = same and d.Parent ~= nil
    end
    report(label)
    print(label, "kept", same)
end
"#;

fn joint_upgrade_place(rollout: Option<u32>, script: &str) -> Vec<String> {
    finish(&joint_upgrade_runtime(rollout, script), 0)
}

fn joint_upgrade_runtime(rollout: Option<u32>, script: &str) -> Runtime {
    let property = rollout.map_or_else(String::new, |value| {
        format!(r#"<token name="AvatarJointUpgrade_SerializedRollout">{value}</token>"#)
    });
    let file = format!(
        r#"<roblox version="4"><Item class="StarterPlayer" referent="RBX1"><Properties>{property}</Properties></Item></roblox>"#
    );
    let loaded = rook_formats::load(file.as_bytes()).unwrap();
    let mut dom = Dom::new();
    let root = dom.root();
    rook_formats::into_dom(loaded.dom, &mut dom, root);
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        &format!("{JOINT_UPGRADE}{script}"),
        None,
    )
    .unwrap();
    rt
}

#[test]
fn an_enabled_joint_upgrade_holds_accessories_with_a_rigid_constraint() {
    let script = r#"
        h:BuildRigFromAttachments()
        local function attachment(owner)
            local a = Instance.new("Attachment")
            a.Name, a.Parent = "HatAttachment", owner
        end
        attachment(parts.Head)
        local function hat()
            local accessory = Instance.new("Accessory")
            local handle = Instance.new("Part")
            handle.Name, handle.Parent = "Handle", accessory
            attachment(handle)
            return accessory, handle
        end
        local function held(handle)
            local joint = handle:FindFirstChildOfClass("RigidConstraint")
                or handle:FindFirstChildOfClass("Weld")
            return joint and joint.Name, handle.AssemblyRootPart == parts.Head.AssemblyRootPart
        end
        local added, addedHandle = hat()
        h:AddAccessory(added)
        print(held(addedHandle))
        m.Parent = nil
        local loose, looseHandle = hat()
        h:AddAccessory(loose)
        assert(loose.Parent == m and not looseHandle:FindFirstChildOfClass("RigidConstraint"))
        m.Parent = workspace
        assert(held(looseHandle) == held(addedHandle))
        local parented, parentedHandle = hat()
        parented.Parent = m
        print(held(parentedHandle))
    "#;
    for (rollout, lines) in [
        (1, ["AccessoryWeld true", "nil false"]),
        (
            2,
            [
                "AccessoryRigidConstraint true",
                "AccessoryRigidConstraint true",
            ],
        ),
    ] {
        assert_eq!(
            joint_upgrade_place(Some(rollout), script),
            lines,
            "rollout={rollout}"
        );
    }
}

#[test]
fn only_an_enabled_joint_upgrade_builds_animation_constraints() {
    for (rollout, built) in [
        (None, "stripped 15 0 0 0 16"),
        (Some(0), "stripped 15 0 0 0 16"),
        (Some(1), "stripped 15 0 0 0 16"),
        (Some(2), "stripped 0 15 14 19 16"),
    ] {
        assert_eq!(
            joint_upgrade_place(rollout, r#"rebuild("stripped")"#),
            [built, "stripped kept true"],
            "rollout={rollout:?}"
        );
    }
}

#[test]
fn an_enabled_joint_upgrade_keeps_saved_motors_and_adds_no_collisions() {
    let script = r#"
        for _, joint in JOINTS do
            local motor = Instance.new("Motor6D")
            motor.Name, motor.Part0, motor.Part1 = joint[1], parts[joint[2]], parts[joint[3]]
            motor.Parent = parts[joint[3]]
        end
        local saved = all()
        rebuild("saved")
        local held = 0
        for _, d in saved do
            held += if d.Parent and d.ClassName == "Motor6D" then 1 else 0
        end
        local pair = parts.UpperTorso.HumanoidRootPartNoCollision
        print(held, pair.Part0 == parts.UpperTorso, pair.Part1 == parts.HumanoidRootPart)
        h.RigType = Enum.HumanoidRigType.R6
        for _, d in all() do
            d:Destroy()
        end
        rebuild("r6")
        "#;
    assert_eq!(
        joint_upgrade_place(Some(2), script),
        [
            "saved 15 0 0 19 16",
            "saved kept true",
            "15 true true",
            "r6 15 0 0 1 16",
            "r6 kept true",
        ]
    );
}

#[test]
fn an_enabled_build_gives_the_measured_sockets() {
    let script = r#"
        h:BuildRigFromAttachments()
        local function socket(name)
            for _, d in all() do
                if d.Name == name .. "BallSocket" then
                    return d
                end
            end
        end
        for _, name in {"Neck", "Waist", "LeftShoulder", "LeftElbow", "LeftWrist", "RightHip",
            "RightKnee", "RightAnkle"} do
            local s = socket(name)
            print(name, s.Parent.Name, s.Attachment0.Parent.Name, s.UpperAngle, s.TwistLowerAngle,
                s.TwistUpperAngle, s.LimitsEnabled, s.TwistLimitsEnabled, s.Radius > 0.14,
                math.round(s.MaxFrictionTorque * 100) / 100)
        end
        for _, side in {"Left", "Right"} do
            local s = socket(side .. "Shoulder")
            for _, a in {s.Attachment0, s.Attachment1} do
                local _, _, _, a1, a2, _, b1, b2, _, _, _, c3 = a.CFrame:GetComponents()
                print(a.Name, a.Parent.Name, a1, a2, b1, b2, c3)
            end
        end
        local waist = parts.UpperTorso.Waist
        print(waist.IsKinematic, waist.MaxForce, waist.MaxTorque)
        local function strip()
            for _, d in all() do
                if d:IsA("Constraint") or d:IsA("NoCollisionConstraint") then
                    d:Destroy()
                end
            end
        end
        strip()
        parts.LeftHand.CustomPhysicalProperties = PhysicalProperties.new(1.4, 0.3, 0.5)
        h:BuildRigFromAttachments()
        print(math.round(socket("LeftWrist").MaxFrictionTorque * 100) / 100)
        strip()
        parts.LeftHand:Destroy()
        parts.RightLowerLeg:Destroy()
        parts.LeftHand, parts.RightLowerLeg = nil, nil
        h:BuildRigFromAttachments()
        report("partial")
        "#;
    assert_eq!(
        joint_upgrade_place(Some(2), script),
        [
            "Neck Head UpperTorso 45 -40 40 true true true 66.7",
            "Waist UpperTorso LowerTorso 20 -40 20 true true true 51.6",
            "LeftShoulder LeftUpperArm LeftShoulderRigAttachment 110 -85 85 true true true 27.07",
            "LeftElbow LeftLowerArm LeftUpperArm 20 5 120 true true true 28.05",
            "LeftWrist LeftHand LeftLowerArm 30 -10 10 true true true 7.12",
            "RightHip RightUpperLeg LowerTorso 40 -5 80 true true true 12.83",
            "RightKnee RightLowerLeg RightUpperLeg 5 -120 -5 true true true 37.64",
            "RightAnkle RightFoot RightLowerLeg 10 -10 10 true true true 11.27",
            "JointRotation LeftShoulderRigAttachment -1 0 0 1 -1",
            "JointRotation LeftShoulderRigAttachment 0 -1 -1 0 -1",
            "JointRotation RightShoulderRigAttachment 1 0 0 1 1",
            "JointRotation RightShoulderRigAttachment 0 1 -1 0 1",
            "true 0 3000",
            "14.24",
            "partial 0 12 11 16 13",
        ]
    );
}

#[test]
fn building_a_rig_keeps_the_constraint_that_names_a_joint() {
    expect(
        r#"
        local model = Instance.new("Model")
        local humanoid = Instance.new("Humanoid")
        local parts = {}
        for i, name in { "HumanoidRootPart", "LowerTorso" } do
            local part = Instance.new("Part")
            part.Name, part.CFrame = name, CFrame.new(0, 50 + 9 * i, 0)
            local at = Instance.new("Attachment")
            at.Name, at.Position = "RootRigAttachment", Vector3.new(0, 3 - 2 * i, 0)
            at.Parent, part.Parent = part, model
            parts[i] = part
        end
        local root, torso = parts[1], parts[2]
        local held = Instance.new("AnimationConstraint")
        held.Name, held.IsKinematic, held.Parent = "Root", true, torso
        humanoid.Parent, model.Parent = model, workspace
        humanoid:BuildRigFromAttachments()
        local motors = 0
        for _, d in model:GetDescendants() do
            if d:IsA("Motor6D") then
                motors += 1
            end
        end
        print(motors, held.Part0 == root, held.Part1 == torso, torso.Position - root.Position)
        "#,
        0,
        &["0 true true 0, 2, 0"],
    );
}

#[test]
fn replacing_a_part_of_an_upgraded_rig_leaves_no_joint_on_the_old_one() {
    let script = r#"
        local function replace(name)
            local old, new = parts[name], Instance.new("Part")
            new.Name, new.Size = name, old.Size
            for _, a in old:GetChildren() do
                if a:IsA("Attachment") then
                    local copy = a:Clone()
                    copy:ClearAllChildren()
                    copy.Parent = new
                end
            end
            h:ReplaceBodyPartR15(Enum.BodyPartR15[name], new)
            parts[name] = new
            local loose = 0
            for _, d in all() do
                local ends = if d:IsA("Constraint") then {d.Attachment0, d.Attachment1}
                    elseif d:IsA("Attachment") then {}
                    else {d.Part0, d.Part1}
                for _, held in ends do
                    loose += if held:IsDescendantOf(m) then 0 else 1
                end
            end
            report(name)
            print(name, "loose", loose)
        end
        h:BuildRigFromAttachments()
        for _, name in {"LeftHand", "LeftLowerArm", "UpperTorso"} do
            replace(name)
        end
        for _, d in all() do
            d:Destroy()
        end
        local motor = Instance.new("Motor6D")
        motor.Name, motor.Part0, motor.Part1 = "LeftWrist", parts.LeftLowerArm, parts.LeftHand
        motor.Parent = parts.LeftHand
        h:BuildRigFromAttachments()
        replace("LeftHand")
        "#;
    assert_eq!(
        joint_upgrade_place(Some(2), script),
        [
            "LeftHand 0 15 14 19 16",
            "LeftHand loose 0",
            "LeftLowerArm 0 15 14 19 16",
            "LeftLowerArm loose 0",
            "UpperTorso 0 15 14 19 16",
            "UpperTorso loose 0",
            "LeftHand 1 14 13 19 16",
            "LeftHand loose 0",
        ]
    );
}

#[test]
fn an_enabled_joint_upgrade_builds_generated_r15_bodies_with_constraints() {
    let script = r#"
        local Players = game:GetService("Players")
        for _, rig in {"R15", "R6"} do
            local model = Players:CreateHumanoidModelFromDescription(
                Instance.new("HumanoidDescription"), Enum.HumanoidRigType[rig])
            local n = {Motor6D = 0, AnimationConstraint = 0, BallSocketConstraint = 0,
                NoCollisionConstraint = 0}
            for _, d in model:GetDescendants() do
                if n[d.ClassName] then
                    n[d.ClassName] += 1
                end
            end
            print(rig, n.Motor6D, n.AnimationConstraint, n.BallSocketConstraint,
                n.NoCollisionConstraint)
        end
        "#;
    for (rollout, built) in [
        (Some(0), "R15 15 0 0 0"),
        (Some(1), "R15 15 0 0 0"),
        (Some(2), "R15 0 15 14 19"),
    ] {
        assert_eq!(
            joint_upgrade_place(rollout, script),
            [built, "R6 6 0 0 0"],
            "rollout={rollout:?}"
        );
    }
}

#[test]
fn an_npcs_death_leaves_its_rigs_joints_sockets_and_root_mass_as_studio_does() {
    let built = r#"
        h:BuildRigFromAttachments()
        local made = Instance.new("AnimationConstraint")
        made.Name = "Made"
        made.Attachment0 = parts.UpperTorso.LeftShoulderRigAttachment:Clone()
        made.Attachment1 = parts.LeftUpperArm.LeftShoulderRigAttachment:Clone()
        made.Attachment0.Parent, made.Attachment1.Parent = parts.UpperTorso, parts.LeftUpperArm
        made.Parent = parts.LeftUpperArm
        "#;
    let saved = r#"
        for _, joint in JOINTS do
            local motor = Instance.new("Motor6D")
            motor.Name, motor.Part0, motor.Part1 = joint[1], parts[joint[2]], parts[joint[3]]
            motor.Parent = parts[joint[3]]
        end
        h:BuildRigFromAttachments()
        local arm, torso = parts.LeftUpperArm, parts.UpperTorso
        local function socket(name, parent, copies)
            local s = Instance.new("BallSocketConstraint")
            local a, b = torso.LeftShoulderRigAttachment, arm.LeftShoulderRigAttachment
            if copies then
                a, b = a:Clone(), b:Clone()
                a.Name, b.Name, a.Parent, b.Parent = "MadeA", "MadeB", torso, arm
            end
            s.Name, s.Attachment0, s.Attachment1, s.Parent = name, a, b, parent
        end
        socket("LeftShoulderBallSocket", arm)
        socket("LeftShoulderBallSocket", arm, true)
        socket("LeftShoulderBallSocket", torso)
        socket("LeftShoulderBallSocket", m)
        socket("LeftElbowBallSocket", arm)
        socket("MadeBallSocket", arm)
        "#;
    for (rig, breaks, neck, worn, expected) in [
        (built, true, true, false, "0 14 0 0 0 100 189 0"),
        (built, false, true, false, "14 14 16 1 0 28 189 14"),
        (built, true, false, false, "14 14 16 16 0 100 189 14"),
        (built, true, true, true, "0 14 0 0 0 100 189 14"),
        (built, false, true, true, "14 14 16 16 0 28 189 14"),
        (saved, true, true, false, "5 6 0 0 0 100 189 5"),
    ] {
        let script = format!(
            r#"{rig}
            parts.HumanoidRootPart.Anchored = false
            h.BreakJointsOnDeath = {breaks}
            h.RequiresNeck = {neck}
            m.Parent = workspace
            task.wait(0.1)
            if {worn} then
                game:GetService("Players"):GetPlayers()[1].Character = m
            end
            h.Health = 0
            task.wait(0.2)
            local enabled, sockets, animated, held, motors = 0, 0, 0, 0, 0
            for _, d in all() do
                if d:IsA("BallSocketConstraint") then
                    sockets += 1
                    enabled += if d.Enabled then 1 else 0
                elseif d:IsA("AnimationConstraint") then
                    animated += 1
                    held += if d.Enabled then 1 else 0
                elseif d:IsA("Motor6D") then
                    motors += 1
                end
            end
            local root = parts.HumanoidRootPart
            local mass = math.round(root.Mass * 10)
            root.Size = Vector3.new(3, 3, 3)
            local resized = math.round(root.Mass * 10)
            for _, d in all() do
                if d:IsA("BallSocketConstraint") then
                    d.Enabled = true
                end
            end
            task.wait(0.1)
            local rewritten = 0
            for _, d in all() do
                rewritten += if d:IsA("BallSocketConstraint") and d.Enabled then 1 else 0
            end
            print(enabled, sockets, animated, held, motors, mass, resized, rewritten)
            "#
        );
        let rt = joint_upgrade_runtime(Some(2), &script);
        {
            let mut world = rt.world_mut();
            let players = world.dom.get_service("Players").unwrap();
            let player = world.dom.create_by_name("Player").unwrap();
            world.dom.set_parent(player, Some(players)).unwrap();
        }
        for _ in 0..30 {
            step(&rt);
            {
                let mut world = rt.world_mut();
                let w = &mut *world;
                w.physics.sync(&mut w.dom);
                crate::humanoid_drives(w);
            }
            rt.process_deaths();
        }
        assert_eq!(
            finish(&rt, 30),
            [expected],
            "breaks={breaks} neck={neck} worn={worn}"
        );
    }
}
