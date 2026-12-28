//! Parts the server simulates, as a client shows them
//! (docs/behavior/replication.md#physics).

use crate::tests::replication::delayed::{Delayed, Lag};
use crate::tests::*;

/// Measured in Studio: a client shows a part the server moves at a steady
/// 10 studs/s moving every frame by its speed times the frame, about
/// 0.146 s behind the server's newest update, and scripts read it there
/// (moved by whole steps, as they read the client's own parts). Shown as
/// updates came, a 144 Hz client saw it jump at the server's 60 Hz and
/// stand still in the frames between.
#[test]
fn a_client_plays_server_parts_back_smoothly() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Mover",
        r#"local p = Instance.new("Part")
        p.Name = "Mover"
        p.Size = Vector3.new(4, 1, 4)
        p.Position = Vector3.new(0, 50, 0)
        p.CanCollide = false
        local v = Instance.new("BodyVelocity")
        v.Velocity = Vector3.new(10, 0, 0)
        v.MaxForce = Vector3.new(1e9, 1e9, 1e9)
        v.Parent = p
        p.Parent = workspace
        p:SetNetworkOwner(nil)"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let hz = 144.0;
    let (mut server_time, mut client_time) = (0.0, 0.0);
    let mut shown = Vec::new();
    while client_time < 2.0 {
        client_time += 1.0 / hz;
        while server_time < client_time {
            server_time += 1.0 / 60.0;
            session.step_server();
        }
        session.step_clients_by(1.0 / hz);
        if client_time < 1.0 {
            continue;
        }
        let x = |dm: &DataModel| {
            let w = dm.runtime().world();
            let ws = w.dom.find_service("Workspace").unwrap();
            let p = w.dom.find_first_child(ws, "Mover", false).unwrap();
            let read = w.dom.cframe_property(p, "CFrame").unwrap().position.x;
            (read, w.dom.drawn_cframe(p).unwrap().position.x)
        };
        let (read, drawn) = x(session.client(0).unwrap());
        let (at_server, _) = x(session.server());
        shown.push((read, drawn, at_server));
    }
    for pair in shown.windows(2) {
        let steps = (pair[1].0 - pair[0].0) / (10.0 / 240.0);
        assert!(
            (steps - 1.0).abs() < 0.05 || (steps - 2.0).abs() < 0.05,
            "read {steps} steps on in a frame: {shown:?}"
        );
        let drawn = pair[1].1 - pair[0].1;
        assert!(
            (drawn - 10.0 / 144.0).abs() < 0.002,
            "drawn {drawn} in a frame"
        );
    }
    let behind: f32 = shown
        .iter()
        .map(|(read, _, server)| (server - read) / 10.0)
        .sum::<f32>()
        / shown.len() as f32;
    assert!(
        (behind - 0.146).abs() < 0.02,
        "{behind} s behind the server"
    );
}

/// A character standing on a platform the server moves rides it, as on
/// Roblox: the client's controller takes the platform's velocity from its
/// played-back motion. Shown as updates came, the platform stood still
/// between them with no velocity, and slid out from under the character.
#[test]
fn a_character_rides_a_server_platform() {
    let physics = "v.Velocity = Vector3.new(6, 0, 0)";
    let script = r#"local from, t = p.CFrame, 0
                game:GetService("RunService").Heartbeat:Connect(function(dt)
                    t += dt
                    p.CFrame = from + Vector3.new(6 * t, 0, 0)
                    p.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
                end)"#;
    for (name, drive) in [("physics", physics), ("a script's CFrame", script)] {
        let server = Server::new(&Options::default()).unwrap();
        add_script(
            &server,
            "ServerScriptService",
            "Platform",
            &format!(
                r#"local p = Instance.new("Part")
        p.Name = "Platform"
        p.Size = Vector3.new(12, 1, 12)
        p.Position = Vector3.new(0, 49.5, 0)
        local v = Instance.new("BodyVelocity")
        v.Velocity = Vector3.zero
        v.MaxForce = Vector3.new(1e9, 1e9, 1e9)
        v.Parent = p
        p.Parent = workspace
        game.Players.PlayerAdded:Connect(function(player)
            player.CharacterAdded:Connect(function(c)
                c:WaitForChild("HumanoidRootPart")
                c:PivotTo(CFrame.new(0, 53, 0))
                task.wait(1)
                {drive}
            end)
        end)"#
            ),
        );
        let mut server = server;
        server.start();
        let mut session = Session::new(server, Options::default());
        session.join("A", 1).unwrap();
        let place = |session: &Session| {
            let w = session.client(0).unwrap().runtime().world();
            let ws = w.dom.find_service("Workspace").unwrap();
            let platform = w.dom.find_first_child(ws, "Platform", false).unwrap();
            let root = rook_lua::character_root(&w.dom, w.dom.local_player().unwrap()).unwrap();
            let x = |id| w.dom.cframe_property(id, "CFrame").unwrap().position.x;
            (x(platform), x(root))
        };
        session.run_for(2.0);
        let (p0, r0) = place(&session);
        session.run_for(1.0);
        let (p1, r1) = place(&session);
        assert!(
            (p1 - p0 - 6.0).abs() < 0.2,
            "{name}: platform moved {}",
            p1 - p0
        );
        assert!(
            (r1 - r0 - (p1 - p0)).abs() < 0.2,
            "{name}: rode {} of {}",
            r1 - r0,
            p1 - p0
        );
    }
}

/// Physics journals only the root of an assembly that moves whole, and
/// replication sends only that: the rest of a welded assembly still moves
/// on the client, read and drawn where the weld holds it.
#[test]
fn a_clients_copy_of_a_server_assembly_moves_whole() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Mover",
        r#"local function part(name, x)
            local p = Instance.new("Part")
            p.Name = name
            p.Size = Vector3.new(4, 1, 4)
            p.Position = Vector3.new(x, 50, 0)
            p.CanCollide = false
            p.Parent = workspace
            return p
        end
        local base, arm = part("Base", 0), part("Arm", 6)
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1 = base, arm
        weld.Parent = base
        local v = Instance.new("BodyVelocity")
        v.Velocity = Vector3.new(10, 0, 0)
        v.MaxForce = Vector3.new(1e9, 1e9, 1e9)
        v.Parent = base"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let at = |dm: &DataModel| {
        let w = dm.runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let x = |name| {
            let p = w.dom.find_first_child(ws, name, false).unwrap();
            let read = w.dom.cframe_property(p, "CFrame").unwrap().position.x;
            (read, w.dom.drawn_cframe(p).unwrap().position.x)
        };
        (x("Base"), x("Arm"))
    };
    for _ in 0..30 {
        session.step();
    }
    let ((base_before, _), (arm_before, _)) = at(session.client(0).unwrap());
    for _ in 0..60 {
        session.step();
    }
    let client = session.client_mut(0).unwrap();
    let ((base, base_drawn), (arm, arm_drawn)) = at(client);
    assert!(
        (arm - base - 6.0).abs() < 1e-3,
        "read: base {base}, arm {arm}"
    );
    assert!(
        (arm_drawn - base_drawn - 6.0).abs() < 1e-3,
        "drawn: base {base_drawn}, arm {arm_drawn}"
    );
    assert!(
        arm - arm_before > 5.0,
        "the arm moved from {arm_before} to {arm}"
    );
    assert!(base - base_before > 5.0);
    // Its move reaches a renderer, though only the root's was journaled.
    let ws = client
        .runtime()
        .world()
        .dom
        .find_service("Workspace")
        .unwrap();
    let arm_id = (client.runtime().world().dom)
        .find_first_child(ws, "Arm", false)
        .unwrap();
    let changes = client.take_render_changes();
    assert!(changes.moved.contains(&arm_id) || changes.parts.contains(&arm_id) || changes.full);
}

#[test]
fn a_client_simulates_only_local_parts_and_reports_their_contact_summaries() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"game.Players.CharacterAutoLoads = false
        local floor = Instance.new("Part")
        floor.Name = "Floor"
        floor.Anchored = true
        floor.Size = Vector3.new(40, 1, 40)
        floor.Position = Vector3.new(0, 0, 0)
        floor.Parent = workspace
        local crate = Instance.new("Part")
        crate.Name = "ServerCrate"
        crate.Size = Vector3.new(2, 2, 2)
        crate.Position = Vector3.new(10, 4, 0)
        crate.Parent = workspace"#,
    );
    add_local_script(
        &server,
        "Probe",
        r#"local counts = {}
        local maxArea = 0
        local firstLocal = nil
        local function collect(label)
            return function(summaries)
                counts[label] = (counts[label] or 0) + 1
                for _, item in ipairs(summaries) do
                    if item.Area > maxArea then
                        maxArea = item.Area
                    end
                    if (label == "localFloor" or label == "localBlock") and firstLocal == nil then
                        firstLocal = item
                    end
                end
            end
        end
        local model = Instance.new("Model")
        model.Name = "LocalModel"
        model.Parent = workspace
        local floor = Instance.new("Part")
        floor.Name = "LocalFloor"
        floor.Anchored = true
        floor.Size = Vector3.new(10, 1, 10)
        floor.CFrame = CFrame.new(0, 50, 0)
        floor.Parent = model
        local block = Instance.new("Part")
        block.Name = "LocalBlock"
        block.Size = Vector3.new(2, 2, 2)
        block.CFrame = CFrame.new(0, 53, 0)
        block.Parent = model
        local serverFloor = workspace:WaitForChild("Floor")
        local serverCrate = workspace:WaitForChild("ServerCrate")
        local mover = Instance.new("BodyPosition")
        mover.MaxForce = Vector3.new(1e9, 1e9, 1e9)
        mover.Position = Vector3.new(10, 8, 0)
        mover.Parent = serverCrate
        local connections = {
            floor:BindToCollisionSummaries(collect("localFloor")),
            block:BindToCollisionSummaries(collect("localBlock")),
            serverFloor:BindToCollisionSummaries(collect("serverFloor")),
            serverCrate:BindToCollisionSummaries(collect("serverCrate")),
        }
        task.wait(0.7)
        local y = block.Position.Y
        print("local", y < 52.5, y > 51.0, (counts.localFloor or 0) > 0, (counts.localBlock or 0) > 0, maxArea > 0.5)
        print("shape", firstLocal ~= nil, firstLocal ~= nil and (firstLocal.Part0 == floor or firstLocal.Part0 == block), firstLocal ~= nil and math.abs(firstLocal.Point.Y - 50.5) < 0.75, firstLocal ~= nil and math.abs(firstLocal.Normal.Y) > 0.99)
        print("server summaries", (counts.serverFloor or 0) == 0, (counts.serverCrate or 0) == 0)
        print("server crate", serverCrate.Position.Y < 2.5)
        for _, connection in connections do
            connection:Disconnect()
        end"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("A", 1).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "local true true true true true",
            "shape true true true true",
            "server summaries true true",
            "server crate true",
        ]
    );
    assert!(lines(session.server()).is_empty());
    let server_w = session.server().runtime().world();
    let server_ws = server_w.dom.find_service("Workspace").unwrap();
    assert!(
        server_w
            .dom
            .find_first_child(server_ws, "LocalModel", false)
            .is_none()
    );
    let floor = server_w
        .dom
        .find_first_child(server_ws, "Floor", false)
        .unwrap();
    let server_crate = server_w
        .dom
        .find_first_child(server_ws, "ServerCrate", false)
        .unwrap();
    assert_eq!(
        position(session.server(), floor),
        glam::Vec3::new(0.0, 0.0, 0.0)
    );
    let server_y = position(session.server(), server_crate).y;
    assert!((1.5 - server_y).abs() < 0.1, "{server_y}");
    let client_w = session.client(index).unwrap().runtime().world();
    let client_ws = client_w.dom.find_service("Workspace").unwrap();
    let client_crate = client_w
        .dom
        .find_first_child(client_ws, "ServerCrate", false)
        .unwrap();
    let client_y = client_w
        .dom
        .cframe_property(client_crate, "CFrame")
        .unwrap()
        .position
        .y;
    assert!(
        (client_y - server_y).abs() < 0.5,
        "{client_y} vs {server_y}"
    );
}

#[test]
fn local_clone_of_a_replicated_part_falls_with_local_summaries_across_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"game.Players.CharacterAutoLoads = false
        local floor = Instance.new("Part")
        floor.Name = "Floor"
        floor.Anchored = true
        floor.Size = Vector3.new(60, 1, 30)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace
        local source = Instance.new("Part")
        source.Name = "Source"
        source.Size = Vector3.new(2, 2, 2)
        source.Position = Vector3.new(-8, 8, 0)
        source.Parent = workspace"#,
    );
    add_local_script(
        &server,
        "Probe",
        r#"local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local floor = workspace:WaitForChild("Floor")
        local source = workspace:WaitForChild("Source")
        local clone = nil
        local counts = { clone = 0, source = 0, floor = 0 }
        local shape = false
        local floorOnlyClone = true
        local connections = {}
        connections.source = source:BindToCollisionSummaries(function(summaries)
            counts.source += #summaries
        end)
        connections.floor = floor:BindToCollisionSummaries(function(summaries)
            counts.floor += #summaries
            for _, item in ipairs(summaries) do
                if item.Part0 ~= floor or clone == nil or item.Part1 ~= clone then
                    floorOnlyClone = false
                end
            end
        end)
        if me.Name == "A" then
            clone = source:Clone()
            clone.Name = "LocalClone"
            clone.Position = Vector3.new(8, 8, 0)
            clone.Parent = workspace
            connections.clone = clone:BindToCollisionSummaries(function(summaries)
                counts.clone += #summaries
                for _, item in ipairs(summaries) do
                    if item.Part0 == clone and item.Part1 == floor
                        and math.abs(item.Point.Y) < 0.75
                        and item.Normal.Y < -0.99
                        and item.Area > 0.5 then
                        shape = true
                    end
                end
            end)
        end
        task.wait(1.0)
        local present = clone ~= nil and workspace:FindFirstChild("LocalClone") == clone
        local fell = clone ~= nil and clone.Position.Y < 1.5 and clone.Position.Y > 0.5
        print(me.Name, present, fell, counts.clone > 0, counts.source == 0, counts.floor > 0, shape, floorOnlyClone)
        for _, connection in connections do
            connection:Disconnect()
        end"#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(a).unwrap()),
        ["A true true true true true true true"]
    );
    assert_eq!(
        lines(session.client(b).unwrap()),
        ["B false false false true false false true"]
    );
    assert!(lines(session.server()).is_empty());
    let part = |dm: &DataModel, name: &str| -> Option<InstanceId> {
        let w = dm.runtime().world();
        let ws = w.dom.find_service("Workspace")?;
        w.dom.find_first_child(ws, name, false)
    };
    let source = |dm: &DataModel| -> glam::Vec3 { position(dm, part(dm, "Source").unwrap()) };
    let expected_source = glam::Vec3::new(-8.0, 1.0, 0.0);
    assert!(source(session.server()).distance(expected_source) < 0.2);
    assert!(source(session.client(a).unwrap()).distance(expected_source) < 0.2);
    assert!(source(session.client(b).unwrap()).distance(expected_source) < 0.2);
    assert!(part(session.server(), "LocalClone").is_none());
    assert!(part(session.client(b).unwrap(), "LocalClone").is_none());
    let clone_a = part(session.client(a).unwrap(), "LocalClone").unwrap();
    let clone_pos = position(session.client(a).unwrap(), clone_a);
    assert!(
        clone_pos.distance(glam::Vec3::new(8.0, 1.0, 0.0)) < 0.2,
        "{clone_pos}"
    );
    assert!(session.leave(a));
    session.run_for(0.4);
    assert!(!session.is_connected(a));
    assert!(session.is_connected(b));
    assert!(source(session.server()).distance(expected_source) < 0.2);
    assert!(source(session.client(b).unwrap()).distance(expected_source) < 0.2);
    assert!(part(session.client(b).unwrap(), "LocalClone").is_none());
    assert!(part(session.server(), "LocalClone").is_none());
    let c = session.join("C", 3).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(c).unwrap()),
        ["C false false false true false false true"]
    );
    assert!(session.is_connected(b));
    assert!(part(session.client(c).unwrap(), "LocalClone").is_none());
    assert!(source(session.client(c).unwrap()).distance(expected_source) < 0.2);
    assert!(source(session.client(b).unwrap()).distance(expected_source) < 0.2);
    assert!(source(session.server()).distance(expected_source) < 0.2);
    assert!(lines(session.server()).is_empty());
}

#[test]
fn a_server_teleport_moves_a_clients_copy_without_sweeping_what_is_between() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Cross",
        r#"local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(512, 2, 64)
        floor.Position = Vector3.new(0, 99, 0)
        floor.Parent = workspace
        local Players = game:GetService("Players")
        while not (Players:FindFirstChild("A") and Players:FindFirstChild("B")
            and Players.A.Character and Players.B.Character) do
            task.wait()
        end
        local function place(name, x)
            Players[name].Character:PivotTo(CFrame.new(x, 103, 0))
        end
        task.wait(1)
        place("A", -32) place("B", 32)
        task.wait(2)
        place("A", 16) place("B", -64)"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    let x = |dm: &DataModel, name: &str| {
        let w = dm.runtime().world();
        let players = w.dom.find_service("Players")?;
        let player = w.dom.find_first_child(players, name, false)?;
        let root = rook_lua::character_root(&w.dom, player)?;
        Some(w.dom.cframe_property(root, "CFrame")?.position.x)
    };
    let mut seen = Vec::new();
    for _ in 0..360 {
        session.step();
        if let Some(other) = x(session.client(0).unwrap(), "B")
            && (!seen.is_empty() || (other - 32.0).abs() < 0.5)
        {
            seen.push(other);
        }
    }
    let between: Vec<_> = seen.iter().filter(|x| (-60.0..28.0).contains(*x)).collect();
    assert!(!seen.is_empty(), "A never saw B at its first place");
    assert!(between.is_empty(), "A saw B at {between:?}");
    for (place, dm) in [
        ("server", session.server()),
        ("client", session.client(0).unwrap()),
    ] {
        let mine = x(dm, "A").unwrap();
        assert!((mine - 16.0).abs() < 0.5, "{place}: A shoved to {mine}");
    }
}

#[test]
fn a_part_a_server_script_moves_shows_only_where_the_server_put_it() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Mover",
        r#"workspace.Gravity = 0
        local p = Instance.new("Part")
        p.Name = "Mover"
        p.Size = Vector3.one
        p.Position = Vector3.new(0, 50, 0)
        p.CanCollide = false
        p.Parent = workspace
        task.wait(1)
        for i = 1, 30 do
            p.CFrame = CFrame.new(4 * i, 50, 0)
            p.AssemblyLinearVelocity = Vector3.zero
            task.wait()
            task.wait()
        end"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let mut shown = 0.0;
    for i in 0..180 {
        session.step();
        let w = session.client(0).unwrap().runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let Some(p) = w.dom.find_first_child(ws, "Mover", false) else {
            continue;
        };
        shown = w.dom.cframe_property(p, "CFrame").unwrap().position.x;
        let step = shown / 4.0;
        assert!((step - step.round()).abs() < 1e-3, "frame {i}: {shown}");
    }
    assert_eq!(shown, 120.0);
}

#[test]
fn a_placed_assembly_goes_to_its_playback_in_one_step_when_its_hold_ends() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Mover",
        r#"workspace.Gravity = 0
        local p = Instance.new("Part")
        p.Name, p.CanCollide, p.Position = "Mover", false, Vector3.new(0, 50, 0)
        p.Parent = workspace
        p:SetNetworkOwner(nil)
        task.wait(0.5)
        p.AssemblyLinearVelocity = Vector3.new(40, 0, 0)
        task.wait(1)
        p.CFrame += Vector3.new(100, 0, 0)"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    let x = |dm: &DataModel| {
        let w = dm.runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let part = w.dom.find_first_child(ws, "Mover", false)?;
        Some(w.dom.cframe_property(part, "CFrame")?.position.x)
    };
    let mut behind = Vec::new();
    for _ in 0..180 {
        session.step();
        if let (Some(server), Some(client)) = (x(session.server()), x(session.client(0).unwrap()))
            && server > 100.0
        {
            behind.push(server - client);
        }
    }
    let after_the_hold = &behind[18..40];
    assert!(
        after_the_hold.iter().all(|b| (b - 5.84).abs() < 0.8),
        "{behind:?}"
    );
}

#[test]
fn a_joint_a_server_script_turns_leaves_a_clients_copy_playing_behind() {
    for read in [false, true] {
        let server = Server::new(&Options::default()).unwrap();
        add_script(
            &server,
            "ServerScriptService",
            "Rig",
            &format!(
                r#"workspace.Gravity = 0
                local root = Instance.new("Part")
                root.Name = "Root"
                root.CanCollide = false
                root.Position = Vector3.new(0, 50, 0)
                local limb = root:Clone()
                root.Size = Vector3.one * 8
                limb.Name = "Limb"
                local joint = Instance.new("Motor6D")
                joint.Part0, joint.Part1 = root, limb
                joint.C0 = CFrame.new(0, 3, 0)
                joint.Parent = root
                root.Parent = workspace
                limb.Parent = workspace
                root:SetNetworkOwner(nil)
                task.wait(0.5)
                root.AssemblyLinearVelocity = Vector3.new(40, 0, 0)
                local t = 0
                while t < 2 do
                    t += game:GetService("RunService").Heartbeat:Wait()
                    joint.C0 = CFrame.new(0, 3 + math.sin(t * 6), 0)
                    if {read} then local _ = limb.Position end
                end
                root.CFrame += Vector3.new(100, 0, 0)"#
            ),
        );
        let mut server = server;
        server.start();
        let mut session = Session::new(server, Options::default());
        session.join("A", 1).unwrap();
        let x = |dm: &DataModel| {
            let w = dm.runtime().world();
            let ws = w.dom.find_service("Workspace").unwrap();
            let root = w.dom.find_first_child(ws, "Root", false)?;
            Some(w.dom.cframe_property(root, "CFrame")?.position.x)
        };
        let mut shown = Vec::new();
        for _ in 0..240 {
            session.step();
            if let (Some(server), Some(client)) =
                (x(session.server()), x(session.client(0).unwrap()))
            {
                shown.push((server, client));
            }
        }
        let steady: Vec<_> = shown
            .iter()
            .filter(|(server, _)| (20.0..70.0).contains(server))
            .map(|(server, client)| server - client)
            .collect();
        assert!(steady.len() > 30, "read {read}: {shown:?}");
        assert!(
            steady.iter().all(|behind| (behind - 5.84).abs() < 1.0),
            "read {read}: behind the server by {steady:?}"
        );
        let jumps = shown.windows(2).filter(|w| w[1].1 - w[0].1 > 50.0).count();
        assert_eq!(jumps, 1, "read {read}: the teleport, {shown:?}");
    }
}

#[test]
fn a_part_handed_over_keeps_the_velocity_it_was_just_given() {
    let lags = [
        Lag::default(),
        Lag::frames(6, 6),
        Lag::frames(9, 6).spikes(5, 9),
    ];
    for (name, parked) in [("new", 0.0), ("parked", 0.5)] {
        for lag in lags {
            let mut server = Server::new(&Options::default()).unwrap();
            add_script(
                &server,
                "ServerScriptService",
                "Give",
                &format!(
                    r#"workspace.Gravity = 0
                local player = game.Players.PlayerAdded:Wait()
                task.wait(1)
                local p = Instance.new("Part")
                p.Name = "Given"
                p.Position = Vector3.new(0, 60, 8)
                p.Parent = workspace
                p:SetNetworkOwner(nil)
                if {parked} > 0 then task.wait({parked}) end
                p.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
                p:SetNetworkOwner(player)"#
                ),
            );
            server.start();
            let mut session = Delayed::new(server, &[lag]);
            session.join("A", 1);
            session.run(180);
            for (side, model) in [
                ("server", session.server()),
                ("client", session.client(0).unwrap()),
            ] {
                let w = model.runtime().world();
                let ws = w.dom.find_service("Workspace").unwrap();
                let p = w.dom.find_first_child(ws, "Given", false).unwrap();
                let x = w.dom.cframe_property(p, "CFrame").unwrap().position.x;
                assert!(x > 10.0, "{name} {lag:?}: {side} at {x}");
            }
        }
    }
}

#[test]
fn a_velocity_a_server_script_writes_reaches_the_parts_owner() {
    let lags = [
        Lag::default(),
        Lag::frames(6, 6),
        Lag::frames(9, 6).spikes(5, 9),
        Lag::default().replies_before_updates(),
        Lag::frames(6, 6).replies_before_updates(),
    ];
    for (name, cframe) in [
        ("alone", ""),
        ("with the same CFrame", "p.CFrame = p.CFrame"),
    ] {
        for lag in lags {
            let mut server = Server::new(&Options::default()).unwrap();
            add_script(
                &server,
                "ServerScriptService",
                "Turn",
                &format!(
                    r#"workspace.Gravity = 0
                local player = game.Players.PlayerAdded:Wait()
                task.wait(1)
                local p = Instance.new("Part")
                p.Name = "Turned"
                p.Position = Vector3.new(0, 60, 8)
                p.Parent = workspace
                p:SetNetworkOwner(nil)
                p.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
                task.wait(0.5)
                p:SetNetworkOwner(player)
                task.wait(1.5)
                {cframe}
                p.AssemblyLinearVelocity = Vector3.new(-10, 0, 0)"#
                ),
            );
            server.start();
            let mut session = Delayed::new(server, &[lag]);
            session.join("A", 1);
            session.run(360);
            for (side, model) in [
                ("server", session.server()),
                ("client", session.client(0).unwrap()),
            ] {
                let w = model.runtime().world();
                let ws = w.dom.find_service("Workspace").unwrap();
                let p = w.dom.find_first_child(ws, "Turned", false).unwrap();
                let v = w.dom.vector3_property(p, "AssemblyLinearVelocity").unwrap();
                assert!((v.x + 10.0).abs() < 0.1, "{name} {lag:?}: {side} at {v}");
            }
        }
    }
}

#[test]
fn the_server_reads_an_owners_velocity_as_late_as_its_reports_arrive() {
    let turn = "p.AssemblyLinearVelocity = Vector3.new(-10, 0, 0)";
    let kept = format!("p.CFrame = p.CFrame {turn}");
    let placed = format!("p.CFrame += Vector3.new(0, 20, 0) {turn}");
    let kick = "p:ApplyImpulse(Vector3.new(-30 * p.AssemblyMass, 0, 0))";
    let lag = Lag::frames(4, 5);
    for (name, from_owner, action, lag, stale) in [
        ("server write, no delay", false, turn, Lag::default(), 0..=0),
        ("server write", false, turn, lag, 8..=10),
        ("server write, same CFrame", false, &*kept, lag, 8..=10),
        ("server write, new CFrame", false, &*placed, lag, 0..=0),
        ("owner write", true, turn, lag, 4..=6),
        ("owner impulse", true, kick, lag, 4..=6),
    ] {
        let mut server = Server::new(&Options::default()).unwrap();
        add_script(
            &server,
            "ServerScriptService",
            "Give",
            r#"workspace.Gravity = 0
            local player = game.Players.PlayerAdded:Wait()
            task.wait(1)
            local p = Instance.new("Part")
            p.Name = "Turned"
            p.Position = Vector3.new(0, 60, 8)
            p.Parent = workspace
            p:SetNetworkOwner(nil)
            p.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
            task.wait(0.5)
            p:SetNetworkOwner(player)"#,
        );
        server.start();
        let mut session = Delayed::new(server, &[lag]);
        session.join("A", 1);
        session.run(180);
        let model = if from_owner {
            session.client(0).unwrap()
        } else {
            session.server()
        };
        model
            .run_extra_script(&format!("local p = workspace.Turned {action}"))
            .unwrap();
        let read: Vec<f32> = (0..30)
            .map(|_| {
                session.step();
                let w = session.server().runtime().world();
                let ws = w.dom.find_service("Workspace").unwrap();
                let p = w.dom.find_first_child(ws, "Turned", false).unwrap();
                w.dom
                    .vector3_property(p, "AssemblyLinearVelocity")
                    .unwrap()
                    .x
            })
            .collect();
        let held = read.iter().take_while(|&&x| (x - 20.0).abs() < 0.5).count();
        assert!(stale.contains(&held), "{name}: {read:?}");
        assert!(
            read[held..].iter().all(|x| (x + 10.0).abs() < 0.5),
            "{name}: {read:?}"
        );
    }
}
