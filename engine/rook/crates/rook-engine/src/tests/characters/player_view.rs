//! PlayerViewService in a two-client session: device camera CFrames read
//! identity before and after a player is removed (creator-docs).

use crate::tests::*;

#[test]
fn player_view_service_answers_on_server_and_both_clients_through_removal() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local view = game:GetService("PlayerViewService")
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            local ok, cf = pcall(function() return view:GetDeviceCameraCFrame(p) end)
            print("server join", p.Name, ok, cf == CFrame.new())
        end)
        Players.PlayerRemoving:Connect(function(p) print("server leave", p.Name) end)
        task.wait(0.2)
        Players.A:Kick("bye")
        task.wait(0.3)
        print("server after", #Players:GetPlayers(), view:GetDeviceCameraCFrame() == CFrame.new())
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local view = game:GetService("PlayerViewService")
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        if me.Name == "B" then
            local c = me.Character or me.CharacterAdded:Wait()
            print("B view", c.Parent == workspace, view:GetDeviceCameraCFrame(me) == CFrame.new())
            task.wait(0.7)
            print("B after", Players:FindFirstChild("A") == nil, view:GetDeviceCameraCFrame(me) == CFrame.new())
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(1.0);
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"server join A true true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server join B true true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server leave A".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server after 1 true".to_owned()),
        "{server_log:?}"
    );
    assert_eq!(
        lines(session.client(1).unwrap()),
        ["B view true true", "B after true true"]
    );
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
}
