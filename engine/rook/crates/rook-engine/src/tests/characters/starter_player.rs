//! StarterPlayer's unavailable properties and unlisted ephemeral methods
//! stay denied on server and clients in a two-client session.

use crate::tests::*;

#[test]
fn starter_player_unavailable_members_stay_denied_through_join_and_kick() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local StarterPlayer = game:GetService("StarterPlayer")
        local Players = game:GetService("Players")
        local function check(who)
            local a = pcall(function() return StarterPlayer.EnableDynamicHeads end)
            local b = pcall(function() return StarterPlayer.LoadCharacterLayeredClothing end)
            local c = pcall(function() StarterPlayer.LoadCharacterLayeredClothing = 1 end)
            local d = pcall(function() return StarterPlayer:GetLoadCharacterLayeredClothing() end)
            local e = pcall(function() StarterPlayer:SetLoadCharacterLayeredClothing(1) end)
            local ok, class = pcall(function() return StarterPlayer.ClassName end)
            print(who, a, b, c, d, e, ok, class)
        end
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
        local StarterPlayer = game:GetService("StarterPlayer")
        local me = game.Players.LocalPlayer
        if me.Name == "B" then
            local a = pcall(function() return StarterPlayer.EnableDynamicHeads end)
            local b = pcall(function() return StarterPlayer.LoadCharacterLayeredClothing end)
            local d = pcall(function() return StarterPlayer:GetLoadCharacterLayeredClothing() end)
            local ok, class = pcall(function() return StarterPlayer.ClassName end)
            print("client", a, b, d, ok, class)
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
        "join A false false false false false true StarterPlayer",
        "join B false false false false false true StarterPlayer",
        "leave A false false false false false true StarterPlayer",
        "server false false false false false true StarterPlayer",
        "after false false false false false true StarterPlayer",
    ] {
        assert!(
            log.contains(&line.to_owned()),
            "{line} missing from {log:?}"
        );
    }
    assert!(
        lines(session.client(1).unwrap())
            .contains(&"client false false false true StarterPlayer".to_owned())
    );
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
}
