//! Terrain collision across server, client and reload: edits replicate,
//! rays and characters follow them, and invalid or isolated terrains don't
//! disturb Workspace.

use crate::tests::*;

#[test]
fn terrain_edits_reach_client_rays_and_character_collision() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Terrain",
        r#"
        local t = workspace.Terrain
        game.Players.PlayerAdded:Connect(function(player)
            task.wait(0.2)
            t:FillBlock(CFrame.new(0, 42, 0), Vector3.new(64, 4, 64), Enum.Material.Grass)
            local early = workspace:Raycast(Vector3.new(0, 60, 0), Vector3.new(0, -40, 0))
            print("server same frame", early)
            task.wait(0.05)
            local hit = workspace:Raycast(Vector3.new(0, 60, 0), Vector3.new(0, -40, 0))
            print("server after edit", hit and hit.Material.Name, hit and hit.Position.Y)
        end)
        "#,
    );
    add_local_script(
        &server,
        "TerrainClient",
        r#"
        local rs = game:GetService("RunService")
        local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local r = c:WaitForChild("HumanoidRootPart")
        local before = workspace:Raycast(Vector3.new(0, 60, 0), Vector3.new(0, -40, 0))
        print("client before", before)
        task.wait(0.3)
        local hit = workspace:Raycast(Vector3.new(0, 60, 0), Vector3.new(0, -40, 0))
        print("client after", hit and hit.Instance == workspace.Terrain, hit and hit.Material.Name, hit and hit.Position.Y)
        c:PivotTo(CFrame.new(0, 50, 0))
        for _ = 1, 45 do rs.Heartbeat:Wait() end
        print(("client rest %.3f"):format(r.Position.Y))
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("A", 1).unwrap();
    session.run_for(1.5);
    assert_eq!(
        lines(session.server()),
        ["server same frame nil", "server after edit Grass 46"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "client before nil",
            "client after true Grass 46",
            "client rest 49.000",
        ]
    );
}

#[test]
fn script_shape_casts_skip_terrain_they_start_inside() {
    let probe = |side: &str| {
        format!(
            r#"
        local params = RaycastParams.new()
        local inside = workspace:Spherecast(Vector3.new(0, 42, 0), 1, Vector3.new(0, 40, 0), params)
        local blockInside = workspace:Blockcast(CFrame.new(0, 42, 0), Vector3.new(2, 2, 2), Vector3.new(0, 40, 0), params)
        local fromBelow = workspace:Spherecast(Vector3.new(0, 30, 0), 1, Vector3.new(0, 40, 0), params)
        local fromAbove = workspace:Spherecast(Vector3.new(0, 60, 0), 1, Vector3.new(0, -40, 0), params)
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.CFrame = CFrame.new(0, 42, 0)
        local partInside = workspace:Shapecast(part, Vector3.new(0, 40, 0), params)
        local fromAboveBlock = workspace:Blockcast(CFrame.new(0, 60, 0), Vector3.new(2, 2, 2), Vector3.new(0, -40, 0), params)
        print("{side}",
            inside, blockInside, partInside,
            fromBelow and fromBelow.Instance == workspace.Terrain, fromBelow and fromBelow.Material.Name, fromBelow and string.format("%.3f", fromBelow.Distance), fromBelow and string.format("%.1f", fromBelow.Normal.Y),
            fromAbove and fromAbove.Instance == workspace.Terrain, fromAbove and string.format("%.3f", fromAbove.Distance), fromAbove and string.format("%.1f", fromAbove.Normal.Y),
            fromAboveBlock and string.format("%.3f", fromAboveBlock.Distance))
        "#
        )
    };
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Terrain",
        &format!(
            r#"
        local function run()
            {}
        end
        game.Players.PlayerAdded:Connect(function()
            task.wait(0.1)
            workspace.Terrain:FillBlock(CFrame.new(0, 42, 0), Vector3.new(64, 4, 64), Enum.Material.Grass)
            task.wait(0.05)
            run()
        end)
        "#,
            probe("server")
        ),
    );
    add_local_script(
        &server,
        "Client",
        &format!("task.wait(0.4)\n{}", probe("client")),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("A", 1).unwrap();
    session.run_for(0.6);
    let expected =
        |side: &str| format!("{side} nil nil nil true Grass 7.000 -1.0 true 13.000 1.0 13.000");
    assert_eq!(lines(session.server()), [expected("server")]);
    assert_eq!(lines(session.client(index).unwrap()), [expected("client")]);
}

#[test]
fn water_edits_keep_queries_and_walking_apart() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Water",
        r#"
        local t = workspace.Terrain
        t:FillBlock(CFrame.new(0, 42, 0), Vector3.new(64, 4, 64), Enum.Material.Grass)
        t:FillBlock(CFrame.new(0, 54, 0), Vector3.new(32, 8, 32), Enum.Material.Water)
        "#,
    );
    add_local_script(
        &server,
        "WaterClient",
        r#"
        task.wait(0.3)
        local all = workspace:Raycast(Vector3.new(0, 70, 0), Vector3.new(0, -60, 0))
        print("water", all and all.Material.Name, all and all.Position.Y)
        local params = RaycastParams.new()
        params.IgnoreWater = true
        local dry = workspace:Raycast(Vector3.new(0, 70, 0), Vector3.new(0, -60, 0), params)
        print("dry", dry and dry.Material.Name, dry and dry.Position.Y)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("A", 1).unwrap();
    session.run_for(0.6);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["water Water 58.015625", "dry Grass 46"]
    );
}

#[test]
fn a_box_wedged_in_a_carved_hole_stays_wherever_the_map_stands() {
    for (width, holds) in [(3.95, false), (4.0, true)] {
        for z in [-3000, -2400, -1000] {
            let mut server = Server::new(&Options::default()).unwrap();
            add_script(
                &server,
                "ServerScriptService",
                "S",
                &format!(
                    r#"
                local T = workspace.Terrain
                local O = Vector3.new(-3600, 600, {z})
                T:FillBlock(CFrame.new(O), Vector3.new(64, 8, 64), Enum.Material.Grass)
                local box = Instance.new("Part")
                box.Size = Vector3.new({width}, 2, {width})
                box.Position = O + Vector3.new(-12, 9, 0)
                box.Parent = workspace
                task.wait(2.5)
                T:FillBlock(CFrame.new(O - Vector3.new(12, 0, 0)), Vector3.new(8, 8, 8), Enum.Material.Air)
                task.wait(1.5)
                print(box.Position.Y - O.Y > 0)
                "#
                ),
            );
            server.start();
            let mut session = Session::new(server, Options::default());
            session.join("A", 1).unwrap();
            session.run_for(4.6);
            assert_eq!(
                lines(session.server()),
                [holds.to_string()],
                "{width} at {z}"
            );
        }
    }
}

#[test]
fn a_fill_or_carve_before_heartbeat_reaches_that_frames_rays() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Script",
        r#"
        local rs = game:GetService("RunService")
        local terrain = workspace.Terrain
        local rows = {}
        local function hit(at)
            return workspace:Raycast(at + Vector3.new(0, 30, 0), Vector3.new(0, -40, 0)) ~= nil
        end
        local function enter(phase)
            if phase == "task.wait" then task.wait()
            elseif phase ~= "startup" then rs[phase]:Wait() end
        end
        local phases = { "startup", "Heartbeat", "Stepped", "PreSimulation", "PostSimulation", "task.wait" }
        for n, phase in phases do
            enter(phase)
            local at = Vector3.new(n * 100, 80, 0)
            local seen = { phase }
            for _, material in { Enum.Material.Grass, Enum.Material.Air } do
                if material == Enum.Material.Air and phase ~= "startup" then enter(phase) end
                terrain:FillBlock(CFrame.new(at), Vector3.new(64, 8, 32), material)
                table.insert(seen, tostring(hit(at)))
                rs.Heartbeat:Wait()
                table.insert(seen, tostring(hit(at)))
            end
            table.insert(rows, table.concat(seen, " "))
        end
        local beats, runs, at = 0, 0, {}
        rs.Heartbeat:Connect(function() beats += 1 end)
        task.wait()
        task.spawn(function()
            task.wait()
            table.insert(at, beats)
            task.wait()
            runs += 1
            table.insert(at, beats)
        end)
        task.wait(0.2)
        table.insert(rows, "nested " .. runs .. " " .. at[2] - at[1])
        for _, row in rows do print(row) end
        "#,
    );
    server.start();
    server.run_for(1.0);
    assert_eq!(
        lines(&server),
        [
            "startup false true true false",
            "Heartbeat false true true false",
            "Stepped false true true false",
            "PreSimulation false true true false",
            "PostSimulation false true true false",
            "task.wait false true true false",
            "nested 1 1",
        ]
    );
}

#[test]
fn edits_on_both_sides_of_heartbeat_end_as_the_last_one() {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Script",
        r#"
        local rs = game:GetService("RunService")
        local terrain = workspace.Terrain
        local first, second = Vector3.new(20, 82, 20), Vector3.new(52, 82, 20)
        local function block(at, material)
            terrain:FillBlock(CFrame.new(at), Vector3.new(16, 4, 16), material)
        end
        local function hits(label)
            local function hit(at)
                return workspace:Raycast(at + Vector3.new(0, 30, 0), Vector3.new(0, -40, 0)) ~= nil
            end
            print(label, hit(first), hit(second))
        end
        game.Players.PlayerAdded:Connect(function()
            task.wait(0.2)
            block(first, Enum.Material.Grass)
            rs.Heartbeat:Wait()
            hits("published")
            block(first, Enum.Material.Air)
            block(second, Enum.Material.Grass)
            hits("same line")
            rs.Heartbeat:Wait()
            hits("next")
        end)
        "#,
    );
    add_local_script(
        &server,
        "TerrainClient",
        r#"
        task.wait(1)
        local function hit(x)
            return workspace:Raycast(Vector3.new(x, 112, 20), Vector3.new(0, -40, 0)) ~= nil
        end
        print("client", hit(20), hit(52))
        "#,
    );
    let mut session = Session::new(server, Options::default());
    session.server_mut().start();
    let index = session.join("A", 1).unwrap();
    session.run_for(2.0);
    assert_eq!(
        lines(session.server()),
        [
            "published true false",
            "same line true false",
            "next false true",
        ]
    );
    assert_eq!(lines(session.client(index).unwrap()), ["client false true"]);
}
