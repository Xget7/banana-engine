use super::*;

#[test]
fn mover_force_readers_stay_zero_while_the_mover_pushes() {
    let mut server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            for class, goal in { BodyPosition = "Position", BodyVelocity = "Velocity" } do
                local part = Instance.new("Part")
                part.Position = Vector3.new(0, 1000, 0)
                local mover = Instance.new(class)
                mover.MaxForce = Vector3.one * 1e6
                mover[goal] = if goal == "Position" then Vector3.new(0, 1010, 0) else Vector3.new(0, 5, 0)
                mover.Parent = part
                part.Parent = workspace
                for _ = 1, 10 do
                    game:GetService("RunService").Heartbeat:Wait()
                end
                print(class, part.Position.Y > 1000.01, mover:GetLastForce(), mover:lastForce())
                part:Destroy()
            end
            print("done")
            "#,
        )
        .unwrap();
    let mut out = step_until(&mut server, |out| out.iter().any(|l| l == "done"));
    out.sort();
    assert_eq!(
        out,
        [
            "BodyPosition true 0, 0, 0 0, 0, 0",
            "BodyVelocity true 0, 0, 0 0, 0, 0",
            "done",
        ]
    );
}

#[test]
fn a_joint_frame_with_no_turn_leaves_its_part_nowhere() {
    let mut server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local function turn(c)
                local parts = {}
                for i, x in { c:GetComponents() } do
                    parts[i] = if x ~= x then "nan" else string.format("%.9g", x)
                end
                return table.concat(parts, ",", 4)
            end
            local frames = {
                { "flat", CFrame.new(0, 2, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1) },
                { "zero", CFrame.new(0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) },
            }
            for _, class in { "Weld", "Motor6D" } do
                for _, frame in frames do
                    for _, anchored in { true, false } do
                        local label = `{class} {frame[1]} {if anchored then "anchored" else "loose"}`
                        local a, b = Instance.new("Part"), Instance.new("Part")
                        a.Anchored = anchored
                        a.CFrame, b.CFrame = CFrame.new(300, 200, 300), CFrame.new(300, 206, 300)
                        a.Parent, b.Parent = workspace, workspace
                        local joint = Instance.new(class)
                        joint.Part0, joint.Part1 = a, b
                        joint.C0 = frame[2]
                        joint.Parent = a
                        print(label, "joined", b.CFrame)
                        for _ = 1, 2 do
                            game:GetService("RunService").Heartbeat:Wait()
                        end
                        print(label, "later", b.Parent ~= nil, turn(b.CFrame), b.Position - a.Position)
                        joint:Destroy()
                        a:Destroy()
                        b:Destroy()
                    end
                end
            end
            print("done")
            "#,
        )
        .unwrap();
    let out = step_until(&mut server, |out| out.iter().any(|l| l == "done"));
    assert_eq!(
        out,
        [
            "Weld flat anchored joined NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
            "Weld flat anchored later true nan,nan,nan,nan,nan,nan,nan,nan,nan nan, nan, nan",
            "Weld flat loose joined 300, 206, 300, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "Weld flat loose later true 1,0,0,0,1,0,0,0,1 nan, nan, nan",
            "Weld zero anchored joined NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
            "Weld zero anchored later true nan,nan,nan,nan,nan,nan,nan,nan,nan nan, nan, nan",
            "Weld zero loose joined 300, 206, 300, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "Weld zero loose later true 1,0,0,0,1,0,0,0,1 nan, nan, nan",
            "Motor6D flat anchored joined NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
            "Motor6D flat anchored later true nan,nan,nan,nan,nan,nan,nan,nan,nan nan, nan, nan",
            "Motor6D flat loose joined 300, 206, 300, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "Motor6D flat loose later true 1,0,0,0,1,0,0,0,1 nan, nan, nan",
            "Motor6D zero anchored joined NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
            "Motor6D zero anchored later true nan,nan,nan,nan,nan,nan,nan,nan,nan nan, nan, nan",
            "Motor6D zero loose joined 300, 206, 300, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "Motor6D zero loose later true 1,0,0,0,1,0,0,0,1 nan, nan, nan",
            "done",
        ]
    );
}

#[test]
fn a_part_a_broken_joint_left_nowhere_does_not_stop_the_world() {
    let mut server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local wait = function(count)
                for _ = 1, count do
                    game:GetService("RunService").Heartbeat:Wait()
                end
            end
            local a, b, other = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
            a.Anchored = true
            a.CFrame, b.CFrame = CFrame.new(300, 200, 300), CFrame.new(300, 206, 300)
            other.Position = Vector3.new(0, 500, 0)
            a.Parent, b.Parent, other.Parent = workspace, workspace, workspace
            local joint = Instance.new("Motor6D")
            joint.Part0, joint.Part1 = a, b
            joint.C0 = CFrame.new(0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
            joint.Parent = a
            wait(3)
            joint.C0 = CFrame.new(0, 2, 0)
            wait(3)
            print("mended", b.Position)
            joint.C0 = CFrame.new(0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
            wait(3)
            joint:Destroy()
            wait(10)
            local y = other.Position.Y
            wait(10)
            print(y < 500, other.Position.Y < y, a.Position)
            print("done")
            "#,
        )
        .unwrap();
    let out = step_until(&mut server, |out| out.iter().any(|l| l == "done"));
    assert_eq!(
        out,
        ["mended 300, 202, 300", "true true 300, 200, 300", "done"]
    );
}

#[test]
fn a_skateboard_impulse_moves_the_board_at_the_next_step() {
    let mut server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            workspace.Gravity = 0
            local function board(size)
                local b = Instance.new("SkateboardPlatform")
                b.Size = size
                b.Position = Vector3.new(0, 1000, 0)
                b.CanCollide = false
                b.Parent = workspace
                return b
            end
            local light, heavy = board(Vector3.one), board(Vector3.one * 4)
            for _, b in { light, heavy } do
                b:ApplySpecificImpulse(Vector3.new(3, 0, 0))
                print(b.Velocity)
            end
            for _ = 1, 3 do
                game:GetService("RunService").Heartbeat:Wait()
            end
            for _, b in { light, heavy } do
                print(b.Position.X > 0, math.round(b.Velocity.X))
            end
            print("done")
            "#,
        )
        .unwrap();
    let out = step_until(&mut server, |out| out.iter().any(|l| l == "done"));
    assert_eq!(out, ["0, 0, 0", "0, 0, 0", "true 3", "true 3", "done"]);
}

#[test]
fn a_client_removes_its_own_fallen_parts() {
    let server = Server::new(&Options::default()).unwrap();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Faller", 10).unwrap();
    session
        .client(index)
        .unwrap()
        .run_extra_script(
            r#"
            local function drop(name, anchored)
                local part = Instance.new("Part")
                part.Name, part.Anchored, part.CanCollide = name, anchored, false
                part.Position = Vector3.new(3000, workspace.FallenPartsDestroyHeight - 100, 3000)
                part.Parent = workspace
            end
            drop("Loose", false)
            drop("Held", true)
            "#,
        )
        .unwrap();
    session.run_for(0.5);
    let client = session.client(index).unwrap();
    client
        .run_extra_script(
            r#"print(workspace:FindFirstChild("Loose"), workspace:FindFirstChild("Held"))"#,
        )
        .unwrap();
    assert_eq!(lines(client), ["nil Held"]);
}

#[test]
fn a_transform_written_after_a_step_reaches_the_part_in_the_next_one() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Pose",
        r#"
        workspace.Gravity = 0
        local RunService = game:GetService("RunService")
        for i, class in { "Motor6D", "AnimationConstraint" } do
            local a, b = Instance.new("Part"), Instance.new("Part")
            a.Anchored, a.CanCollide, b.CanCollide = true, false, false
            a.Position, b.Position = Vector3.new(i * 20, 50, 0), Vector3.new(i * 20, 52, 0)
            a.Parent, b.Parent = workspace, workspace
            local joint = Instance.new(class)
            if class == "Motor6D" then
                joint.C0 = CFrame.new(0, 2, 0)
                joint.Part0, joint.Part1 = a, b
            else
                local near, far = Instance.new("Attachment"), Instance.new("Attachment")
                near.Position = Vector3.new(0, 2, 0)
                near.Parent, far.Parent = a, b
                joint.IsKinematic = true
                joint.Attachment0, joint.Attachment1 = near, far
            end
            joint.Parent = b
            task.wait(0.1)
            for n, from in { "PostSimulation", "Heartbeat" } do
                RunService[from]:Wait()
                joint.Transform = CFrame.new(n, 0, 0)
                workspace:Raycast(Vector3.new(0, 500, 0), Vector3.new(0, -1, 0))
                RunService.PreSimulation:Wait()
                local before = b.Position.X - a.Position.X
                RunService.PostSimulation:Wait()
                print(class, from, before, b.Position.X - a.Position.X)
            end
        end
        "#,
    );
    s.start();
    s.run_for(1.0);
    assert_eq!(
        lines(&s),
        [
            "Motor6D PostSimulation 0 1",
            "Motor6D Heartbeat 1 2",
            "AnimationConstraint PostSimulation 0 1",
            "AnimationConstraint Heartbeat 1 2",
        ]
    );
}

#[test]
fn a_dying_npc_keeps_its_joints_on_the_server_while_a_player_owns_it() {
    let server = Server::new(&Options::default()).unwrap();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Owner", 10).unwrap();
    session.run_for(0.5);
    session
        .server()
        .run_extra_script(
            r#"
            local player = game:GetService("Players"):GetPlayers()[1]
            for name, owner in {Theirs = player, Ours = false} do
                local model = Instance.new("Model")
                model.Name = name
                local function part(partName)
                    local p = Instance.new("Part")
                    p.Name, p.Position = partName, Vector3.new(name == "Ours" and 30 or -30, 20, 0)
                    p.Parent = model
                    return p
                end
                local root, torso = part("HumanoidRootPart"), part("Torso")
                local joint = Instance.new("Motor6D")
                joint.Name, joint.Part0, joint.Part1 = "RootJoint", root, torso
                joint.Parent = root
                Instance.new("Humanoid").Parent = model
                model.Parent = workspace
                root:SetNetworkOwner(owner or nil)
            end
            "#,
        )
        .unwrap();
    session.run_for(0.5);
    session
        .server()
        .run_extra_script(
            r#"
            workspace.Theirs.Humanoid.Health = 0
            workspace.Ours.Humanoid.Health = 0
            "#,
        )
        .unwrap();
    session.run_for(0.5);
    let count = r#"
        for _, name in {"Theirs", "Ours"} do
            print(name, workspace[name].HumanoidRootPart:FindFirstChild("RootJoint") ~= nil)
        end
    "#;
    session.server().run_extra_script(count).unwrap();
    assert_eq!(lines(session.server()), ["Theirs true", "Ours false"]);
    let client = session.client(index).unwrap();
    client.run_extra_script(count).unwrap();
    assert_eq!(lines(client), ["Theirs false", "Ours false"]);
}

#[test]
fn a_tool_handle_nothing_joins_falls_out_of_the_world_from_a_players_character() {
    let server = Server::new(&Options::default()).unwrap();
    let mut session = Session::new(server, Options::default());
    session.join("Holder", 10).unwrap();
    session.run_for(0.5);
    session
        .server()
        .run_extra_script(
            r#"
            local player = game:GetService("Players"):GetPlayers()[1]
            local character = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name, root.Anchored, root.Parent = "HumanoidRootPart", true, character
            Instance.new("Humanoid").Parent = character
            character.Parent = workspace
            player.Character = character
            local tool = Instance.new("Tool")
            local handle = Instance.new("Part")
            handle.Name, handle.Parent = "Handle", tool
            handle.Position = Vector3.new(0, workspace.FallenPartsDestroyHeight + 5, 50)
            tool.Parent = character
            "#,
        )
        .unwrap();
    session.run_for(1.0);
    session
        .server()
        .run_extra_script(
            r#"print(game:GetService("Players"):GetPlayers()[1].Character:FindFirstChildOfClass("Tool"))"#,
        )
        .unwrap();
    assert_eq!(lines(session.server()), ["nil"]);
}
