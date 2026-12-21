//! WrapLayer unavailable and unlisted properties stay denied on server
//! and clients through a two-client join and kick (creator-docs WrapLayer).

use crate::tests::*;

#[test]
fn wrap_layer_denials_hold_on_server_and_two_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local mesh = Instance.new("MeshPart")
        mesh.Name = "Mesh"
        mesh.Parent = workspace
        local layer = Instance.new("WrapLayer")
        layer.Name = "Layer"
        layer.Parent = mesh
        local function check(who)
            local color = pcall(function() return layer.Color end)
            local debugMode = pcall(function() return layer.DebugMode end)
            local fitting = pcall(function() return layer.NonUniformScaleContent end)
            local uniform = pcall(function() return layer.UniformScaleContent end)
            print(who, color, debugMode, fitting, uniform)
        end
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p) check("join " .. p.Name) end)
        Players.PlayerRemoving:Connect(function(p) check("leave " .. p.Name) end)
        task.wait(0.2)
        check("server")
        Players.A:Kick("bye")
        task.wait(0.3)
        check("after")
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local me = game.Players.LocalPlayer
        if me.Name == "B" then
            local layer = workspace:WaitForChild("Mesh"):WaitForChild("Layer")
            local color = pcall(function() return layer.Color end)
            local rotate = pcall(function() layer.RotateUniformScaleContent = Content.fromUri("rbxassetid://1") end)
            print("client", color, rotate, layer.ClassName)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(1.0);
    let log = lines(session.server());
    for line in [
        "join A false false false false",
        "join B false false false false",
        "leave A false false false false",
        "server false false false false",
        "after false false false false",
    ] {
        assert!(
            log.contains(&line.to_owned()),
            "{line} missing from {log:?}"
        );
    }
    assert!(lines(session.client(1).unwrap()).contains(&"client false false WrapLayer".to_owned()));
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
}

#[test]
fn wrap_deformer_and_target_lifecycle_on_server_and_two_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local body = Instance.new("MeshPart")
        body.Name = "WrapBody"
        body.Parent = workspace
        local target = Instance.new("WrapTarget")
        target.Name = "Target"
        target.Parent = body
        local deformer = Instance.new("WrapDeformer")
        deformer.Name = "Deformer"
        deformer.Parent = body
        local function check(who, tag)
            local mesh = pcall(function() return deformer:CreateEditableMeshAsync() end)
            local texture = pcall(function() return target:CreateTextureInCageSpaceAsync(Instance.new("Part")) end)
            print(who, tag, mesh, texture)
        end
        Players.PlayerAdded:Connect(function(p) check("join", p.Name) end)
        Players.PlayerRemoving:Connect(function(p) check("leave", p.Name) end)
        task.wait(0.2)
        check("server", "spawn")
        local other = Instance.new("MeshPart")
        other.Name = "OtherBody"
        other.Parent = workspace
        deformer.Parent = other
        target.Parent = other
        task.wait(0.1)
        print("server", "moved", other:FindFirstChild("Deformer") ~= nil)
        deformer:Destroy()
        task.wait(0.1)
        print("server", "dead", other:FindFirstChild("Deformer") == nil)
        local again = Instance.new("WrapDeformer")
        again.Name = "Deformer"
        again.Parent = other
        task.wait(0.1)
        print("server", "respawn", other:FindFirstChild("Deformer") ~= nil)
        Players.A:Kick("bye")
        task.wait(0.3)
        print("server", "end", #Players:GetPlayers())
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local me = game.Players.LocalPlayer
        local other = workspace:WaitForChild("OtherBody")
        local again = other:WaitForChild("Deformer")
        local target = other:WaitForChild("Target")
        local mesh = pcall(function() return again:CreateEditableMeshAsync() end)
        local texture = pcall(function() return target:CreateTextureInCageSpaceAsync(Instance.new("Part")) end)
        print("client", me.Name, again.ClassName, target.ClassName, mesh, texture)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(1.5);
    let log = lines(session.server());
    for line in [
        "join A false false",
        "join B false false",
        "server spawn false false",
        "server moved true",
        "server dead true",
        "server respawn true",
        "leave A false false",
        "server end 1",
    ] {
        assert!(
            log.contains(&line.to_owned()),
            "{line} missing from {log:?}"
        );
    }
    let client = lines(session.client(1).unwrap());
    assert!(
        client.contains(&"client B WrapDeformer WrapTarget false false".to_owned()),
        "{client:?}"
    );
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
}
