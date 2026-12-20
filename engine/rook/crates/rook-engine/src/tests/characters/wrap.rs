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
