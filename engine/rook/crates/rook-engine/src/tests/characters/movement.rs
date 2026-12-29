//! The Humanoid controller against Studio's recordings
//! (docs/behavior/characters/movement.md): characters are driven by a
//! LocalScript on the client that simulates them, standing on a
//! baseplate whose top is at 0.

use crate::tests::*;

/// A baseplate, then `setup`'s parts (a server Script's source).
const FLOOR: &str = r#"local b = Instance.new("Part")
    b.Anchored = true
    b.Size = Vector3.new(400, 2, 400)
    b.Position = Vector3.new(0, -1, 0)
    b.Parent = workspace
    "#;

/// What the client printed while `local` (a LocalScript body, run once
/// the character `c`, its Humanoid `h` and root `r` have settled at
/// `start`) ran for `seconds`.
fn drive(setup: &str, start: &str, local: &str, seconds: f64) -> Vec<String> {
    drive_at(setup, start, local, seconds, None)
}

/// [`drive`], with the client stepped `client_hz` times a second, as a
/// window drawing at that rate steps it, and the server at 60.
fn drive_at(
    setup: &str,
    start: &str,
    local: &str,
    seconds: f64,
    client_hz: Option<f64>,
) -> Vec<String> {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    let source = format!(
        r#"local RunService = game:GetService("RunService")
        local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local r = c:WaitForChild("HumanoidRootPart")
        task.wait(0.2)
        c:PivotTo({start})
        task.wait(0.5)
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        {local}"#
    );
    add_local_script(&server, "Drive", &source);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    match client_hz {
        None => session.run_for(seconds + 1.0),
        Some(hz) => {
            let (mut server, mut client) = (0.0, 0.0);
            while client < seconds + 1.0 {
                client += 1.0 / hz;
                while server < client {
                    server += 1.0 / 60.0;
                    session.step_server();
                }
                session.step_clients_by(1.0 / hz);
            }
        }
    }
    let client = session.client(0).unwrap();
    lines(client)
}

/// The numbers in the client's line starting with `label`.
fn numbers(out: &[String], label: &str) -> Vec<f32> {
    let line = out
        .iter()
        .find(|l| l.starts_with(label))
        .unwrap_or_else(|| panic!("no {label} line in {out:?}"));
    line.split_whitespace()
        .filter_map(|w| w.parse().ok())
        .collect()
}

fn near(got: f32, want: f32, within: f32) -> bool {
    (got - want).abs() <= within
}

#[test]
fn walking_reaches_walk_speed() {
    let local = r#"frames(1)
        local z0 = r.Position.Z
        h:Move(Vector3.new(0, 0, -1))
        frames(30)
        print(("walk %.3f %.3f %.3f"):format(z0 - r.Position.Z, -r.AssemblyLinearVelocity.Z, r.Position.Y))
        h:Move(Vector3.zero)
        frames(3)
        print(("stop %.3f"):format(r.AssemblyLinearVelocity.Magnitude))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    let walk = numbers(&out, "walk");
    assert!(near(walk[0], 7.86, 0.05), "{out:?}");
    assert!(near(walk[1], 16.0, 0.01), "{out:?}");
    assert!(near(walk[2], 3.192, 0.02), "{out:?}");
    assert!(numbers(&out, "stop")[0] < 0.01, "{out:?}");
}

/// The server takes the pose of a character its client simulates without
/// sending it back: a client walking in circles gets no CFrame of its own
/// root from the server. The server's physics took each move up again,
/// rounded a little differently while the character turned, and that
/// second write went back a frame stale, snapping the walk back.
#[test]
fn a_walking_character_isnt_sent_back_its_own_pose() {
    let local = r#"local changed = 0
        r:GetPropertyChangedSignal("CFrame"):Connect(function() changed += 1 end)
        local a = 0
        game:GetService("RunService"):BindToRenderStep("walk", 100, function(dt)
            a += dt * 2
            h:Move(Vector3.new(math.sin(a), 0, -math.cos(a)))
        end)
        frames(90)
        print("changed", changed)"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 2.0);
    assert_eq!(numbers(&out, "changed"), [0.0], "{out:?}");
}

/// Measured: a jump of JumpHeight 7.2 rises 7.52 (Studio's stepping),
/// through Jumping, Freefall and Landed, and clears Jump.
#[test]
fn jumping_reaches_its_height() {
    let local = r#"h.UseJumpPower = false
        h.JumpHeight = 7.2
        local y0, top, states = r.Position.Y, r.Position.Y, {}
        h.StateChanged:Connect(function(_, n) table.insert(states, n.Name) end)
        h.FreeFalling:Connect(function(on) table.insert(states, "falling=" .. tostring(on)) end)
        h.Jump = true
        for _ = 1, 50 do RunService.Heartbeat:Wait(); top = math.max(top, r.Position.Y) end
        print(("jump %.3f %s %s"):format(top - y0, tostring(h.Jump), table.concat(states, ",")))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    let rise = numbers(&out, "jump")[0];
    assert!(near(rise, 7.52, 0.1), "{out:?}");
    assert!(
        out.iter()
            .any(|l| l.ends_with("false Jumping,falling=true,Freefall,falling=false,falling=true,Landed,falling=false,Running")),
        "{out:?}"
    );
}

#[test]
fn a_jump_written_in_the_air_is_gone_on_landing() {
    let setup = r#"local RunService = game:GetService("RunService")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(10, 3, 0)
        local model = Instance.new("Model")
        root.Parent = model
        local h = Instance.new("Humanoid")
        h.RequiresNeck, h.HipHeight = false, 2
        h.Parent, model.PrimaryPart = model, root
        model.Parent = workspace
        root:SetNetworkOwner(nil)
        task.wait(1)
        local jumps = 0
        h.StateChanged:Connect(function(_, new)
            if new == Enum.HumanoidStateType.Jumping then jumps += 1 end
        end)
        h.Jump = true
        for _ = 1, 12 do RunService.Heartbeat:Wait() end
        h.Jump = true
        task.wait(2)
        print("in the air", jumps)
        h.Jump = true
        task.wait(2)
        print("on the floor", jumps)"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Jumps",
        &format!("{FLOOR}\n{setup}"),
    );
    server.start();
    server.run_for(6.0);
    assert_eq!(lines(&server), ["in the air 1", "on the floor 2"]);
}

#[test]
fn a_swimmers_jump_written_between_stepped_and_the_physics_step_is_lost() {
    let setup = r#"local RunService = game:GetService("RunService")
        workspace.Terrain:FillBlock(CFrame.new(110, 8, 0), Vector3.new(64, 16, 40), Enum.Material.Water)
        for i, phase in { "Stepped", "PreSimulation", "BindToSimulation", "PostSimulation", "PreAnimation" } do
            local model = Instance.new("Model")
            local root, torso = Instance.new("Part"), Instance.new("Part")
            root.Name, torso.Name = "HumanoidRootPart", "Torso"
            for _, p in { root, torso } do
                p.Size, p.Position, p.Parent = Vector3.new(2, 2, 1), Vector3.new(90 + i * 8, 13, 0), model
            end
            local joint = Instance.new("Motor6D")
            joint.Part0, joint.Part1, joint.Parent = root, torso, root
            local h = Instance.new("Humanoid")
            h.RequiresNeck = false
            h.Parent, model.PrimaryPart = model, root
            model.Parent = workspace
            root:SetNetworkOwner(nil)
            task.spawn(function()
                task.wait(2)
                local jumps = 0
                h.StateChanged:Connect(function(_, new)
                    if new == Enum.HumanoidStateType.Jumping then jumps += 1 end
                end)
                local state
                local function write()
                    state = h:GetState().Name
                    h.Jump = true
                end
                if phase == "BindToSimulation" then
                    local bound
                    bound = RunService:BindToSimulation(function()
                        bound:Disconnect()
                        write()
                    end)
                else
                    RunService[phase]:Wait()
                    write()
                end
                task.wait(1.5)
                print(phase, state, jumps, h.Jump)
            end)
        end"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Jumps", setup);
    server.start();
    server.run_for(5.0);
    let mut out = lines(&server);
    out.sort();
    assert_eq!(
        out,
        [
            "BindToSimulation Swimming 0 false",
            "PostSimulation Swimming 1 false",
            "PreAnimation Swimming 1 false",
            "PreSimulation Swimming 0 false",
            "Stepped Swimming 0 false",
        ]
    );
}

#[test]
fn a_humanoid_the_server_simulates_jumps_as_studio_measured() {
    let setup = r#"local RunService = game:GetService("RunService")
        local function jump(x, power, value, disabled)
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name = "HumanoidRootPart"
            root.Size = Vector3.new(2, 2, 1)
            root.Position = Vector3.new(x, 3, 0)
            root.Parent = model
            local h = Instance.new("Humanoid")
            h.RequiresNeck = false
            h.HipHeight = 2
            h.UseJumpPower = power
            h[if power then "JumpPower" else "JumpHeight"] = value
            h.Parent = model
            model.PrimaryPart = root
            model.Parent = workspace
            task.wait(1)
            local y0, top = root.Position.Y, root.Position.Y
            local states = {}
            h:SetStateEnabled(Enum.HumanoidStateType.Jumping, not disabled)
            h.StateChanged:Connect(function(_, new) table.insert(states, new.Name) end)
            h.Jump = true
            for _ = 1, 60 do RunService.Heartbeat:Wait(); top = math.max(top, root.Position.Y) end
            print(("rise %.3f"):format(top - y0))
            print(x .. " " .. states[1])
        end
        jump(10, false, 7.2)
        jump(20, true, 50)
        jump(30, false, 7.2, true)"#;
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Jumps",
        &format!("{FLOOR}\n{setup}"),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(7.0);
    let out = lines(session.server());
    assert!(out.iter().any(|l| l == "10 Jumping"), "{out:?}");
    assert!(out.iter().any(|l| l == "30 Freefall"), "{out:?}");
    let rises: Vec<f32> = out
        .iter()
        .filter_map(|l| l.strip_prefix("rise ")?.parse().ok())
        .collect();
    assert!(
        rises.len() == 3
            && near(rises[0], 7.307, 0.02)
            && near(rises[1], 7.269, 0.02)
            && near(rises[2], 7.307, 0.02),
        "{out:?}"
    );
}

#[test]
fn a_jump_refused_by_a_server_pinned_humanoid_is_kept_by_an_npc_and_dropped_by_a_character() {
    let setup = r#"local RunService = game:GetService("RunService")
        local player = game.Players.PlayerAdded:Wait()
        local character = player.Character or player.CharacterAdded:Wait()
        local function test(who, model)
            local root = model:WaitForChild("HumanoidRootPart")
            local h = model:WaitForChild("Humanoid")
            root:SetNetworkOwner(nil)
            task.wait(1)
            local first = "none"
            h.StateChanged:Connect(function(_, new)
                if first == "none" then first = new.Name end
            end)
            for _, enabled in { false, true } do
                h:SetStateEnabled(Enum.HumanoidStateType.Jumping, enabled)
                if not enabled then h.Jump = true end
                for _ = 1, 30 do RunService.Heartbeat:Wait() end
                print(who, enabled, first, h.Jump)
            end
        end
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(30, 3, 0)
        root.Parent = model
        local h = Instance.new("Humanoid")
        h.RequiresNeck, h.HipHeight = false, 2
        h.Parent, model.PrimaryPart = model, root
        model.Parent = workspace
        test("npc", model)
        test("character", character)"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Jumps",
        &format!("{FLOOR}\n{setup}"),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(8.0);
    assert_eq!(
        lines(session.server()),
        [
            "npc false none true",
            "npc true Jumping false",
            "character false none false",
            "character true none false",
        ]
    );
}

#[test]
fn getting_up_takes_one_frame_upright_and_three_from_lying() {
    let local = r#"local frame, up, took = 0, nil, {}
        game:GetService("RunService").Heartbeat:Connect(function() frame += 1 end)
        h.StateChanged:Connect(function(old, new)
            if new == Enum.HumanoidStateType.GettingUp then up = frame end
            if old == Enum.HumanoidStateType.GettingUp then table.insert(took, frame - up) end
            if #took == 3 then print("up", took[1], took[2], took[3]) end
        end)
        h:ChangeState(Enum.HumanoidStateType.Ragdoll)
        task.wait(1)
        r.CFrame *= CFrame.Angles(math.pi / 2, 0, 0)
        h:ChangeState(Enum.HumanoidStateType.Ragdoll)
        task.wait(1)
        h:ChangeState(Enum.HumanoidStateType.FallingDown)"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 6.5);
    assert_eq!(numbers(&out, "up"), [1.0, 3.0, 1.0], "{out:?}");
}

#[test]
fn humanoid_events_reach_scripts_after_heartbeat() {
    let local = r#"local phase = "none"
        RunService.PreSimulation:Connect(function() phase = "PreSimulation" end)
        RunService.Heartbeat:Connect(function() phase = "Heartbeat" end)
        h.StateChanged:Connect(function(_, new) print("state", new.Name, phase) end)
        h.FreeFalling:Connect(function(on) print("falling", on, phase) end)
        r.CFrame += Vector3.new(0, 15, 0)"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    let events: Vec<&String> = out
        .iter()
        .filter(|l| l.starts_with("state") || l.starts_with("falling"))
        .collect();
    assert!(
        events.len() >= 4 && events.iter().all(|l| l.ends_with(" Heartbeat")),
        "{out:?}"
    );
}

#[test]
fn humanoid_events_come_in_studios_order() {
    let local = r#"local seen = {}
        h.StateChanged:Connect(function(a, b) table.insert(seen, a.Name .. ">" .. b.Name) end)
        h.Running:Connect(function(speed) table.insert(seen, "Running:" .. math.round(speed)) end)
        h.Jumping:Connect(function(on) table.insert(seen, "Jumping:" .. tostring(on)) end)
        h.FreeFalling:Connect(function(on) table.insert(seen, "FreeFalling:" .. tostring(on)) end)
        h:ChangeState(Enum.HumanoidStateType.Jumping)
        task.wait(1.5)
        print(table.concat(seen, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 2.0);
    let expected = "Running:0 Jumping:true Running>Jumping \
        Jumping:false FreeFalling:true Jumping>Freefall \
        FreeFalling:false FreeFalling:true Freefall>Landed \
        FreeFalling:false Running:0 Landed>Running";
    assert!(out.iter().any(|l| l == expected), "{out:?}");
}

#[test]
fn a_move_to_a_point_already_reached_never_sets_off() {
    let local = r#"local ran = false
        h.Running:Connect(function(speed) if speed > 0 then ran = true end end)
        h.MoveToFinished:Connect(function(reached) print("finished", reached) end)
        h:MoveTo(r.Position)
        c:PivotTo(CFrame.new(20, 3, 0))
        task.wait(0.5)
        print("stayed", math.abs(r.Position.X - 20) < 0.05)
        for _, wait in { function() task.wait() end, function() RunService.PreSimulation:Wait() end } do
            for _, away in { 0.1, 0.95 } do
                wait()
                local from = r.Position
                h:MoveTo(from + Vector3.new(0, 0, -away))
                task.wait(0.5)
                print("still", (r.Position - from).Magnitude < 0.05, ran)
            end
        end"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 3.0);
    let said: Vec<&String> = out
        .iter()
        .filter(|l| l.starts_with("finished") || l.starts_with("st"))
        .collect();
    let expected = ["finished true", "still true false"].repeat(4);
    assert_eq!(
        said,
        [&["finished true", "stayed true"][..], &expected].concat()
    );
}

#[test]
fn a_walker_that_stops_fires_running_zero() {
    let local = r#"local last, direction = -1, Vector3.zero
        h.Running:Connect(function(speed) last = speed end)
        RunService:BindToRenderStep("Walk", Enum.RenderPriority.Input.Value + 10, function()
            h:Move(direction)
        end)
        for _, walk in { 16, 10, 8, 4, 2, 1, 0.5 } do
            h.WalkSpeed, direction = walk, Vector3.xAxis
            task.wait(1)
            direction = Vector3.zero
            task.wait(1.5)
            print("rest", walk, last)
        end"#;
    let out = drive("", "CFrame.new(-50, 3, 0)", local, 18.0);
    let rest: Vec<&String> = out.iter().filter(|l| l.starts_with("rest")).collect();
    let expected = ["16", "10", "8", "4", "2", "1", "0.5"].map(|w| format!("rest {w} 0"));
    assert_eq!(rest, expected.iter().collect::<Vec<_>>());
}

#[test]
fn standing_up_from_seated_reads_the_floor_again() {
    let local = r#"h.StateChanged:Connect(function(old)
            if old == Enum.HumanoidStateType.Seated then print("floor " .. h.FloorMaterial.Name) end
        end)
        h:ChangeState(Enum.HumanoidStateType.Seated)
        task.wait(0.5)"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(out.iter().any(|l| l == "floor Plastic"), "{out:?}");
}

#[test]
fn the_physics_state_tells_of_it_through_ragdoll() {
    let local = r#"local seen = {}
        h.Ragdoll:Connect(function(on) table.insert(seen, tostring(on)) end)
        h:ChangeState(Enum.HumanoidStateType.Physics)
        task.wait(0.2)
        h:ChangeState(Enum.HumanoidStateType.GettingUp)
        task.wait(0.2)
        print("ragdoll " .. table.concat(seen, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(out.iter().any(|l| l == "ragdoll true false"), "{out:?}");
}

#[test]
fn a_state_change_reaches_scripts_at_the_end_of_the_frame_that_asked() {
    let local = r#"local frame, seen, at, last, early = 0, nil, nil, nil, {}
        RunService.PreSimulation:Connect(function() frame += 1 end)
        RunService.Heartbeat:Connect(function() last = h:GetState() end)
        h.StateChanged:Connect(function(old, new)
            if last ~= old then table.insert(early, new.Name) end
            if not seen then seen, at = new.Name, frame end
        end)
        task.wait(0.5)
        for _, name in { "Jumping", "Ragdoll", "PlatformStanding", "Seated", "GettingUp", "Freefall", "Climbing", "Swimming" } do
            RunService.Heartbeat:Wait()
            seen = nil
            local asked = frame
            h:ChangeState(Enum.HumanoidStateType[name])
            local now = h:GetState().Name
            RunService.Heartbeat:Wait()
            print("asked", name, now, seen, at - asked)
            task.wait(1.5)
        end
        r.CFrame += Vector3.new(0, 4, 0)
        task.wait(1)
        print("early", table.concat(early, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 16.0);
    for name in [
        "Jumping",
        "Ragdoll",
        "PlatformStanding",
        "Seated",
        "GettingUp",
        "Freefall",
        "Climbing",
        "Swimming",
    ] {
        let expected = format!("asked {name} Running {name} 0");
        assert!(out.contains(&expected), "{expected}: {out:?}");
    }
    assert!(out.iter().any(|l| l == "early "), "{out:?}");
}

#[test]
fn a_new_humanoid_and_a_seat_exit_report_in_the_frame_studio_does() {
    let source = r#"local RunService = game:GetService("RunService")
        workspace.Terrain:FillBlock(CFrame.new(300, 0, 0), Vector3.new(24, 24, 24), Enum.Material.Water)
        local function rig(x, y, z)
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name, root.Size, root.Position = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(x, y, z or 0)
            root.Parent = model
            local humanoid = Instance.new("Humanoid")
            humanoid.RequiresNeck = false
            humanoid.Parent = model
            model.Parent = workspace
            return model, humanoid
        end
        task.wait(0.5)
        for _, case in { { "water", 300 }, { "air", 500 } } do
            local name, x = case[1], case[2]
            local frame = 0
            local tick = RunService.Heartbeat:Connect(function() frame += 1 end)
            local model, humanoid = rig(x, 0)
            humanoid.StateChanged:Connect(function(_, new) print("spawned", name, new.Name, frame) end)
            task.wait(0.3)
            tick:Disconnect()
            model:Destroy()
        end
        local ground = Instance.new("Part")
        ground.Anchored, ground.Size, ground.Position = true, Vector3.new(40, 1, 40), Vector3.new(900, -0.5, 0)
        ground.Parent = workspace
        local model, humanoid = rig(900, 1.5)
        task.wait(0.5)
        humanoid.StateChanged:Connect(function(old, new) print("back", old.Name, new.Name) end)
        model.Parent = nil
        model.Parent = workspace
        task.wait(0.3)
        model:Destroy()
        ground:Destroy()
        for _, anchored in { true, false } do
            local function seat(x)
                local s = Instance.new("Seat")
                s.Anchored, s.Position = anchored, Vector3.new(x, 1, 30)
                s.Parent = workspace
                return s
            end
            local floor = Instance.new("Part")
            floor.Anchored, floor.Size, floor.Position = true, Vector3.new(40, 1, 40), Vector3.new(705, -0.5, 30)
            floor.Parent = workspace
            local model, humanoid = rig(700, 1.5, 30)
            local first, second = seat(700), seat(710)
            task.wait(0.2)
            first:Sit(humanoid)
            task.wait(0.2)
            humanoid.Sit = false
            task.wait()
            local left = first.Occupant == nil
            second:Sit(humanoid)
            task.wait(0.2)
            print("reseat", anchored, left, second.Occupant == humanoid)
            model:Destroy()
            first:Destroy()
            second:Destroy()
            floor:Destroy()
        end"#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(3.5);
    let mut said = lines(&s);
    said.retain(|l| !l.starts_with("Sit :"));
    assert_eq!(
        said,
        [
            "spawned water Swimming 1",
            "spawned air Running 1",
            "spawned air Freefall 8",
            "back RunningNoPhysics Running",
            "reseat true true true",
            "reseat false true true",
        ]
    );
}

#[test]
fn an_anchored_death_is_told_before_a_heartbeat_waiter_of_the_next_frame_resumes() {
    let source = r#"
        local RunService = game:GetService("RunService")
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Anchored, root.Position, root.Parent = "HumanoidRootPart", true, Vector3.new(0, 600, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck = false
        humanoid.Parent = model
        humanoid.Died:Connect(function() print("died") end)
        humanoid.StateChanged:Connect(function(a, b) print("state", a.Name, b.Name) end)
        model.Parent = workspace
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        humanoid.Health = 0
        RunService.Heartbeat:Wait()
        print("after", humanoid:GetState().Name)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(1.0);
    assert_eq!(
        lines(&s),
        [
            "state Running FallingDown",
            "died",
            "state FallingDown Dead",
            "after Dead"
        ]
    );
}

#[test]
fn an_early_death_ends_as_studio_does() {
    let source = r#"
        local RunService = game:GetService("RunService")
        local function npc()
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(0, 600, 0), model
            local humanoid = Instance.new("Humanoid")
            humanoid.RequiresNeck = false
            humanoid.Parent = model
            model.Parent = workspace
            return humanoid
        end
        local asked = npc()
        asked:ChangeState(Enum.HumanoidStateType.Dead)
        for _ = 1, 3 do RunService.Heartbeat:Wait() end
        print("asked", asked.Health, asked:GetState().Name)
        RunService.Stepped:Wait()
        asked.Health = 1
        RunService.Heartbeat:Wait()
        print("healed", asked.Health)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(1.0);
    assert_eq!(lines(&s), ["asked 0 Dead", "healed 0"]);
}

#[test]
fn a_standing_root_rests_at_exactly_standing_height() {
    let source = r#"
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(16, 1, 16), Vector3.new(0, 499.5, 0), workspace
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 504, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck, humanoid.HipHeight, humanoid.Parent = false, 2, model
        model.Parent = workspace
        task.wait(3)
        print(root.Position.Y)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(4.0);
    assert_eq!(lines(&s), ["503"]);
}

#[test]
fn a_walking_humanoid_turns_off_a_wall_corner_it_clips() {
    let source = r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position, part.Parent = true, size, position, workspace
        end
        block(Vector3.new(32, 1, 64), Vector3.new(0, -0.5, 0))
        block(Vector3.new(3, 8, 8), Vector3.new(2.5, 4, -12))
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(4.5, 3, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck, humanoid.HipHeight, humanoid.Parent = false, 2, model
        model.Parent = workspace
        task.wait(1)
        humanoid:MoveTo(Vector3.new(4.5, 0, -14))
        task.wait(2)
        print(root.Position.Z < -9)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(4.0);
    assert_eq!(lines(&s), ["true"]);
}

#[test]
fn a_ragdoll_lasts_one_frame() {
    let source = r#"
        local RunService = game:GetService("RunService")
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(16, 1, 16), Vector3.new(0, -0.5, 0), workspace
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck, humanoid.HipHeight, humanoid.Parent = false, 2, model
        model.Parent = workspace
        task.wait(1)
        local frame, seen = 0, {}
        RunService.PreSimulation:Connect(function() frame += 1 end)
        humanoid.StateChanged:Connect(function(_, new) table.insert(seen, new.Name .. frame) end)
        RunService.Heartbeat:Wait()
        frame = 0
        humanoid:ChangeState(Enum.HumanoidStateType.Ragdoll)
        task.wait(0.2)
        print(seen[1], seen[2])
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(2.0);
    assert_eq!(lines(&s), ["Ragdoll0 GettingUp1"]);
}

#[test]
fn a_jump_off_a_seat_goes_through_jumping() {
    let source = r#"
        local seat = Instance.new("Seat")
        seat.Anchored, seat.Position, seat.Parent = true, Vector3.new(0, 1, 0), workspace
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck = false
        humanoid.Parent = model
        model.Parent = workspace
        task.wait(0.4)
        local seen = {}
        humanoid.StateChanged:Connect(function(_, new) table.insert(seen, new.Name) end)
        humanoid.Jump = true
        task.wait(0.1)
        print(seen[1], seen[2], seat.Occupant)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(1.0);
    assert_eq!(lines(&s), ["Jumping Freefall nil"]);
}

#[test]
fn a_jump_the_controls_overwrite_in_the_render_step_never_happens() {
    let local = r#"local jumped = 0
        h.Jumping:Connect(function(on) if on then jumped += 1 end end)
        task.wait(0.5)
        local held = false
        RunService:BindToRenderStep("controls", Enum.RenderPriority.Input.Value, function() h.Jump = held end)
        RunService.Heartbeat:Wait()
        h.Jump = true
        task.wait(1)
        print("overwritten", jumped)
        RunService.RenderStepped:Wait()
        h.Jump = true
        task.wait(1)
        print("after them", jumped)"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 3.5);
    assert!(out.iter().any(|l| l == "overwritten 0"), "{out:?}");
    assert!(out.iter().any(|l| l == "after them 1"), "{out:?}");
}

#[test]
fn swimming_out_of_water_gets_up_first_and_dying_is_told_before_the_change() {
    let local = r#"local seen = {}
        task.wait(0.5)
        h.StateChanged:Connect(function(_, new) table.insert(seen, new.Name) end)
        h:ChangeState(Enum.HumanoidStateType.Swimming)
        task.wait(0.5)
        h.Died:Connect(function() table.insert(seen, "Died " .. h.Health) end)
        h:ChangeState(Enum.HumanoidStateType.Dead)
        task.wait(0.5)
        print(table.concat(seen, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 2.0);
    let expected = "Swimming GettingUp Running Died 0 Dead";
    assert!(out.iter().any(|l| l == expected), "{out:?}");
}

#[test]
fn a_jump_starts_in_the_frame_that_asked_for_it() {
    let local = r#"local frame, asked = 0, nil
        RunService.PreSimulation:Connect(function() frame += 1 end)
        h.Jumping:Connect(function(on)
            if on then print("jumping", frame - asked, math.round(r.AssemblyLinearVelocity.Y)) end
        end)
        task.wait()
        asked = frame
        h.Jump = true"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(out.iter().any(|l| l == "jumping 0 0"), "{out:?}");
}

/// A client drawn at 144 Hz walks at WalkSpeed and jumps as high as at
/// 60 (Inference: Roblox simulates in 240 Hz steps whatever the frame
/// rate; Studio's playtest client ran at 60, so only that is measured).
#[test]
fn walking_and_jumping_keep_pace_at_any_frame_rate() {
    let local = r#"local z0, t0 = r.Position.Z, time()
        h:Move(Vector3.new(0, 0, -1))
        task.wait(0.5)
        print(("walk %.3f %.3f"):format((z0 - r.Position.Z) / (time() - t0), -r.AssemblyLinearVelocity.Z))
        h:Move(Vector3.zero)
        task.wait(0.3)
        h.UseJumpPower = false
        h.JumpHeight = 7.2
        local y0, top = r.Position.Y, r.Position.Y
        h.Jump = true
        local t1 = time()
        while time() - t1 < 0.8 do RunService.Heartbeat:Wait(); top = math.max(top, r.Position.Y) end
        print(("jump %.3f"):format(top - y0))"#;
    let out = drive_at("", "CFrame.new(0, 3, 0)", local, 2.5, Some(144.0));
    let walk = numbers(&out, "walk");
    assert!(near(walk[0], 16.0, 0.4), "{out:?}");
    assert!(near(walk[1], 16.0, 0.01), "{out:?}");
    assert!(near(numbers(&out, "jump")[0], 7.52, 0.3), "{out:?}");
}

/// Measured: walking off a ledge stays Running for 0.1 s with no floor,
/// then falls.
#[test]
fn walking_off_a_ledge_waits_before_freefall() {
    let setup = r#"local l = Instance.new("Part")
        l.Anchored = true
        l.Size = Vector3.new(10, 10, 10)
        l.Position = Vector3.new(0, 5, 0)
        l.Parent = workspace"#;
    let local = r#"local left, fell
        h:Move(Vector3.new(1, 0, 0))
        for _ = 1, 60 do
            RunService.Heartbeat:Wait()
            if not left and h.FloorMaterial == Enum.Material.Air then left = time() end
            if not fell and h:GetState() == Enum.HumanoidStateType.Freefall then fell = time() end
        end
        print(("ledge %.3f"):format(fell - left))"#;
    let out = drive(setup, "CFrame.new(0, 13, 0)", local, 1.5);
    let wait = numbers(&out, "ledge")[0];
    assert!(near(wait, 0.1, 0.02), "{out:?}");
}

/// A root a script moves down into open air falls from where it was put:
/// the floor it stood on, now above it, doesn't push it up.
#[test]
fn a_root_moved_below_its_floor_falls() {
    let setup = r#"local l = Instance.new("Part")
        l.Anchored = true
        l.Size = Vector3.new(10, 2, 10)
        l.Position = Vector3.new(0, 59, 0)
        l.Parent = workspace"#;
    let local = r#"r.CFrame -= Vector3.new(0, 40, 0)
        local from, rise = r.Position.Y, -math.huge
        for _ = 1, 15 do
            RunService.Heartbeat:Wait()
            rise = math.max(rise, r.AssemblyLinearVelocity.Y)
        end
        print(("moved %.2f %.2f"):format(rise, r.Position.Y - from))"#;
    let out = drive(setup, "CFrame.new(0, 63, 0)", local, 1.5);
    let moved = numbers(&out, "moved");
    let (rise, fell) = (moved[0], moved[1]);
    assert!(rise <= 0.0 && fell < -3.0, "{out:?}");
}

#[test]
fn low_steps_are_walked_up_and_tall_ones_block() {
    let setup = r#"for i, hgt in {1.5, 2.5} do
            local s = Instance.new("Part")
            s.Anchored = true
            s.Size = Vector3.new(6, hgt, 6)
            s.Position = Vector3.new(i * 20, hgt / 2, -8)
            s.Parent = workspace
        end"#;
    for (x, want_y, blocked) in [(20.0, 4.692, false), (40.0, 3.192, true)] {
        let local = r#"h:Move(Vector3.new(0, 0, -1))
            local top = 0
            for _ = 1, 40 do RunService.Heartbeat:Wait(); top = math.max(top, r.Position.Y) end
            print(("step %.3f %.3f"):format(top, r.Position.Z))"#;
        let out = drive(setup, &format!("CFrame.new({x}, 3, 0)"), local, 1.5);
        let step = numbers(&out, "step");
        assert!(near(step[0], want_y, 0.1), "{out:?}");
        assert_eq!(step[1] > -5.0, blocked, "{out:?}");
    }
}

/// Measured: up a 30° slope at WalkSpeed along it, 13.9 across.
#[test]
fn slopes_are_walked_along() {
    let setup = r#"local w = Instance.new("WedgePart")
        w.Anchored = true
        w.Size = Vector3.new(6, 20 * math.tan(math.rad(30)), 20)
        w.CFrame = CFrame.new(0, w.Size.Y / 2, -15) * CFrame.Angles(0, math.pi, 0)
        w.Parent = workspace"#;
    let local = r#"h:Move(Vector3.new(0, 0, -1))
        frames(45)
        local v = r.AssemblyLinearVelocity
        print(("slope %.3f %.3f"):format(-v.Z, v.Y))"#;
    let out = drive(setup, "CFrame.new(0, 3, 0)", local, 1.5);
    let v = numbers(&out, "slope");
    assert!(near(v[0], 13.86, 0.2), "{out:?}");
    assert!(near(v[1], 8.0, 0.3), "{out:?}");
}

/// Measured: a conveyor (an anchored part with a velocity) carries a
/// standing character at its speed.
#[test]
fn conveyors_carry_characters() {
    let setup = r#"local c = Instance.new("Part")
        c.Anchored = true
        c.Size = Vector3.new(40, 1, 10)
        c.Position = Vector3.new(0, 0.5, 0)
        c.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        c.Parent = workspace"#;
    let local = r#"frames(20)
        print(("carried %.3f"):format(r.AssemblyLinearVelocity.X))"#;
    let out = drive(setup, "CFrame.new(-10, 4, 0)", local, 1.0);
    assert!(near(numbers(&out, "carried")[0], 10.0, 0.05), "{out:?}");
}

/// Measured: a truss is climbed at 0.7 × WalkSpeed, and holds when the
/// input stops.
#[test]
fn trusses_are_climbed() {
    let setup = r#"local t = Instance.new("TrussPart")
        t.Anchored = true
        t.Size = Vector3.new(2, 20, 2)
        t.Position = Vector3.new(0, 10, -6)
        t.Parent = workspace"#;
    let local = r#"h:Move(Vector3.new(0, 0, -1))
        frames(40)
        print(("climb %.3f %s"):format(r.AssemblyLinearVelocity.Y, h:GetState().Name))
        h:Move(Vector3.zero)
        frames(10)
        local y = r.Position.Y
        frames(10)
        print(("hold %.3f"):format(r.Position.Y - y))"#;
    let out = drive(setup, "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(out.iter().any(|l| l.ends_with("Climbing")), "{out:?}");
    assert!(near(numbers(&out, "climb")[0], 11.2, 0.1), "{out:?}");
    assert!(near(numbers(&out, "hold")[0], 0.0, 0.01), "{out:?}");
    let idle = r#"frames(10)
        print("idle " .. h:GetState().Name)"#;
    for (start, state) in [
        ("CFrame.new(0, 3, -4.4)", "idle Climbing"),
        (
            "CFrame.new(0, 3, -4.4) * CFrame.Angles(0, math.pi, 0)",
            "idle Running",
        ),
    ] {
        let out = drive(setup, start, idle, 1.0);
        assert!(out.iter().any(|l| l == state), "{start}: {out:?}");
    }
}

/// Measured: rungs on a board are climbed when their faces stand 0.30
/// studs in front of it (a large place's ladder: 0.3 tall, 1.44 apart,
/// 0.295 in front), and not at 0.25, where Studio sees a wall.
#[test]
fn rungs_on_a_board_are_a_ladder() {
    let ladder = |depth: f32| {
        format!(
            r#"for i = 0, 12 do
                local r = Instance.new("Part")
                r.Anchored = true
                r.Size = Vector3.new(4.05, 0.3, 0.1)
                r.Position = Vector3.new(0, 0.7 + i * 1.4355, -6)
                r.Parent = workspace
            end
            local b = Instance.new("Part")
            b.Anchored = true
            b.Size = Vector3.new(2.45, 20, 0.45)
            b.Position = Vector3.new(0, 10, -5.95 - {depth} - 0.225)
            b.Parent = workspace"#
        )
    };
    let local = r#"h:Move(Vector3.new(0, 0, -1))
        frames(60)
        print(("climb %.3f %s"):format(r.Position.Y, h:GetState().Name))"#;
    let climbed = drive(&ladder(0.3), "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(
        climbed.iter().any(|l| l.ends_with("Climbing")),
        "{climbed:?}"
    );
    assert!(numbers(&climbed, "climb")[0] > 6.0, "{climbed:?}");
    let wall = drive(&ladder(0.25), "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(wall.iter().any(|l| l.ends_with("Running")), "{wall:?}");
}

/// Measured: in terrain water a character swims, floating with its root
/// about half a stud under the surface.
#[test]
fn water_is_swum() {
    let setup = r#"workspace.Terrain:FillBlock(CFrame.new(0, 5, 0), Vector3.new(40, 10, 40), Enum.Material.Water)"#;
    let local = r#"frames(120)
        print(("swim %.3f %s"):format(r.Position.Y, h:GetState().Name))"#;
    let out = drive(setup, "CFrame.new(0, 5, 0)", local, 2.5);
    assert!(out.iter().any(|l| l.ends_with("Swimming")), "{out:?}");
    assert!(near(numbers(&out, "swim")[0], 9.55, 0.3), "{out:?}");
}

/// Measured: MoveTo stops within a stud and fires MoveToFinished(true);
/// against a wall it gives up after 8 s with false.
#[test]
fn move_to_arrives_or_gives_up() {
    let setup = r#"local w = Instance.new("Part")
        w.Anchored = true
        w.Size = Vector3.new(20, 10, 1)
        w.Position = Vector3.new(40, 5, -5)
        w.Parent = workspace"#;
    let local = r#"local t0 = time()
        h:MoveTo(Vector3.new(0, 0, -20))
        local ok = h.MoveToFinished:Wait()
        print(("arrive %.3f %.3f %s"):format(time() - t0, -20 - r.Position.Z, tostring(ok)))
        c:PivotTo(CFrame.new(40, 3, 0))
        task.wait(0.3)
        t0 = time()
        h:MoveTo(Vector3.new(40, 0, -20))
        ok = h.MoveToFinished:Wait()
        print(("blocked %.3f %s"):format(time() - t0, tostring(ok)))"#;
    let out = drive(setup, "CFrame.new(0, 3, 0)", local, 10.5);
    let arrive = numbers(&out, "arrive");
    assert!(near(arrive[0], 1.22, 0.1), "{out:?}");
    assert!(arrive[1].abs() < 1.0, "{out:?}");
    assert!(
        out.iter()
            .any(|l| l.starts_with("arrive") && l.ends_with("true")),
        "{out:?}"
    );
    assert!(near(numbers(&out, "blocked")[0], 8.0, 0.05), "{out:?}");
    assert!(
        out.iter()
            .any(|l| l.starts_with("blocked") && l.ends_with("false")),
        "{out:?}"
    );
}

/// Measured: a disabled Jumping state refuses the jump and clears Jump;
/// PlatformStand and Sit move to their states and back to Running, and a
/// jump from sitting goes straight to Running.
#[test]
fn state_requests_follow_studio() {
    let local = r#"local log = {}
        h.StateChanged:Connect(function(o, n) table.insert(log, o.Name .. ">" .. n.Name) end)
        h:SetStateEnabled(Enum.HumanoidStateType.Jumping, false)
        h.Jump = true
        frames(10)
        print("disabled " .. tostring(h.Jump) .. " " .. table.concat(log, ","))
        table.clear(log)
        h:SetStateEnabled(Enum.HumanoidStateType.Jumping, true)
        h.PlatformStand = true
        frames(5)
        h.PlatformStand = false
        frames(5)
        h.Sit = true
        frames(5)
        h.Jump = true
        frames(5)
        print("states " .. tostring(h.Sit) .. " " .. table.concat(log, ","))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.5);
    assert!(out.iter().any(|l| l == "disabled false "), "{out:?}");
    assert!(
        out.iter().any(|l| l
            == "states false Running>PlatformStanding,PlatformStanding>Running,Running>Seated,Seated>Running"),
        "{out:?}"
    );
}

/// A Humanoid the server simulates (a copy of a character) walks to
/// MoveTo too, and spawned characters take StarterPlayer's settings.
#[test]
fn server_humanoids_walk_and_characters_take_starter_settings() {
    let setup = r#"game.StarterPlayer.CharacterWalkSpeed = 24
        local p = game.Players.PlayerAdded:Wait()
        local c = p.Character or p.CharacterAdded:Wait()
        task.wait(0.5)
        c.Archivable = true
        local npc = c:Clone()
        npc.Parent = workspace
        npc:PivotTo(CFrame.new(30, 3, 0))
        task.wait(0.3)
        npc.Humanoid:MoveTo(Vector3.new(30, 0, -20))
        local ok = npc.Humanoid.MoveToFinished:Wait()
        print(("npc %s %.1f"):format(tostring(ok), c.Humanoid.WalkSpeed))
        local log = {}
        npc.Humanoid.MoveToFinished:Connect(function(reached)
            table.insert(log, "finished " .. tostring(reached))
        end)
        npc.Humanoid:MoveTo(Vector3.new(30, 0, 20))
        task.wait(0.3)
        npc:PivotTo(npc:GetPivot() + Vector3.new(0, 0, 2))
        table.insert(log, "after")
        print("moved " .. table.concat(log, ","))"#;
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(3.0);
    let out = lines(session.server());
    assert!(out.iter().any(|l| l == "npc true 24.0"), "{out:?}");
    assert!(
        out.iter().any(|l| l == "moved finished false,after"),
        "{out:?}"
    );
}

#[test]
fn a_standing_humanoid_damps_a_torque_about_the_vertical() {
    let setup = r#"local RunService = game:GetService("RunService")
        for i, case in { { 50, 0.7 }, { 200, 0.7 }, { 50, 5.6 } } do
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name = "HumanoidRootPart"
            root.Size = Vector3.new(2, 2, 1)
            root.CustomPhysicalProperties = PhysicalProperties.new(case[2], 0.3, 0.5)
            root.Position = Vector3.new(20 * i, 3, 0)
            root.Parent = model
            local head = Instance.new("Part")
            head.Name = "Head"
            head.Size = Vector3.one
            head.Position = root.Position + Vector3.new(0, 1.5, 0)
            head.Parent = model
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, head, root
            local h = Instance.new("Humanoid")
            h.RigType = Enum.HumanoidRigType.R15
            h.HipHeight = 2
            h.RequiresNeck = false
            h.Parent = model
            model.PrimaryPart = root
            model.Parent = workspace
            root:SetNetworkOwner(nil)
            task.delay(1, function()
                local a = Instance.new("Attachment")
                a.Parent = root
                local t = Instance.new("Torque")
                t.Torque = Vector3.new(0, case[1], 0)
                t.Attachment0 = a
                t.Parent = root
                task.wait(1)
                print(("torque %d %.1f spin %.2f"):format(case[1], case[2], root.AssemblyAngularVelocity.Y))
            end)
        end"#;
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(3.0);
    let out = lines(session.server());
    for line in [
        "torque 50 0.7 spin 0.39",
        "torque 200 0.7 spin 1.56",
        "torque 50 5.6 spin 0.05",
    ] {
        assert!(out.iter().any(|l| l == line), "{line}: {out:?}");
    }
}

#[test]
fn a_body_stands_on_the_legs_it_has_and_on_none() {
    let setup = r#"for i, case in { { 0, 0.5 }, { 2, 0.5 }, { 0, 0 }, { 0, 0, "R15", 1.6 }, { 0, 0, "R15", 1 } } do
            local legs, hip, rig, height = table.unpack(case)
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name, root.Size = "HumanoidRootPart", Vector3.new(2, 2, 1)
            root.Position = Vector3.new(20 * i, height or 6, 0)
            root.Parent = model
            if legs > 0 then
                local leg = Instance.new("Part")
                leg.Name, leg.Size = "Left Leg", Vector3.new(1, legs, 1)
                leg.CanCollide, leg.Massless = false, true
                leg.Position = root.Position - Vector3.new(0, 2, 0)
                leg.Parent = model
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = root, leg, root
            end
            local h = Instance.new("Humanoid")
            h.RigType, h.HipHeight, h.RequiresNeck = Enum.HumanoidRigType[rig or "R6"], hip, false
            h.Parent = model
            model.Parent = workspace
            root:SetNetworkOwner(nil)
            task.delay(2, function() print(((i == 5 and "R15 at rest %.0s%.0s" or "legs %d hip %.1f ") .. "%.1f %s"):format(legs, hip, root.Position.Y, h:GetState().Name)) end)
        end"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(3.0);
    let out = lines(session.server());
    for line in [
        "legs 0 hip 0.5 1.5 Running",
        "legs 2 hip 0.5 3.5 Running",
        "legs 0 hip 0.0 1.0 Running",
        "legs 0 hip 0.0 1.0 Freefall",
        "R15 at rest 1.0 Running",
    ] {
        assert!(out.iter().any(|l| l == line), "{line}: {out:?}");
    }
}

#[test]
fn a_legless_body_bounces_where_it_lands() {
    let setup = r#"for i, rise in { 4, 15 } do
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name, root.Size = "HumanoidRootPart", Vector3.new(2, 2, 1)
            root.Position = Vector3.new(20 * i, 1, 0)
            root.Parent = model
            local h = Instance.new("Humanoid")
            h.RigType, h.HipHeight, h.RequiresNeck = Enum.HumanoidRigType.R6, 0, false
            h.Parent = model
            model.Parent = workspace
            root:SetNetworkOwner(nil)
            task.delay(1, function()
                local states = {}
                h.StateChanged:Connect(function(_, n) table.insert(states, n.Name) end)
                root.CFrame += Vector3.new(0, rise, 0)
                task.wait(2)
                print(("rise %d %s"):format(rise, table.concat(states, ",")))
            end)
        end"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(4.0);
    let out = lines(session.server());
    for rise in [4, 15] {
        let line = format!("rise {rise} Freefall,Landed,Running,Freefall,Landed,Running");
        assert!(out.contains(&line), "{line}: {out:?}");
    }
}

/// Before a character spawns, a client with a camera script is drawn from
/// its camera, Fixed where the client made it (measured in Studio:
/// 12.5 studs back from a Focus at (0, 0, -5), 45° down), not from the
/// window's flying camera.
#[test]
fn a_client_draws_its_camera_before_its_character_spawns() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        "game.Players.CharacterAutoLoads = false",
    );
    add_local_script(&server, "CameraScript", "");
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Watcher", 9).unwrap();
    session.run_for(0.2);
    let client = session.client(index).unwrap();
    let camera = client.current_camera().unwrap();
    let w = client.runtime().world();
    assert_eq!(
        w.dom.enum_item_property(camera, "CameraType"),
        Some("Fixed")
    );
    drop(w);
    let view = client
        .scripted_camera()
        .expect("the window flew its own camera");
    let focus = glam::Vec3::new(0.0, 0.0, -5.0);
    let back = 12.5 * std::f32::consts::FRAC_1_SQRT_2;
    let eye = focus + glam::Vec3::new(0.0, back, back);
    assert!((view.cframe.position - eye).length() < 1e-3, "{view:?}");
    assert!((view.focus - focus).length() < 1e-3, "{view:?}");
    let look = view.cframe.look_vector().0;
    assert!((look - (focus - eye).normalize()).length() < 1e-3, "{look}");
}

/// A place that turns Roblox's camera off with a CameraScript that
/// destroys itself, then moves the camera with its own render-step code,
/// is drawn from where that code puts the camera, as Studio's Play mode
/// draws it (the window flew its own camera once the stub was gone).
#[test]
fn a_place_with_its_own_camera_code_is_drawn_from_it() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        "game.Players.CharacterAutoLoads = false",
    );
    let stub = add_local_script(&server, "CameraScript", "script:Destroy()");
    let starter = server.runtime.world().dom.parent(stub).unwrap();
    add_under(
        &server,
        starter,
        "LocalScript",
        "Look",
        r#"local camera = workspace.CurrentCamera
        game:GetService("RunService").PreRender:Connect(function()
            camera.CFrame = CFrame.new(3, 40, 7)
        end)"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Watcher", 9).unwrap();
    session.run_for(0.2);
    let client = session.client(index).unwrap();
    let scripts = {
        let w = client.runtime().world();
        let player = w.dom.local_player().unwrap();
        let ps = w
            .dom
            .find_first_child(player, "PlayerScripts", false)
            .unwrap();
        w.dom.find_first_child(ps, "CameraScript", false)
    };
    assert_eq!(scripts, None, "the stub destroyed itself");
    let view = client
        .scripted_camera()
        .expect("the window flew its own camera");
    assert!(
        (view.cframe.position - glam::Vec3::new(3.0, 40.0, 7.0)).length() < 1e-3,
        "{view:?}"
    );
}

/// A camera following the character from the render step, as Roblox's
/// does, is drawn exactly where the character is drawn: the render step
/// comes after the frame's physics, so both show the same pose.
#[test]
fn a_render_step_camera_keeps_up_with_its_character() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Setup", FLOOR);
    add_local_script(
        &server,
        "Follow",
        r#"local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local r = c:WaitForChild("HumanoidRootPart")
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        game:GetService("RunService"):BindToRenderStep("follow", 200, function()
            camera.CFrame = CFrame.new(r.Position + Vector3.new(0, 5, 10))
        end)
        task.wait(0.5)
        h:Move(Vector3.new(0, 0, -1))"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(1.5);
    let client = session.client(0).unwrap();
    let w = client.runtime().world();
    let camera = client.current_camera().unwrap();
    let local = w.dom.local_player().unwrap();
    let character = w.dom.ref_property(local, "Character").unwrap();
    let root = w
        .dom
        .find_first_child(character, "HumanoidRootPart", false)
        .unwrap();
    let speed = w
        .dom
        .vector3_property(root, "AssemblyLinearVelocity")
        .unwrap()
        .length();
    let gap = w.dom.cframe_property(camera, "CFrame").unwrap().position
        - w.dom.cframe_property(root, "CFrame").unwrap().position;
    assert!(speed > 15.0, "walking at {speed}");
    assert!(
        (gap - glam::Vec3::new(0.0, 5.0, 10.0)).length() < 1e-3,
        "{gap}"
    );
}

/// Measured: with `RotationType` CameraRelative (what the default camera
/// sets in first person and shift lock), the character turns to face the
/// camera's heading within a frame or two, standing still.
#[test]
fn camera_relative_rotation_faces_the_camera() {
    let local = r#"UserSettings():GetService("UserGameSettings").RotationType = Enum.RotationType.CameraRelative
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        RunService:BindToRenderStep("pin", 200, function()
            camera.CFrame = CFrame.new(r.Position) * CFrame.Angles(0, math.rad(90), 0)
        end)
        frames(3)
        local _, yaw = r.CFrame:ToEulerAnglesYXZ()
        print(("yaw %.2f"):format(math.deg(yaw)))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.0);
    assert!(near(numbers(&out, "yaw")[0], 90.0, 1.0), "{out:?}");
}

/// With CameraRelative rotation (shift lock, first person), the character
/// is drawn facing the camera it's drawn with, every frame, while the
/// camera turns: turned only by the next frame's physics, it trailed the
/// mouse by a frame, which players feel (docs/design/architecture/threads-and-frames.md#frame-order).
#[test]
fn a_camera_relative_character_is_drawn_facing_this_frames_camera() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Setup", FLOOR);
    add_local_script(
        &server,
        "Turn",
        r#"local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local r = c:WaitForChild("HumanoidRootPart")
        local camera = workspace.CurrentCamera
        task.wait(0.5)
        UserSettings():GetService("UserGameSettings").RotationType = Enum.RotationType.CameraRelative
        camera.CameraType = Enum.CameraType.Scriptable
        local yaw = 0
        game:GetService("RunService"):BindToRenderStep("turn", 200, function(dt)
            yaw += 360 * dt
            camera.CFrame = CFrame.new(r.Position) * CFrame.Angles(0, math.rad(yaw), 0)
        end)"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let hz = 144.0;
    let (mut server_time, mut client_time) = (0.0, 0.0);
    let heading = |cf: rook_types::CFrame| {
        let f = cf.rotation * glam::Vec3::NEG_Z;
        f.x.atan2(-f.z).to_degrees()
    };
    let mut frames = 0;
    while client_time < 1.5 {
        client_time += 1.0 / hz;
        while server_time < client_time {
            server_time += 1.0 / 60.0;
            session.step_server();
        }
        session.step_clients_by(1.0 / hz);
        if client_time < 1.0 {
            continue;
        }
        let client = session.client(0).unwrap();
        let w = client.runtime().world();
        let root = rook_lua::character_root(&w.dom, w.dom.local_player().unwrap()).unwrap();
        let camera = heading(
            w.dom
                .drawn_cframe(client.current_camera().unwrap())
                .unwrap(),
        );
        for (what, cf) in [
            ("drawn", w.dom.drawn_cframe(root).unwrap()),
            ("CFrame", w.dom.cframe_property(root, "CFrame").unwrap()),
        ] {
            let gap = (camera - heading(cf) + 540.0) % 360.0 - 180.0;
            assert!(
                gap.abs() < 0.01,
                "{what} root {gap} degrees from the camera"
            );
        }
        frames += 1;
    }
    assert!(frames > 60);
}

#[test]
fn a_camera_a_script_holds_still_is_drawn_still_while_the_character_walks() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Setup", FLOOR);
    add_local_script(
        &server,
        "Hold",
        r#"local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        game:GetService("RunService"):BindToRenderStep("hold", 3000, function()
            camera.CFrame = CFrame.new(0, 30, 40)
        end)
        task.wait(0.5)
        h:Move(Vector3.new(0, 0, -1))"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    for frame in 0..216 {
        if frame % 12 < 5 {
            session.step_server();
        }
        session.step_clients_by(1.0 / 144.0);
        if frame < 144 {
            continue;
        }
        let client = session.client(0).unwrap();
        let w = client.runtime().world();
        let drawn = w.dom.drawn_cframe(client.current_camera().unwrap());
        assert_eq!(
            drawn.unwrap().position,
            glam::Vec3::new(0.0, 30.0, 40.0),
            "frame {frame}"
        );
    }
}

/// A client drawn at 144 Hz draws its walking character the same
/// distance every frame, between its 240 Hz steps, with the camera
/// following what's drawn; scripts still see whole steps (measured in
/// Studio: a part moved 3, 4 or 5 steps a frame, never part of one).
#[test]
fn a_144_hz_client_draws_its_character_moving_evenly() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Setup", FLOOR);
    add_local_script(
        &server,
        "Walk",
        r#"local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local r = c:WaitForChild("HumanoidRootPart")
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        game:GetService("RunService"):BindToRenderStep("follow", 200, function()
            camera.CFrame = CFrame.new(r.Position + Vector3.new(0, 5, 10))
        end)
        task.wait(0.5)
        h:Move(Vector3.new(0, 0, -1))"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let hz = 144.0;
    let (mut server_time, mut client_time) = (0.0, 0.0);
    let mut drawn = Vec::new();
    let mut seen = Vec::new();
    while client_time < 1.5 {
        client_time += 1.0 / hz;
        while server_time < client_time {
            server_time += 1.0 / 60.0;
            session.step_server();
        }
        session.step_clients_by(1.0 / hz);
        let client = session.client(0).unwrap();
        let w = client.runtime().world();
        let root = rook_lua::character_root(&w.dom, w.dom.local_player().unwrap()).unwrap();
        let camera = client.current_camera().unwrap();
        let at = w.dom.drawn_cframe(root).unwrap().position;
        let gap = w.dom.drawn_cframe(camera).unwrap().position - at;
        drawn.push((at.z, gap));
        seen.push(w.dom.cframe_property(root, "CFrame").unwrap().position.z);
    }
    // The last half second, walking at 16 studs a second.
    let last = &drawn[drawn.len() - 72..];
    for pair in last.windows(2) {
        let moved = pair[0].0 - pair[1].0;
        assert!((moved - 16.0 / hz as f32).abs() < 0.005, "{moved}");
        assert!((pair[1].1 - glam::Vec3::new(0.0, 5.0, 10.0)).length() < 1e-3);
    }
    let step = 16.0 / 240.0;
    for pair in seen[seen.len() - 72..].windows(2) {
        let steps = (pair[0] - pair[1]) / step;
        assert!((steps - steps.round()).abs() < 0.01, "{steps} steps");
    }
}

#[test]
fn a_sitting_rig_stays_up_and_stands_again() {
    let local = r#"h.Sit = true
        frames(60)
        print(string.format("sat %.1f %.2f %s %s", r.Position.Y, r.CFrame.UpVector.Y,
            h:GetState().Name, h.FloorMaterial.Name))
        h.Sit = false
        frames(12)
        print(string.format("stood %.1f %s", r.Position.Y, h:GetState().Name))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 2.0);
    assert!(
        out.iter().any(|l| l == "sat 1.0 1.00 Seated Air"),
        "{out:?}"
    );
    assert!(out.iter().any(|l| l == "stood 3.2 Running"), "{out:?}");
}

#[test]
fn a_loose_seat_lands_flat_as_in_studio() {
    let local = r#"workspace:FindFirstChildOfClass("Part").Material = Enum.Material.Concrete
        local s = Instance.new("Seat")
        s.Size = Vector3.new(4, 1, 4)
        s.CFrame = CFrame.new(0, 12, 0) * CFrame.Angles(math.rad(20), 0, 0)
        s.Anchored = true
        s.Parent = workspace
        c:PivotTo(s.CFrame * CFrame.new(0, 2, 0))
        local w = Instance.new("Weld")
        w.Part0 = s
        w.Part1 = r
        w.C0 = CFrame.new(0, 0.5, 0)
        w.C1 = CFrame.new(0, -1.5, 0)
        w.Parent = s
        h.Sit = true
        frames(2)
        s.Anchored = false
        frames(120)
        print(string.format("rest %.2f %.1f %s", s.Position.Y,
            math.deg(math.acos(s.CFrame.UpVector.Y)), h:GetState().Name))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 3.0);
    let line = out
        .iter()
        .find(|l| l.starts_with("rest "))
        .expect("printed");
    let mut words = line.split(' ').skip(1);
    let y: f32 = words.next().unwrap().parse().unwrap();
    let tilt: f32 = words.next().unwrap().parse().unwrap();
    assert!((y - 0.5).abs() < 0.05 && tilt < 1.0, "{line}");
    assert_eq!(words.next(), Some("Seated"), "{line}");
}

#[test]
fn local_character_died_once_before_each_respawn() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Twice",
        r#"
        game.Players.RespawnTime = 0.5
        for i = 1, 2 do
            task.wait(1)
            local h = game.Players.A.Character.Humanoid
            h.Health = 30
            task.wait(0.1)
            h.Health = 0
            task.wait(0.1)
            h.Health = 0
        end
    "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local p = game.Players.LocalPlayer
        local function watch(c)
            local h = c:WaitForChild("Humanoid")
            h.Died:Connect(function() print("died", h.Health) end)
        end
        watch(p.Character or p.CharacterAdded:Wait())
        p.CharacterRemoving:Connect(function() print("removed") end)
        p.CharacterAdded:Connect(function(c) print("added") watch(c) end)
    "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(3.5);
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["died 0", "removed", "added", "died 0", "removed", "added"]
    );
}

#[test]
fn a_client_holds_the_death_of_an_anchored_humanoid_until_it_is_unanchored() {
    let lines = drive(
        "",
        "CFrame.new(0, 4, 0)",
        r#"
        local m = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Anchored, root.Position = "HumanoidRootPart", true, Vector3.new(0, 600, 0)
        root.Parent = m
        local held = Instance.new("Humanoid")
        held.RequiresNeck = false
        held.Parent = m
        held.Died:Connect(function() print("died") end)
        m.Parent = workspace
        task.wait(0.2)
        held.Health = 0
        task.wait(0.2)
        print(held:GetState().Name, root.CanCollide)
        root.Anchored = false
        task.wait(0.5)
        print(held:GetState().Name)
        "#,
        2.0,
    );
    assert_eq!(lines, ["FallingDown true", "died", "Dead"]);
}

#[test]
fn a_rotation_mover_turns_a_standing_humanoid() {
    let setup = r#"local RunService = game:GetService("RunService")
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(400, 2, 400)
        floor.Position = Vector3.new(0, -1, 0)
        floor.Parent = workspace
        for _, class in { "AlignOrientation", "AngularVelocity" } do
            for _, auto in { false, true } do
                local model = Instance.new("Model")
                local root = Instance.new("Part")
                root.Name = "HumanoidRootPart"
                root.Size = Vector3.new(2, 2, 1)
                root.Position = Vector3.new(0, 3, 0)
                root.Parent = model
                local h = Instance.new("Humanoid")
                h.RigType = Enum.HumanoidRigType.R15
                h.HipHeight = 2
                h.RequiresNeck = false
                h.Parent = model
                model.PrimaryPart = root
                model.Parent = workspace
                root:SetNetworkOwner(nil)
                h.AutoRotate = auto
                frames(60)
                local a = Instance.new("Attachment")
                a.Parent = root
                local m = Instance.new(class)
                m.Attachment0 = a
                m.MaxTorque = 1e4
                if class == "AlignOrientation" then
                    m.Mode = Enum.OrientationAlignmentMode.OneAttachment
                    m.Responsiveness = 20
                    m.CFrame = CFrame.Angles(0, 1, 0)
                else
                    m.AngularVelocity = Vector3.new(0, 1, 0)
                end
                m.Parent = root
                frames(60)
                local look = root.CFrame.LookVector
                print(string.format("%s %s %.1f %.1f", class, tostring(auto),
                    math.atan2(-look.X, -look.Z), root.AssemblyAngularVelocity.Y))
                model:Destroy()
            end
        end"#;
    let server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Turn", setup);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(12.0);
    assert_eq!(
        lines(session.server()),
        [
            "AlignOrientation false 1.0 0.0",
            "AlignOrientation true 1.0 0.0",
            "AngularVelocity false 1.0 1.0",
            "AngularVelocity true 1.0 1.0"
        ]
    );
}

#[test]
fn a_forced_state_in_the_air_holds_a_frame() {
    let source = r#"
        local RunService = game:GetService("RunService")
        local model = Instance.new("Model")
        local root = Instance.new("Part")
        root.Name, root.Size, root.Position, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 1500, 0), model
        local humanoid = Instance.new("Humanoid")
        humanoid.RequiresNeck = false
        humanoid.Parent = model
        model.PrimaryPart = root
        model.Parent = workspace
        task.wait(0.5)
        for _, state in { "Running", "PlatformStanding", "Seated", "Swimming", "Ragdoll", "GettingUp" } do
            humanoid:ChangeState(Enum.HumanoidStateType[state])
            local seen = {}
            local last = humanoid:GetState().Name
            for _ = 1, 6 do
                RunService.Heartbeat:Wait()
                local now = humanoid:GetState().Name
                if now ~= last then
                    table.insert(seen, now)
                    last = now
                end
            end
            print(state, table.concat(seen, " "))
        end
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(2.0);
    assert_eq!(
        lines(&s),
        [
            "Running Running Freefall",
            "PlatformStanding PlatformStanding Running Freefall",
            "Seated Seated Running Freefall",
            "Swimming Swimming GettingUp Running Freefall",
            "Ragdoll Ragdoll",
            "GettingUp GettingUp Running Freefall",
        ]
    );
}

#[test]
fn a_humanoids_state_decides_which_of_its_limbs_collide() {
    let setup = r#"local RunService = game:GetService("RunService")
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        local rigs = {
            R6 = { "HumanoidRootPart", "Torso", "Head", "Left Arm", "Right Leg", "UpperTorso" },
            R15 = { "HumanoidRootPart", "UpperTorso", "LowerTorso", "Head", "LeftHand", "RightFoot", "Torso" },
        }
        for i, rig in { "R6", "R15" } do
            local model, parts = Instance.new("Model"), {}
            for n, name in rigs[rig] do
                local p = Instance.new("Part")
                p.Name, p.Size = name, n == 1 and Vector3.new(2, 2, 1) or Vector3.one / 2
                p.Position = Vector3.new(20 * i, 3, 0)
                p.Parent = model
                parts[n] = p
                if n > 1 then
                    local weld = Instance.new("WeldConstraint")
                    weld.Part0, weld.Part1, weld.Parent = parts[1], p, p
                end
            end
            local function pattern()
                local out = ""
                for _, p in parts do out ..= p.CanCollide and "1" or "0" end
                return out
            end
            local h = Instance.new("Humanoid")
            h.RigType, h.HipHeight = Enum.HumanoidRigType[rig], 2
            h.RequiresNeck, h.BreakJointsOnDeath = false, false
            h.Parent, model.PrimaryPart = model, parts[1]
            model.Parent = workspace
            task.spawn(function()
                frames(30)
                for _, case in { { "Jumping", true }, { "Seated", true }, { "Swimming", false }, { "Dead", false } } do
                    local name, before = case[1], case[2]
                    for _, p in parts do p.CanCollide = before end
                    local seen
                    local fired, links = 0, {}
                    for _, p in parts do
                        table.insert(links, p:GetPropertyChangedSignal("CanCollide"):Connect(function() fired += 1 end))
                    end
                    local link = h.StateChanged:Connect(function(_, new)
                        if new.Name == name then seen = pattern() end
                    end)
                    h:ChangeState(Enum.HumanoidStateType[name])
                    frames(3)
                    link:Disconnect()
                    for _, each in links do each:Disconnect() end
                    print(rig, name, seen, fired)
                    if name ~= "Dead" then
                        h:ChangeState(Enum.HumanoidStateType.GettingUp)
                        frames(60)
                    end
                end
            end)
        end"#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    s.start();
    s.run_for(6.0);
    let mut got = lines(&s);
    got.sort();
    let mut expected = vec![
        "R15 Dead 0110110 0",
        "R15 Jumping 1001001 0",
        "R15 Seated 1111001 0",
        "R15 Swimming 0110110 0",
        "R6 Dead 010110 0",
        "R6 Jumping 101001 0",
        "R6 Seated 111001 0",
        "R6 Swimming 010110 0",
    ];
    expected.sort_unstable();
    assert_eq!(got, expected);
}

#[test]
fn asking_for_a_no_physics_running_state_asks_for_running() {
    let local = r#"local seen = {}
        h.StateChanged:Connect(function(_, new) table.insert(seen, new.Name) end)
        for _, name in { "RunningNoPhysics", "StrafingNoPhysics" } do
            h:ChangeState(Enum.HumanoidStateType[name])
            frames(5)
            table.insert(seen, h:GetState().Name)
        end
        print(table.concat(seen, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.0);
    assert!(out.iter().any(|l| l == "Running Running"), "{out:?}");
}

#[test]
fn a_dead_humanoids_health_goes_back_to_zero() {
    let setup = r#"local p = game.Players.PlayerAdded:Wait()
        local h = (p.Character or p.CharacterAdded:Wait()):WaitForChild("Humanoid")
        task.wait(0.5)
        h.Health = 0
        task.wait(0.5)
        h.Health = 100
        local at = h.Health
        task.wait(0.1)
        print("health", at, h.Health)"#;
    let session = session_with(setup, &["A"], 3.0, &Options::default());
    let out = lines(session.server());
    assert!(out.iter().any(|l| l == "health 100 0"), "{out:?}");
}

#[test]
fn a_forced_state_tells_its_own_event_first_and_has_no_floor() {
    let local = r#"local seen = {}
        local function note(what) table.insert(seen, what .. "/" .. h.FloorMaterial.Name) end
        h.Running:Connect(function(speed) note("Running:" .. math.round(speed)) end)
        h.PlatformStanding:Connect(function(on) note("PlatformStanding:" .. tostring(on)) end)
        h.StateChanged:Connect(function(a, b) note(a.Name .. ">" .. b.Name) end)
        h:ChangeState(Enum.HumanoidStateType.PlatformStanding)
        task.wait(0.3)
        print(table.concat(seen, " "))"#;
    let out = drive("", "CFrame.new(0, 3, 0)", local, 1.0);
    let expected = "Running:0/Air PlatformStanding:true/Air Running>PlatformStanding/Air \
        PlatformStanding:false/Plastic Running:0/Plastic PlatformStanding>Running/Plastic";
    assert!(out.iter().any(|l| l == expected), "{out:?}");
}

#[test]
fn asking_to_jump_leaves_a_seat_and_a_sit() {
    let local = r#"local seen = {}
        h.StateChanged:Connect(function(old, new) table.insert(seen, old.Name .. ">" .. new.Name) end)
        local seat = workspace:WaitForChild("Chair")
        task.wait(0.5)
        for _, way in { function() h.Sit = true end, function() seat:Sit(h) end } do
            way()
            task.wait(0.5)
            table.clear(seen)
            h:ChangeState(Enum.HumanoidStateType.Jumping)
            task.wait(1.5)
            print(seen[1], seen[2], h.Sit, h:GetState().Name)
        end"#;
    let setup = r#"local seat = Instance.new("Seat")
        seat.Name, seat.Anchored, seat.Position = "Chair", true, Vector3.new(20, 1, 0)
        seat.Parent = workspace"#;
    let out = drive(setup, "CFrame.new(0, 3, 0)", local, 7.0);
    let left = "Seated>Jumping Jumping>Freefall false Running";
    assert_eq!(out.iter().filter(|l| *l == left).count(), 2, "{out:?}");
}

#[test]
fn a_client_hears_the_states_of_an_npc_the_server_simulates() {
    let setup = r#"
        local rig = game.Players:CreateHumanoidModelFromDescription(
            Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        rig.Name = "Npc"
        rig:PivotTo(CFrame.new(10, 3, 0))
        rig.Parent = workspace
        rig.HumanoidRootPart:SetNetworkOwner(nil)
        task.wait(2)
        rig.Humanoid.PlatformStand = true
        "#;
    let local = r#"local h = workspace:WaitForChild("Npc"):WaitForChild("Humanoid")
        h.StateChanged:Connect(function(_, new)
            if new == Enum.HumanoidStateType.PlatformStanding then
                print("changed", h:GetState().Name)
            end
        end)"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    add_local_script(&server, "Watch", local);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(3.0);
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["changed PlatformStanding"]
    );
}

#[test]
fn a_server_reads_the_states_and_jumps_of_what_a_client_simulates() {
    let setup = r#"
        local rig = game.Players:CreateHumanoidModelFromDescription(
            Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        rig.Name = "Npc"
        rig:PivotTo(CFrame.new(10, 3, 0))
        rig.Parent = workspace
        local player = game.Players.PlayerAdded:Wait()
        local character = player.Character or player.CharacterAdded:Wait()
        rig.HumanoidRootPart:SetNetworkOwner(player)
        task.wait(1.5)
        for _, humanoid in { rig.Humanoid, character:WaitForChild("Humanoid") } do
            local seen = {}
            humanoid.StateChanged:Connect(function(_, new)
                table.insert(seen, new.Name .. (humanoid.Jump and "!" or ""))
            end)
            for _, enabled in { true, false } do
                humanoid:SetStateEnabled(Enum.HumanoidStateType.Jumping, enabled)
                humanoid.Jump = true
                task.wait(1.5)
                print(table.concat(seen, " "), humanoid.Jump)
                table.clear(seen)
            end
        end
        rig.Humanoid.Health = 0
        task.wait(0.2)
        print(rig.Humanoid:GetState().Name)
        "#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(9.0);
    let jumped = "Jumping Freefall Landed Running false";
    let refused = "Freefall Landed Running false";
    assert_eq!(
        lines(session.server()),
        [jumped, refused, jumped, refused, "Dead"]
    );
}
