use crate::characters_area::AT;
use std::sync::Arc;

use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::methods::characters::{RigSource, RigType};
use crate::tests::*;

fn player_with_a_rig() -> (Runtime, InstanceId) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let player = {
        let mut w = rt.world_mut();
        w.area[AT].rigs = Some(RigSource(Arc::new(|dom, _: RigType| {
            let model = dom.create_by_name("Model").ok()?;
            for (class, name) in [
                ("Part", "HumanoidRootPart"),
                ("Part", "Head"),
                ("Humanoid", "Humanoid"),
            ] {
                let part = dom.create_by_name(class).ok()?;
                dom.set_name(part, name.into()).ok()?;
                dom.set_parent(part, Some(model)).ok()?;
            }
            Some(model)
        })));
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom
            .set_property_by_name(player, "DisplayName", Value::String("Ada".into()))
            .unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        player
    };
    (rt, player)
}

#[test]
fn a_load_announces_the_character_first_and_keeps_one_retired_body() {
    let (rt, player) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        local loads = {}
        player:GetPropertyChangedSignal("Character"):Connect(function() print("changed") end)
        player.CharacterAdded:Connect(function(c)
            print("added", player.Character == c)
            table.insert(loads, c)
            c.Destroying:Connect(function() print("destroying", table.find(loads, c)) end)
        end)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..3 {
        rt.load_character(player).unwrap();
        step(&rt);
    }
    assert_eq!(
        finish(&rt, 1),
        [
            "added true",
            "changed",
            "added true",
            "changed",
            "destroying 1",
            "added true",
            "changed",
        ]
    );
}

#[test]
fn a_load_after_the_retired_body_was_destroyed_and_collected() {
    let (rt, player) = player_with_a_rig();
    let first = rt.load_character(player).unwrap();
    rt.load_character(player).unwrap();
    rt.destroy(first);
    for _ in 0..3 {
        rt.lua().gc_collect().unwrap();
        {
            let w = &mut *rt.world_mut();
            w.physics.sync(&mut w.dom);
        }
        let end = rt.world().dom.journal().end();
        rt.trim_journal(end);
    }
    assert!(!rt.world().dom.contains(first));
    rt.load_character(player).unwrap();
}

#[test]
fn a_change_made_in_character_added_is_announced_once() {
    let (rt, player) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        player.CharacterAdded:Connect(function(c)
            c.ChildAdded:Connect(function(child) print("child", child.Name) end)
            Instance.new("Folder", c)
        end)
        "#,
        None,
    )
    .unwrap();
    rt.load_character(player).unwrap();
    assert_eq!(finish(&rt, 1), ["child Folder"]);
}

#[test]
fn a_tool_joins_starter_gear_only_beside_the_first_character() {
    let (rt, player) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        player.CharacterAdded:Connect(function()
            local tool = Instance.new("Tool")
            player:LoadCharacterAppearance(tool)
            print(tool.Parent and tool.Parent.Name)
        end)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..2 {
        rt.load_character(player).unwrap();
        step(&rt);
    }
    assert_eq!(finish(&rt, 1), ["StarterGear", "nil"]);
}

#[test]
fn a_dead_players_body_keeps_no_joint_made_later() {
    let (rt, player) = player_with_a_rig();
    rt.load_character(player).unwrap();
    step(&rt);
    let humanoid = {
        let w = rt.world();
        let character = w.dom.ref_property(player, "Character").unwrap();
        w.dom
            .find_first_child_of_class(character, "Humanoid")
            .unwrap()
    };
    rt.death_replicated(humanoid);
    rt.run_source(
        "Workspace.Join",
        r#"
        local c = game.Players:GetPlayers()[1].Character
        for _, class in {"Weld", "Motor6D", "WeldConstraint", "BallSocketConstraint"} do
            local joint = Instance.new(class)
            joint.Name = "Made" .. class
            if joint:IsA("BallSocketConstraint") then
                local a, b = Instance.new("Attachment", c.Head), Instance.new("Attachment", c.HumanoidRootPart)
                joint.Attachment0, joint.Attachment1 = a, b
            else
                joint.Part0, joint.Part1 = c.Head, c.HumanoidRootPart
            end
            joint.Parent = c
        end
        "#,
        None,
    )
    .unwrap();
    rt.process_deaths();
    rt.run_source(
        "Workspace.Check",
        r#"
        local c = game.Players:GetPlayers()[1].Character
        print(c:FindFirstChild("MadeWeld"), c:FindFirstChild("MadeMotor6D"))
        print(c.MadeWeldConstraint.Enabled, c.MadeBallSocketConstraint.Enabled)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["nil nil", "false true"]);
}

#[test]
fn a_spawned_humanoid_takes_whether_its_joints_break_from_the_starter_player() {
    let (rt, player) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        game:GetService("StarterPlayer").CharacterBreakJointsOnDeath = false
        player.CharacterAdded:Connect(function(character)
            print(character:FindFirstChildOfClass("Humanoid").BreakJointsOnDeath)
        end)
        "#,
        None,
    )
    .unwrap();
    rt.load_character(player).unwrap();
    assert_eq!(finish(&rt, 1), ["false"]);
}

#[test]
fn the_head_collides_on_a_body_that_wears_no_look_of_the_player() {
    let (rt, _) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        player.CharacterAdded:Connect(function(c) print(c.Head.CanCollide) end)
        local function loaded()
            print("loaded", player.Character.Head.CanCollide)
        end
        player:LoadCharacter()
        loaded()
        player.CanLoadCharacterAppearance = false
        player:LoadCharacter()
        loaded()
        player.CanLoadCharacterAppearance = true
        player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
        loaded()
        local named = Instance.new("HumanoidDescription")
        named.Head = 1
        player.CanLoadCharacterAppearance = false
        task.spawn(function()
            player:LoadCharacterWithHumanoidDescription(named)
        end)
        loaded()
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 5),
        [
            "true",
            "loaded false",
            "true",
            "loaded true",
            "true",
            "loaded true",
            "true",
            "loaded false"
        ]
    );
}

#[test]
fn a_players_respawn_location_is_used_while_it_may_spawn_there() {
    let (rt, player) = player_with_a_rig();
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        local function spawnAt(x)
            local s = Instance.new("SpawnLocation")
            s.Anchored = true
            s.Size = Vector3.new(6, 1, 6)
            s.Position = Vector3.new(x, 0.5, 0)
            s.Parent = workspace
            return s
        end
        spawnAt(60)
        local chosen = spawnAt(-60)
        player.RespawnLocation = chosen
        local loads = 0
        player.CharacterAdded:Connect(function(character)
            loads += 1
            local count = loads
            task.defer(function()
                print(math.round(character.HumanoidRootPart.Position.X / 10))
                if count == 4 then chosen.Enabled = false end
            end)
        end)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..6 {
        rt.load_character(player).unwrap();
        step(&rt);
    }
    assert_eq!(finish(&rt, 1), ["-6", "-6", "-6", "-6", "6", "6"]);
}
