//! Characters: their rigs, where they spawn, teams, respawning, and the
//! client simulating its own (docs/behavior/characters/).

use crate::tests::*;

#[test]
fn a_spawn_scatters_players_only_with_room_past_a_stud_margin() {
    for (x, z, scatters) in [
        (6.0, 6.0, false),
        (8.0, 8.0, false),
        (10.0, 6.0, false),
        (14.0, 5.0, false),
        (36.0, 2.0, false),
        (8.4, 8.0, true),
        (7.0, 10.0, true),
        (12.0, 6.0, true),
        (12.0, 12.0, true),
    ] {
        let setup = format!(
            r#"local s = Instance.new("SpawnLocation")
            s.Anchored = true
            s.Size = Vector3.new({x}, 1, {z})
            s.Position = Vector3.new(10, 0.5, 20)
            s.Parent = workspace
            "#
        );
        let names = ["A", "B", "C", "D"];
        let session = session_with(&setup, &names, 1.0 / 60.0, &Options::default());
        let server = session.server();
        let off_center = names.iter().any(|name| {
            let at = position(server, character(server, name).1);
            (at.x - 10.0).abs() > 0.05 || (at.z - 20.0).abs() > 0.05
        });
        assert_eq!(off_center, scatters, "{x} by {z}");
    }
}

/// R15 bodies are Roblox's rig file, read through content.
#[test]
fn r15_characters_come_from_the_rig_file() {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("rig-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/avatar")).unwrap();
    // A stand-in for Roblox's file, made here: a root part and a torso.
    let rig = r#"<roblox version="4"><Item class="Model" referent="M"><Properties><string name="Name">Player</string></Properties>
        <Item class="Part" referent="R"><Properties><string name="Name">HumanoidRootPart</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17</Y><Z>22</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>2</Y><Z>1</Z></Vector3></Properties>
          <Item class="Motor6D" referent="J"><Properties><string name="Name">Root</string><Ref name="Part0">R</Ref><Ref name="Part1">T</Ref>
            <CoordinateFrame name="C0"><X>0</X><Y>0.2</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame></Properties></Item></Item>
        <Item class="Part" referent="T"><Properties><string name="Name">UpperTorso</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17.2</Y><Z>22</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>1.6</Y><Z>1</Z></Vector3></Properties></Item>
        <Item class="Humanoid" referent="H"><Properties><string name="Name">Humanoid</string><token name="RigType">1</token><float name="HipHeight">1.35</float></Properties></Item>
        </Item></roblox>"#;
    std::fs::write(
        dir.join("content/avatar/characterR15DynamicHeadV2.rbxm"),
        rig,
    )
    .unwrap();
    let session = session_with("", &["A"], 1.0 / 60.0, &install_options(&dir));
    let server = session.server();
    let (model, root) = character(server, "A");
    let w = server.runtime.world();
    let dom = &w.dom;
    let torso = dom.find_first_child(model, "UpperTorso", false).unwrap();
    let humanoid = dom.find_first_child_of_class(model, "Humanoid").unwrap();
    assert_eq!(dom.name(model), "A");
    assert!(
        dom.find_first_child_of_class(humanoid, "HumanoidDescription")
            .is_some()
    );
    // No spawn: feet 100 studs up, above the origin (measured).
    let at = position(server, root);
    assert!((at.y - (100.0 + 1.0 + 0.01)).abs() < 0.05, "{at}");
    assert!((position(server, torso).y - at.y - 0.2).abs() < 1e-3);
    // A new description's BodyTypeScale 0.3 (Studio: 1.9432, 1.6980, 1.0040).
    let size = dom.vector3_property(torso, "Size").unwrap();
    assert!(
        (size - glam::Vec3::new(1.9432, 1.698, 1.004))
            .abs()
            .max_element()
            < 1e-3,
        "{size}"
    );
    drop(w);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_rig_file_spawns_a_walking_stand_in_r15() {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("stand-in-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content")).unwrap();
    let options = install_options(&dir);
    let mut server = Server::new(&options).unwrap();
    let floor = r#"local floor = Instance.new("SpawnLocation")
        floor.Anchored = true
        floor.Size = Vector3.new(80, 1, 80)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace"#;
    add_script(&server, "ServerScriptService", "Floor", floor);
    let walk = r#"local player = game.Players.LocalPlayer
        local character = player.Character or player.CharacterAdded:Wait()
        local humanoid = character:WaitForChild("Humanoid")
        local root = character:WaitForChild("HumanoidRootPart")
        task.wait(1)
        local from = root.Position
        humanoid:Move(Vector3.new(1, 0, 0))
        task.wait(0.5)
        humanoid:Move(Vector3.zero)
        print("walked", root.Position.X - from.X > 4, humanoid.RigType.Name)"#;
    add_local_script(&server, "Walk", walk);
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(3.0);
    let log = lines(session.client(0).unwrap());
    assert!(log.iter().any(|l| l == "walked true R15"), "{log:?}");
    let server = session.server();
    let (model, root) = character(server, "A");
    let at = position(server, root);
    assert!((at.y - 3.1925).abs() < 0.05, "{at}");
    let w = server.runtime.world();
    let dom = &w.dom;
    let part = |name| dom.find_first_child(model, name, false).unwrap();
    let size = dom.vector3_property(part("UpperTorso"), "Size").unwrap();
    assert!(
        (size - glam::Vec3::new(1.9432, 1.698, 1.004))
            .abs()
            .max_element()
            < 1e-3,
        "{size}"
    );
    let joints = dom
        .descendants(model)
        .into_iter()
        .filter(|&d| dom.class_name(d) == "Motor6D")
        .count();
    assert_eq!(joints, 15);
    assert!(dom.find_first_child(model, "Torso", false).is_none());
    drop(w);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Joining players fill the auto-assignable team with the fewest
/// players, and spawn on their team's spawns.
#[test]
fn teams_assign_players_and_their_spawns() {
    let setup = r#"local function team(name, color)
            local t = Instance.new("Team")
            t.Name = name
            t.TeamColor = BrickColor.new(color)
            t.Parent = game:GetService("Teams")
        end
        team("Red", "Bright red")
        team("Blue", "Bright blue")
        local function spawn(x, color)
            local s = Instance.new("SpawnLocation")
            s.Anchored = true
            s.Size = Vector3.new(6, 1, 6)
            s.Position = Vector3.new(x, 0.5, 0)
            s.Neutral = false
            s.TeamColor = BrickColor.new(color)
            s.Parent = workspace
        end
        spawn(-30, "Bright red")
        spawn(30, "Bright blue")
        "#;
    let session = session_with(setup, &["A", "B"], 1.0 / 60.0, &Options::default());
    let server = session.server();
    let (_, a) = character(server, "A");
    let (_, b) = character(server, "B");
    // Spawns 6 studs across put players at their center (measured), with
    // a ForceField for the default 10 seconds.
    assert_eq!(position(server, a).x, -30.0);
    assert_eq!(position(server, b).x, 30.0);
    let w = server.runtime.world();
    let players = w.dom.find_service("Players").unwrap();
    let team = |name| {
        let p = w.dom.find_first_child(players, name, false).unwrap();
        w.dom
            .ref_property(p, "Team")
            .map(|t| w.dom.name(t).to_owned())
    };
    assert_eq!(
        [team("A"), team("B")],
        [Some("Red".into()), Some("Blue".into())]
    );
}

/// A player in a place without teams is neutral, with White as its
/// `TeamColor` (measured in Studio 0.747).
#[test]
fn players_start_neutral() {
    let session = session_with("", &["A"], 1.0 / 60.0, &Options::default());
    let w = session.server().runtime.world();
    let players = w.dom.find_service("Players").unwrap();
    let a = w.dom.find_first_child(players, "A", false).unwrap();
    assert_eq!(w.dom.bool_property(a, "Neutral"), Some(true));
    assert_eq!(
        w.dom.brick_color_property(a, "TeamColor"),
        rook_types::BrickColor::from_number(1)
    );
}

/// A dead character's player respawns `Players.RespawnTime` after Died.
#[test]
fn players_respawn_after_dying() {
    let setup = r#"game.Players.RespawnTime = 1
        game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                print("added", math.round(time() * 10) / 10)
                c:WaitForChild("Humanoid").Died:Connect(function() print("died", math.round(time() * 10) / 10) end)
            end)
        end)
        task.wait(0.5)
        game.Players.A.Character.Humanoid.Health = 0
        "#;
    let session = session_with(setup, &["A"], 2.0, &Options::default());
    assert_eq!(
        lines(session.server()),
        ["added 0", "died 0.5", "added 1.5"]
    );
}

/// A manual LoadCharacter while a dead character waits to respawn cancels
/// the pending respawn: one character comes, not two.
#[test]
fn manual_load_character_cancels_a_pending_respawn() {
    let setup = r#"game.Players.RespawnTime = 1
        game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                print("added", math.round(time() * 10) / 10)
            end)
        end)
        task.wait(0.5)
        game.Players.A.Character.Humanoid.Health = 0
        task.wait(0.2)
        game.Players.A:LoadCharacter()
        "#;
    let session = session_with(setup, &["A"], 2.5, &Options::default());
    assert_eq!(lines(session.server()), ["added 0", "added 0.7"]);
}

/// A character that falls out of the world dies, and its player respawns:
/// the fall takes its Head and Torso (creator-docs Humanoid: the Head "must
/// be attached to a part named Torso, or the Humanoid will die
/// immediately"). With nothing under it, a character falls from 103 studs
/// to the default -500 in 2.5 s.
#[test]
fn players_respawn_after_falling_out_of_the_world() {
    let setup = r#"game.Players.RespawnTime = 1
        game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                print("added", math.round(time() * 10) / 10)
                c:WaitForChild("Humanoid").Died:Connect(function() print("died", math.round(time() * 10) / 10) end)
            end)
        end)
        "#;
    let session = session_with(setup, &["A"], 4.0, &Options::default());
    assert_eq!(
        lines(session.server()),
        ["added 0", "died 2.5", "added 3.5"]
    );
}

/// What a `Died` handler changes after the server's step reaches every
/// reader of the journal before the session trims it: a script it moves
/// into ServerScriptService starts, and an Explosion it makes goes off.
/// Both were lost, read only at the next step after the trim.
#[test]
fn changes_after_a_step_reach_every_reader() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(&server, "ServerStorage", "Late", "print('late runs')");
    let setup = r#"game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                c:WaitForChild("Humanoid").Died:Connect(function()
                    game.ServerStorage.Late.Parent = game.ServerScriptService
                    local x = Instance.new("Explosion")
                    x.Position = c.HumanoidRootPart.Position
                    local hit = false
                    x.Hit:Connect(function()
                        if not hit then
                            hit = true
                            print("blast hit")
                        end
                    end)
                    x.Parent = workspace
                end)
            end)
        end)
        task.wait(0.5)
        game.Players.A.Character.Humanoid.Health = 0
        "#;
    add_script(&server, "ServerScriptService", "Setup", setup);
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    let mut log = lines(session.server());
    log.sort();
    assert_eq!(log, ["blast hit", "late runs"]);
}

/// The client simulates its own character and the server takes what it
/// sends: the server has the client's position after each session frame,
/// other clients show it there once their playback delay has passed
/// (docs/behavior/replication.md#physics), the server's Touched fires for
/// it, and the server's own moves reach the client.
#[test]
fn clients_simulate_their_own_characters() {
    let setup = r#"local pad = Instance.new("Part")
        pad.Name = "Pad"
        pad.Anchored = true
        pad.Size = Vector3.new(20, 1, 20)
        pad.Position = Vector3.new(0, 50, 0)
        pad.Parent = workspace
        local touched = false
        pad.Touched:Connect(function(hit)
            if not touched then
                touched = true
                print("touched by", hit.Parent.Name)
            end
        end)
        game.Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            p.CharacterAdded:Connect(function(c)
                local root = c:WaitForChild("HumanoidRootPart")
                task.wait(2)
                print("owner", root:GetNetworkOwner() == p)
                root.CFrame = CFrame.new(100, 200, 0)
            end)
        end)
        "#;
    let mut session = session_with(setup, &["A", "B"], 1.5, &Options::default());
    let (_, root) = character(session.server(), "A");
    let client_root = |session: &Session, index: usize| {
        let client = session.client(index).unwrap();
        let w = client.runtime.world();
        let players = w.dom.find_service("Players").unwrap();
        let a = w.dom.find_first_child(players, "A", false).unwrap();
        let c = w.dom.ref_property(a, "Character").unwrap();
        w.dom
            .find_first_child(c, "HumanoidRootPart", false)
            .unwrap()
    };
    let (mine, theirs) = (client_root(&session, 0), client_root(&session, 1));
    // Fallen from 103.01 onto the pad on A's client.
    let fallen = position(session.client(0).unwrap(), mine);
    assert!((fallen.y - 53.5).abs() < 0.6, "{fallen}");
    assert_eq!(position(session.server(), root), fallen);
    session.run_for(0.3);
    let shown = position(session.client(1).unwrap(), theirs);
    assert!((shown - fallen).length() < 0.01, "{shown} {fallen}");
    session.run_for(0.72);
    assert_eq!(lines(session.server()), ["touched by A", "owner true"]);
    let moved = position(session.client(0).unwrap(), mine);
    assert!(moved.x == 100.0 && moved.y > 150.0, "{moved}");
}

/// An anchored part is the server's (creator-docs "Network ownership"): a
/// pose its client sent before it heard of the anchoring, arriving after
/// the server moved the anchored character, doesn't undo the move. A lift
/// that anchors its riders and carries them down otherwise dropped them
/// back where they boarded once they were let go.
#[test]
fn a_late_pose_doesnt_move_an_anchored_character() {
    use crate::session::host::{ServerHost, ToServer};
    let mut server = Server::new(&Options::default()).unwrap();
    server.start();
    let mut host = ServerHost::new(server);
    let (index, _) = host.join("A", 1).unwrap();
    for _ in 0..10 {
        host.step();
    }
    let (_, root) = character(host.server(), "A");
    let boarded = position(host.server(), root);
    {
        let mut w = host.server_mut().runtime().world_mut();
        w.dom
            .set_property_by_name(root, "Anchored", Value::Bool(true))
            .unwrap();
        let below = rook_types::CFrame::from_position(glam::Vec3::new(0.0, -100.0, 0.0));
        rook_physics::assembly::move_part(&mut w.dom, root, below).unwrap();
    }
    host.deliver(
        index,
        ToServer::Pose {
            part: root,
            cframe: rook_types::CFrame::from_position(boarded),
            linear: glam::Vec3::ZERO,
            angular: glam::Vec3::ZERO,
        },
    );
    assert_eq!(position(host.server(), root).y, -100.0);
}

#[test]
fn a_shield_expires_after_its_spawn_duration() {
    let setup = r#"local pad = Instance.new("SpawnLocation")
        pad.Anchored = true
        pad.Duration = 1
        pad.Parent = workspace
        "#;
    let mut session = session_with(setup, &["A"], 0.9, &Options::default());
    let (model, _) = character(session.server(), "A");
    let shielded = |session: &Session| {
        let w = session.server().runtime.world();
        w.dom
            .find_first_child_of_class(model, "ForceField")
            .is_some()
    };
    assert!(shielded(&session));
    session.run_for(0.2);
    assert!(!shielded(&session));
}

#[test]
fn a_shield_timer_outlives_a_player_who_left() {
    let setup = r#"local pad = Instance.new("SpawnLocation")
        pad.Anchored = true
        pad.Duration = 2
        pad.Parent = workspace
        task.delay(3, function()
            print("still running", #game.Players:GetPlayers())
        end)
        "#;
    let mut session = session_with(setup, &["A", "B"], 0.5, &Options::default());
    let (model, _) = character(session.server(), "B");
    let field = {
        let w = session.server().runtime.world();
        w.dom
            .find_first_child_of_class(model, "ForceField")
            .unwrap()
    };
    assert!(session.leave(1));
    session.server().runtime.lua().gc_collect().unwrap();
    session.run_for(1.0);
    assert!(
        !(session.server().runtime.world().dom.ids()).any(|id| id == field),
        "the shield is collected before its timer is due"
    );
    session.run_for(2.0);
    assert_eq!(lines(session.server()), ["still running 1"]);
}

#[test]
fn debris_timers_outlive_items_destroyed_early() {
    let setup = r#"local Debris = game:GetService("Debris")
        local kept = Instance.new("Folder")
        kept.Name = "Kept"
        kept.Destroying:Connect(function() print("kept destroying") end)
        kept.Parent = workspace
        Debris:AddItem(kept, 1)
        Debris:AddItem(kept, 1.5)
        do
            local early = Instance.new("Folder")
            early.Name = "Early"
            early.Parent = workspace
            Debris:AddItem(early, 1)
            early:Destroy()
        end
        task.delay(2, function() print("after", workspace:FindFirstChild("Kept")) end)
        "#;
    let mut session = session_with(setup, &[], 0.1, &Options::default());
    session.server().runtime.lua().gc_collect().unwrap();
    session.run_for(2.0);
    assert_eq!(lines(session.server()), ["kept destroying", "after nil"]);
}

#[test]
fn death_separates_rig_once_unless_disabled() {
    let session = session_with(
        r#"
        game.Players.RespawnTime = 0.6
        for i=1,2 do
            task.wait(1)
            local c = game.Players.A.Character
            local h, head, root = c.Humanoid, c.Head, c.HumanoidRootPart
            h.BreakJointsOnDeath = i == 1
            local function count()
                local n=0
                for _,j in c:GetDescendants() do if j:IsA("Motor6D") then n+=1 end end
                return n
            end
            print(count())
            h.Died:Connect(function() print("died",count()) end)
            h.Health=0
            task.wait(0.1)
            h.Health=0
            print(head.AssemblyRootPart == root.AssemblyRootPart)
        end
    "#,
        &["A"],
        2.5,
        &Options::default(),
    );
    assert_eq!(
        lines(session.server()),
        ["15", "died 0", "false", "15", "died 15", "true"]
    );
}

#[test]
fn a_player_with_upgraded_joints_walks_poses_holds_dies_and_returns_like_one_with_motors() {
    let common = r#"
        local function joints(c)
            local n = {Motor6D = 0, AnimationConstraint = 0, BallSocketConstraint = 0,
                NoCollisionConstraint = 0}
            for _, d in c:GetDescendants() do
                if n[d.ClassName] and d.Name ~= "RightGrip" then n[d.ClassName] += 1 end
            end
            return n.Motor6D .. " " .. n.AnimationConstraint .. " " .. n.BallSocketConstraint
                .. " " .. n.NoCollisionConstraint
        end
        local function whole(c)
            local root = c.HumanoidRootPart.AssemblyRootPart
            for _, d in c:GetChildren() do
                if d:IsA("BasePart") and d.AssemblyRootPart ~= root then return false end
            end
            return true
        end
        local function hand(c)
            return c.HumanoidRootPart.CFrame:PointToObjectSpace(c.RightHand.Position)
        end
        local function held(c)
            local tool = c:FindFirstChildOfClass("Tool")
            return tool and (tool.Handle.Position - c.RightHand.Position).Magnitude < 1.5
        end
    "#;
    let server_script = r#"
        local Players = game:GetService("Players")
        Players.RespawnTime = 0.5
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Parent = true, Vector3.new(400, 1, 400), workspace
        local player = Players.PlayerAdded:Wait()
        local c = player.Character or player.CharacterAdded:Wait()
        task.wait(0.5)
        print("built", joints(c), whole(c))
        local tool, handle = Instance.new("Tool"), Instance.new("Part")
        handle.Name, handle.Size, handle.Parent = "Handle", Vector3.one, tool
        tool.Parent = player.Backpack
        c.Humanoid:EquipTool(tool)
        task.wait(1.5)
        print("server", held(c), whole(c), c.HumanoidRootPart.Position.X > 5)
        player.CharacterAdded:Once(function(new)
            task.wait(0.5)
            print("again", joints(new), whole(new))
        end)
        c.Humanoid.Health = 0
        task.wait(0.2)
        print("dead", whole(c))
    "#;
    let client_script = r#"
        local c = game.Players.LocalPlayer.Character or game.Players.LocalPlayer.CharacterAdded:Wait()
        if _G.ran then return end
        _G.ran = true
        local h = c:WaitForChild("Humanoid")
        task.wait(0.6)
        print("client", joints(c), whole(c))
        h:MoveTo(c.HumanoidRootPart.Position + Vector3.new(12, 0, 0))
        local ik = Instance.new("IKControl")
        local target = Instance.new("Part")
        target.Anchored, target.CanCollide, target.Parent = true, false, workspace
        ik.Type, ik.SmoothTime = Enum.IKControlType.Position, 0
        ik.ChainRoot, ik.EndEffector, ik.Target = c.RightUpperArm, c.RightHand, target
        ik.Parent = h
        for _ = 1, 60 do
            target.CFrame = c.HumanoidRootPart.CFrame * CFrame.new(1, 0.5, -1.8)
            task.wait()
        end
        print("client", held(c), whole(c), c.HumanoidRootPart.Position.X > 5, hand(c).Z < -1)
    "#;
    for (upgrade, joints) in [(1, "15 0 0 0"), (2, "0 15 14 19")] {
        let server = Server::new(&Options::default()).unwrap();
        let starter = service(&server, "StarterPlayer");
        server
            .runtime
            .world_mut()
            .dom
            .set_property_by_name(starter, "AvatarJointUpgrade", Value::Enum(upgrade))
            .unwrap();
        add_local_script(&server, "Act", &format!("{common}{client_script}"));
        let session = start_session(
            server,
            &format!("{common}{server_script}"),
            &["A"],
            4.0,
            &Options::default(),
        );
        assert_eq!(
            lines(session.server()),
            [
                format!("built {joints} true"),
                "server true true true".to_owned(),
                "dead false".to_owned(),
                format!("again {joints} true"),
            ],
            "upgrade={upgrade}"
        );
        assert_eq!(
            lines(session.client(0).unwrap()),
            [
                format!("client {joints} true"),
                "client true true true true".to_owned(),
            ],
            "upgrade={upgrade}"
        );
    }
}

#[test]
fn npc_death_respects_anchoring_and_constraint_kind() {
    let session = session_with(
        r#"
        for _, anchored in {true,false} do
            local c=Instance.new("Model")
            local function part(name,y)
                local v=Instance.new("Part")
                v.Name=name v.Position=Vector3.new(40,y,0) v.CanCollide=false v.Parent=c
                return v
            end
            local root,body,head=part("HumanoidRootPart",20),part("Torso",21),part("Head",22)
            root.Anchored=anchored
            local function join(kind,a,b)
                local j=Instance.new(kind)
                j.Part0=a j.Part1=b j.Parent=a
                return j
            end
            join("Motor6D",root,body)
            local neck=join("Motor6D",body,head)
            neck.Name="Neck"
            local hat=join("Weld",head,part("Handle",23))
            local extra=join("WeldConstraint",body,part("Extra",24))
            local h=Instance.new("Humanoid")
            h.Parent=c c.Parent=workspace
            h.Died:Connect(function()
                print(neck.Parent~=nil,hat.Parent~=nil,extra.Parent==body,extra.Enabled,head.CanCollide)
            end)
            task.wait(0.1)
            h.Health=0
            task.wait(0.1)
            c:Destroy()
        end
    "#,
        &[],
        0.6,
        &Options::default(),
    );
    assert_eq!(
        lines(session.server()),
        ["true true true true false", "false false true false true"]
    );
}

#[test]
fn health_that_was_zero_before_the_first_step_kills_only_after_a_heal_or_a_loss() {
    let session = session_with(
        r#"
        local floor=Instance.new("Part")
        floor.Anchored=true floor.Size=Vector3.new(400,1,40) floor.Position=Vector3.new(0,0,0) floor.Parent=workspace
        local function npc(x)
            local c=Instance.new("Model")
            local function part(name,y)
                local v=Instance.new("Part")
                v.Name=name v.Size=Vector3.new(2,1,1) v.Position=Vector3.new(x,y,0) v.Parent=c
                return v
            end
            local root,body,head=part("HumanoidRootPart",4),part("Torso",4),part("Head",5.5)
            local function join(a,b,name)
                local j=Instance.new("Motor6D")
                j.Name=name j.Part0=a j.Part1=b j.C0=a.CFrame:ToObjectSpace(b.CFrame) j.Parent=a
            end
            join(root,body,"RootJoint")
            join(body,head,"Neck")
            local h=Instance.new("Humanoid")
            h.Parent=c
            return c,h
        end
        local function zero(h) h.Health=0 end
        local cases={
            {"zero again",zero,nil,zero},
            {"damage",zero,nil,function(h) h:TakeDamage(10) end},
            {"same frame",nil,zero,zero},
            {"healed",zero,nil,function(h) h.Health=50 task.wait(0.1) h.Health=0 end},
            {"neck",zero,nil,function(h) h.Parent:BreakJoints() end},
            {"state",zero,nil,function(h) h:ChangeState(Enum.HumanoidStateType.Dead) end},
            {"stepped",nil,function(h) task.wait(0.1) h.Health=0 end},
            {"early damage",function(h) h:TakeDamage(1000) end},
            {"lethal",nil,function(h) task.wait(0.1) h:TakeDamage(1000) end},
        }
        for i,case in cases do
            local label,before,after,later=table.unpack(case,1,4)
            task.spawn(function()
                local c,h=npc(i*20-80)
                local died=false
                h.Died:Connect(function() died=true end)
                if before then before(h) end
                c.Parent=workspace
                if after then after(h) end
                local now=h:GetState().Name
                task.wait(0.5)
                local first=tostring(died).." "..h:GetState().Name
                if later then later(h) end
                task.wait(0.5+i/100)
                print(label,now,first,died,h.Health)
            end)
        end
    "#,
        &[],
        2.5,
        &Options::default(),
    );
    assert_eq!(
        lines(session.server()),
        [
            "zero again Running false Running false 0",
            "damage Running false Running false -10",
            "same frame Running false Running false 0",
            "neck Running false Running true 0",
            "state Running false Running true 0",
            "early damage Running false Running false -900",
            "healed Running false Running true 0",
            "stepped Running true Dead true 0",
            "lethal Running true Dead true 0",
        ]
    );
}

#[test]
fn a_character_zeroed_before_its_first_step_falls_and_lives() {
    let session = session_with(
        r#"
        game.Players.PlayerAdded:Connect(function(p)
            task.wait(0.3)
            p.CharacterAdded:Connect(function(c)
                local h=c:WaitForChild("Humanoid")
                local died=false
                h.Died:Connect(function() died=true end)
                h.Health=0
                task.wait()
                c:PivotTo(CFrame.new(0,200,0))
                task.wait(0.5)
                print(died,h.Health,h:GetState().Name)
            end)
            p:LoadCharacter()
        end)
    "#,
        &["A"],
        2.0,
        &Options::default(),
    );
    assert_eq!(lines(session.server()), ["false 0 Freefall"]);
}

#[test]
fn a_spawn_over_64_square_studs_scatters_its_players_on_both_axes() {
    for (x, z, scattered) in [(10, 6, false), (8, 8, false), (12, 6, true)] {
        let setup = format!(
            r#"local s = Instance.new("SpawnLocation")
            s.Anchored = true
            s.Size = Vector3.new({x}, 1, {z})
            s.Position = Vector3.new(10, 0.5, 20)
            s.Duration = 0
            s.Parent = workspace
            "#
        );
        let names = ["A", "B", "C", "D"];
        let session = session_with(&setup, &names, 1.0 / 60.0, &Options::default());
        let server = session.server();
        let off: Vec<_> = names
            .iter()
            .map(|name| position(server, character(server, name).1))
            .map(|at| ((at.x - 10.0).abs() > 0.2, (at.z - 20.0).abs() > 0.2))
            .collect();
        assert_eq!(off.iter().any(|o| o.0), scattered, "{x}x{z}: {off:?}");
        assert_eq!(off.iter().any(|o| o.1), scattered, "{x}x{z}: {off:?}");
    }
}

#[test]
fn a_death_the_client_causes_reaches_the_server_and_it_respawns() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_local_script(
        &server,
        "Kill",
        r#"
        local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        for _, way in {
            function(h) h.Health = 0 end,
            function(_, c) c:BreakJoints() end,
            function(h) h:ChangeState(Enum.HumanoidStateType.Dead) end,
        } do
            local h = c:WaitForChild("Humanoid")
            task.wait(0.5)
            way(h, c)
            c = p.CharacterAdded:Wait()
        end
        "#,
    );
    add_script(
        &server,
        "ServerScriptService",
        "Watch",
        r#"
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size = true, Vector3.new(400, 1, 400)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace
        game.Players.RespawnTime = 0.5
        local loads = 0
        game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                loads += 1
                print("added")
                local h = c:WaitForChild("Humanoid")
                h.Died:Connect(function()
                    print("died", h.Health)
                end)
                if loads == 4 then
                    task.wait(0.5)
                    c:BreakJoints()
                end
            end)
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(8.0);
    assert_eq!(
        lines(session.server()),
        [
            "added", "died 0", "added", "died 0", "added", "died 0", "added", "died 0", "added"
        ]
    );
}

#[test]
fn the_server_hears_the_states_of_a_clients_jump_and_death() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_local_script(
        &server,
        "Drive",
        r#"
        local p = game.Players.LocalPlayer
        local h = (p.Character or p.CharacterAdded:Wait()):WaitForChild("Humanoid")
        task.wait(3)
        h:ChangeState(Enum.HumanoidStateType.Jumping)
        task.wait(2)
        h.Health = 0
        "#,
    );
    add_script(
        &server,
        "ServerScriptService",
        "Watch",
        r#"
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size = true, Vector3.new(400, 1, 400)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace
        game.Players.RespawnTime = 30
        local h = game.Players.PlayerAdded:Wait().CharacterAdded:Wait():WaitForChild("Humanoid")
        task.wait(2.5)
        h.Died:Connect(function() print("died") end)
        h.StateChanged:Connect(function(old, new)
            print(old.Name, new.Name, h:GetState().Name)
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(7.0);
    assert_eq!(
        lines(session.server()),
        [
            "Running Jumping Jumping",
            "Jumping Freefall Freefall",
            "Freefall Landed Landed",
            "Landed Running Running",
            "died",
            "Running Dead Dead",
        ]
    );
}

#[test]
fn a_character_that_replaces_another_falls_down_for_a_moment_on_the_server() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Watch",
        r#"
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size = true, Vector3.new(400, 1, 400)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace
        local p = game.Players.PlayerAdded:Wait()
        local function watch(label, c)
            c:WaitForChild("Humanoid").StateChanged:Connect(function(old, new)
                print(label, old.Name, new.Name)
            end)
        end
        watch("first", p.Character or p.CharacterAdded:Wait())
        task.wait(0.5)
        p.CharacterAdded:Connect(function(c) watch("second", c) end)
        p:LoadCharacter()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(3.0);
    let said = lines(session.server());
    assert!(
        !said.contains(&"first Running FallingDown".to_owned()),
        "{said:?}"
    );
    assert_eq!(
        said[1..3],
        ["second Running FallingDown", "second FallingDown Running"],
        "{said:?}"
    );
}
