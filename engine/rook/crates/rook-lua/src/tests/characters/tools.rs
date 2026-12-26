use crate::tests::*;
use rook_dom::InstanceId;
use rook_types::Value;

/// Luau building an NPC: a Humanoid of `rig`, an anchored root turned 90
/// degrees, and a hand of the rig's name welded to it.
const NPC: &str = r#"
local function npc(rig)
    local m = Instance.new("Model")
    local h = Instance.new("Humanoid")
    h.RigType = rig
    h.Parent = m
    local root = Instance.new("Part")
    root.Name = "HumanoidRootPart"
    root.Anchored = true
    root.CFrame = CFrame.new(10, 3, 0) * CFrame.Angles(0, math.rad(90), 0)
    root.Parent = m
    local hand = Instance.new("Part")
    hand.Name = rig == Enum.HumanoidRigType.R15 and "RightHand" or "Right Arm"
    hand.Parent = m
    if rig == Enum.HumanoidRigType.R6 then
        local torso = Instance.new("Part")
        torso.Name, torso.Anchored = "Torso", true
        local shoulder = Instance.new("Motor6D")
        shoulder.Name = "Right Shoulder"
        shoulder.Parent = torso
        torso.Parent = m
    end
    m.Parent = workspace
    return m, h, root, hand
end
local function tool(name, handle)
    local t = Instance.new("Tool")
    t.Name = name
    if handle then
        local hd = Instance.new("Part")
        hd.Name = "Handle"
        hd.Parent = t
    end
    t.Parent = workspace
    return t
end
local function cf(c)
    local out = {}
    for i, v in {c:GetComponents()} do
        out[i] = math.abs(v) < 1e-5 and "0" or string.format("%.3g", v)
    end
    return table.concat(out, ",")
end
"#;

#[track_caller]
fn expect_npc(source: &str, lines: &[&str]) {
    expect(&format!("{NPC}{source}"), 1, lines);
}

/// Measured in Studio 0.747: `GripForward`, `GripUp` and `GripRight` read
/// `Grip`'s columns; writing one keeps it, makes a neighbor perpendicular
/// again and crosses for the third, with a fixed (left-handed) matrix when
/// the neighbor was parallel. The classic sword's lunge writes this
/// sequence, through two such cases.
#[test]
fn grip_directions_write_as_studio() {
    expect_npc(
        r#"
        local t = Instance.new("Tool")
        t.Grip = CFrame.new(1, 2, 3) * CFrame.Angles(0.3, 0.5, 0.7)
        local function v(x) return string.format("%.3f %.3f %.3f", x.X, x.Y, x.Z) end
        print(t.GripPos, v(t.GripForward), v(t.GripUp), v(t.GripRight))
        t.Grip = CFrame.Angles(0.3, 0.5, 0.7)
        t.GripRight = Vector3.new(0, 0, 1)
        print(cf(t.Grip))
        t.Grip = CFrame.new(0, 0, -1.5)
        for _, s in {
            {"GripForward", Vector3.new(0, 0, 1)}, {"GripRight", Vector3.new(0, 1, 0)},
            {"GripUp", Vector3.new(1, 0, 0)}, {"GripForward", Vector3.new(-1, 0, 0)},
            {"GripRight", Vector3.new(0, 1, 0)}, {"GripUp", Vector3.new(0, 0, 1)},
        } do
            t[s[1]] = s[2]
            print(cf(t.Grip))
        end
        t.GripPos = Vector3.new(4, 5, 6)
        print(t.Grip.Position)
        "#,
        &[
            "1, 2, 3 -0.479 0.259 -0.838 -0.565 0.639 0.521 0.671 0.724 -0.160",
            "0,0,0,0,-0.662,-0.749,0,0.749,-0.662,1,0,0",
            "0,0,-1.5,-1,0,0,0,1,0,0,0,-1",
            "0,0,-1.5,0,1,0,-1,0,0,0,0,-1",
            "0,0,-1.5,0,1,0,-1,0,0,0,0,1",
            "0,0,-1.5,0,1,0,-1,0,0,0,0,-1",
            "0,0,-1.5,0,1,0,1,0,0,0,0,-1",
            "0,0,-1.5,0,0,1,1,0,0,0,1,0",
            "4, 5, 6",
        ],
    );
}

/// Measured on R6 and R15 NPCs: the grip is a Weld named `RightGrip` in
/// the hand, from the hand to the Handle, `C1` the Tool's `Grip` (and
/// following it); R6's `C0` is fixed, the Handle stops colliding after
/// `Equipped`, and `UnequipTools` without a player leaves the Tool in nil,
/// collidable again, 4 up and 8 ahead of the root part.
#[test]
fn npc_grip_and_letting_go() {
    expect_npc(
        r#"
        local m, h, root, hand = npc(Enum.HumanoidRigType.R6)
        local t = tool("Sword", true)
        local hd = t.Handle
        hd.CanCollide = false
        t.Grip = CFrame.new(0, 0, 1)
        t.AncestryChanged:Connect(function() print("ancestry") end)
        t.Equipped:Connect(function(mouse)
            print("equipped", hd.CanCollide, hand:FindFirstChild("RightGrip"), mouse.ClassName, mouse.Name)
            print(pcall(function() return mouse.Hit end))
        end)
        t.Unequipped:Connect(function() print("unequipped", hd.CanCollide, hand:FindFirstChild("RightGrip")) end)
        h:EquipTool(t)
        local g = hand.RightGrip
        print(g.ClassName, g.Part0 == hand, g.Part1 == hd, cf(g.C0), cf(g.C1), hd.CanCollide)
        t.GripPos = Vector3.new(0, 0, 2)
        print(cf(g.C1))
        h:UnequipTools()
        local at = root.CFrame:PointToObjectSpace(hd.Position)
        print(t.Parent, g.Parent, hd.CanCollide, string.format("%.2f %.2f %.2f", at.X, at.Y, at.Z))
        "#,
        &[
            "ancestry",
            "equipped false nil Mouse Instance",
            "false This Mouse is no longer active",
            "Weld true true 0,-1,0,1,0,0,0,0,1,0,-1,0 0,0,1,1,0,0,0,1,0,0,0,1 false",
            "0,0,2,1,0,0,0,1,0,0,0,1",
            "unequipped true nil",
            "ancestry",
            "nil nil true 0.00 4.00 -8.00",
        ],
    );
}

/// Measured: R15 takes `C0` from the hand's `RightGripAttachment`, else
/// 0.2 below the hand; a renamed hand gets no grip.
#[test]
fn r15_grip_comes_from_the_attachment() {
    expect_npc(
        r#"
        local m, h, root, hand = npc(Enum.HumanoidRigType.R15)
        local a = Instance.new("Attachment")
        a.Name = "RightGripAttachment"
        a.CFrame = CFrame.new(0, -0.15, 0.1) * CFrame.Angles(math.rad(-90), 0, 0)
        a.Parent = hand
        local t = tool("A", true)
        h:EquipTool(t)
        print(cf(hand.RightGrip.C0))
        h:UnequipTools()
        a:Destroy()
        t.Parent = workspace
        h:EquipTool(t)
        print(cf(hand.RightGrip.C0))
        h:UnequipTools()
        hand.Name = "Renamed"
        t.Parent = workspace
        h:EquipTool(t)
        print(t.Parent == m, hand:FindFirstChild("RightGrip"))
        "#,
        &[
            "0,-0.15,0.1,1,0,0,0,0,1,0,-1,0",
            "0,-0.2,0,1,0,0,0,0,1,0,-1,0",
            "true nil",
        ],
    );
}

/// Measured (0.751, set `be029-armjoint`): an R6 Humanoid grips only while
/// its Torso holds a joint named `Right Shoulder`; R15 asks for no joint.
#[test]
fn r6_grips_only_with_the_right_shoulder() {
    expect_npc(
        r#"
        local m, h, _, hand = npc(Enum.HumanoidRigType.R6)
        local t = tool("T", true)
        t.Equipped:Connect(function() print("equipped") end)
        t.Unequipped:Connect(function() print("unequipped") end)
        local function row()
            print(t.Parent == m, t.Handle.CanCollide, hand:FindFirstChild("RightGrip") ~= nil)
        end
        h:EquipTool(t)
        row()
        m.Torso["Right Shoulder"]:Destroy()
        h:EquipTool(t)
        row()
        h:UnequipTools()
        print(t.Parent)
        "#,
        &[
            "equipped",
            "true false true",
            "unequipped",
            "true true false",
            "nil",
        ],
    );
}

/// Measured: a Tool without a Handle whose `RequiresHandle` is on moves
/// into the character but isn't held: no `Equipped` or `Unequipped`, and
/// `Activate()` warns. Without the requirement it equips and activates.
#[test]
fn requires_handle_decides_holding() {
    expect_npc(
        r#"
        local m, h, _, hand = npc(Enum.HumanoidRigType.R6)
        for _, needs in {true, false} do
            local t = tool(tostring(needs), false)
            t.RequiresHandle = needs
            t.Equipped:Connect(function() print("equipped", t.Name) end)
            t.Unequipped:Connect(function() print("unequipped", t.Name) end)
            t.Activated:Connect(function() print("activated", t.Name) end)
            t.Parent = m
            t:Activate()
            t.Parent = workspace
        end
        hand:Destroy()
        local armless = tool("armless", true)
        armless.Equipped:Connect(function() print("equipped armless") end)
        h:EquipTool(armless)
        print(armless.Parent == m)
        "#,
        &[
            "WARN Tool:Activate() called from script when tool is not equipped. Tool will not be activated.",
            "equipped false",
            "activated false",
            "unequipped false",
            "true",
        ],
    );
}

/// Measured: `Activate()` and `Deactivate()` fire on a held Tool, nothing
/// on a disabled one (no warning), and `Activate()` on a Tool no one holds
/// warns.
#[test]
fn activate_needs_a_held_enabled_tool() {
    expect_npc(
        r#"
        local m, h = npc(Enum.HumanoidRigType.R6)
        local t = tool("T", true)
        t.Activated:Connect(function() print("activated") end)
        t.Deactivated:Connect(function() print("deactivated") end)
        t:Activate()
        h:EquipTool(t)
        t:Activate()
        t:Deactivate()
        t.Enabled = false
        t:Activate()
        print("done")
        "#,
        &[
            "WARN Tool:Activate() called from script when tool is not equipped. Tool will not be activated.",
            "activated",
            "deactivated",
            "done",
        ],
    );
}

/// The backpack CoreScript's `HopperBin:ToggleSelect()` only flips
/// `Active` (measured: modern Roblox fires no `Selected`); game scripts
/// can't call it.
#[test]
fn hopper_bins_only_toggle_active() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let source = r#"
        local bin = Instance.new("HopperBin")
        bin.Selected:Connect(function() print("selected") end)
        bin:ToggleSelect()
        print(bin.Active)
        bin:ToggleSelect()
        print(bin.Active)
    "#;
    let script = {
        let mut w = rt.world_mut();
        let ws = w.dom.get_service("Workspace").unwrap();
        let script = w.dom.create_by_name("Script").unwrap();
        w.dom.set_parent(script, Some(ws)).unwrap();
        let code = crate::runtime::bytecode::compiler()
            .compile(source)
            .unwrap();
        w.bytecode.insert(
            script,
            crate::runtime::world::Compiled {
                code: code.into(),
                core: true,
            },
        );
        script
    };
    assert!(rt.run_script(script));
    let log: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(log, ["true", "false"]);
    expect(
        "print(pcall(function() Instance.new('HopperBin'):ToggleSelect() end))",
        0,
        &["false The current thread cannot call 'ToggleSelect' (lacking capability RobloxScript)"],
    );
}

/// A held Tool destroyed by a script fires `Unequipped` (destroying detaches
/// it) but keeps its RightGrip in the hand, since destruction doesn't run
/// the move hooks; the next equip drops that stale weld, so the hand holds
/// one grip, for the new Tool.
#[test]
fn equipping_again_after_a_held_tool_is_destroyed_leaves_one_grip() {
    expect_npc(
        r#"
        local m, h, root, hand = npc(Enum.HumanoidRigType.R6)
        local t = tool("Sword", true)
        local heard = false
        t.Unequipped:Connect(function() heard = true end)
        h:EquipTool(t)
        t:Destroy()
        print("unequipped", heard)
        local t2 = tool("Axe", true)
        h:EquipTool(t2)
        local names = {}
        for _, c in hand:GetChildren() do
            if c.Name == "RightGrip" then table.insert(names, c.Part1.Name) end
        end
        print(#names, names[1])
    "#,
        &["unequipped true", "1 Handle"],
    );
}

#[test]
fn equipped_waits_for_the_character_to_be_in_workspace() {
    expect_npc(
        r#"
        local m, h = npc(Enum.HumanoidRigType.R6)
        m.Parent = nil
        local t = tool("Sword", true)
        local seen = {}
        t.AncestryChanged:Connect(function(_, parent)
            table.insert(seen, `moved {parent.ClassName} {t:IsDescendantOf(workspace)}`)
        end)
        t.Equipped:Connect(function() table.insert(seen, "Equipped") end)
        h:EquipTool(t)
        table.insert(seen, "equipped to " .. t.Parent.ClassName)
        m.Parent = workspace
        print(table.concat(seen, ", "))
    "#,
        &["moved Model false, equipped to Model, moved Workspace true, Equipped"],
    );
}

#[test]
fn context_action_hears_the_local_players_tools() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        w.dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local context = game:GetService("ContextActionService")
        context.LocalToolEquipped:Connect(function(t) print("local equipped", t.Name) end)
        context.LocalToolUnequipped:Connect(function(t) print("local unequipped", t.Name) end)
        local character = Instance.new("Model", workspace)
        local humanoid = Instance.new("Humanoid", character)
        game.Players.LocalPlayer.Character = character
        local t = Instance.new("Tool")
        t.RequiresHandle = false
        t.Equipped:Connect(function() print("equipped") end)
        t.Unequipped:Connect(function() print("unequipped") end)
        humanoid:EquipTool(t)
        humanoid:EquipTool(t)
        t:Destroy()
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "local equipped Tool",
            "equipped",
            "local unequipped Tool",
            "unequipped",
            "local equipped Tool",
            "equipped",
            "local unequipped Tool",
            "unequipped",
        ]
    );
}

#[test]
fn a_part_fallen_out_of_the_world_takes_the_model_it_leaves_without_parts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        &format!(
            r#"{NPC}
            local function model(class, name, parts, extra)
                local m = Instance.new(class)
                m.Name = name
                for i = 1, parts do
                    local p = Instance.new("Part")
                    p.Name = i == 1 and "Falls" or "Stays"
                    p.Parent = m
                end
                if extra then Instance.new("Configuration").Parent = m end
                m.Parent = workspace
            end
            model("Model", "One", 1)
            model("Model", "Marked", 1, true)
            model("Model", "Two", 2)
            model("Folder", "Folder", 1)
            model("Model", "Outer", 0)
            model("Model", "Inner", 1)
            workspace.Inner.Parent = workspace.Outer
            shared.marked = workspace.Marked
            shared.outer = workspace.Outer
            local m, h = npc(Enum.HumanoidRigType.R6)
            m.Name = "Npc"
            local t = tool("Held", true)
            t.Unequipped:Connect(function() print("unequipped") end)
            h:EquipTool(t)
            "#
        ),
        None,
    )
    .unwrap();
    let fallen: Vec<InstanceId> = {
        let w = rt.world();
        let root = w.dom.root();
        let named = |name| w.dom.find_first_child(root, name, true).unwrap();
        let in_model = |name| w.dom.find_first_child(named(name), "Falls", true).unwrap();
        let mut fallen: Vec<InstanceId> = ["One", "Marked", "Two", "Folder", "Inner"]
            .map(in_model)
            .into();
        fallen.push(
            w.dom
                .find_first_child(named("Held"), "Handle", false)
                .unwrap(),
        );
        fallen
    };
    for part in fallen {
        rt.destroy_fallen(part);
    }
    rt.run_source(
        "Workspace.Check",
        r#"
        local found = {}
        for _, name in {"One", "Marked", "Two", "Folder", "Outer", "Npc"} do
            table.insert(found, name .. " " .. tostring(workspace:FindFirstChild(name) ~= nil))
        end
        print(table.concat(found, ", "), workspace.Npc:FindFirstChild("Held"))
        local marked = shared.marked
        marked.Parent = workspace
        print(marked.Parent == workspace, #marked:GetChildren(), #shared.outer:GetChildren())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "unequipped",
            "One false, Marked false, Two true, Folder true, Outer false, Npc true nil",
            "true 1 0",
        ]
    );
}

#[test]
fn a_held_tool_that_loses_its_handle_is_unequipped() {
    expect_npc(
        r#"
        local m, h, _, hand = npc(Enum.HumanoidRigType.R6)
        for _, lose in {
            function(handle) handle:Destroy() end,
            function(handle) handle.Parent = nil end,
            function(handle) hand.RightGrip:Destroy() handle:Destroy() end,
            function(handle) handle.Name = "Other" end,
        } do
            local t = tool("T", true)
            t.Unequipped:Connect(function() print("unequipped") end)
            h:EquipTool(t)
            lose(t.Handle or t.Other)
            print(t.Parent == m, hand:FindFirstChild("RightGrip") ~= nil)
            h:UnequipTools()
            print(t.Parent, hand:FindFirstChild("RightGrip"))
        end
        "#,
        &[
            "unequipped",
            "true false",
            "nil nil",
            "unequipped",
            "true false",
            "nil nil",
            "unequipped",
            "true false",
            "nil nil",
            "true true",
            "unequipped",
            "nil nil",
        ],
    );
}
