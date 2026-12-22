use crate::tests::*;

#[test]
fn every_side_reads_the_same_player_users() {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let read = r#"
        for _, name in {"A", "B"} do
            local player = game.Players:WaitForChild(name)
            local user = player.User
            print(name, typeof(user), user.Id == player.UserId, user.Id, user == User.fromId(user.Id))
        end
        print(game.Players.A.User == game.Players.B.User, (pcall(function()
            game.Players.A.User = game.Players.B.User
        end)))
    "#;
    add_script(&server, "ServerScriptService", "Read", read);
    add_local_script(&server, "Read", read);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 11).unwrap();
    session.join("B", 22).unwrap();
    session.run_for(1.0);
    let expected = ["A User true 11 true", "B User true 22 true", "false false"];
    assert_eq!(lines(session.server()), expected);
    for client in 0..2 {
        assert_eq!(lines(session.client(client).unwrap()), expected);
    }
}

#[test]
fn a_user_sent_through_a_remote_arrives_as_nil() {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Send",
        r#"
        local remote = Instance.new("RemoteEvent")
        remote.Name = "UserRemote"
        remote.Parent = game.ReplicatedStorage
        remote.OnServerEvent:Connect(function(player, value, id)
            print("server", typeof(value), id == player.UserId)
            remote:FireClient(player, player.User, player.User.Id)
        end)
        "#,
    );
    add_local_script(
        &server,
        "Send",
        r#"
        local player = game.Players.LocalPlayer
        local remote = game.ReplicatedStorage:WaitForChild("UserRemote")
        remote.OnClientEvent:Connect(function(value, id)
            print("client", typeof(value), id == player.UserId)
        end)
        remote:FireServer(player.User, player.User.Id)
        "#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 11).unwrap();
    session.run_for(1.0);
    assert_eq!(lines(session.server()), ["server nil true"]);
    assert_eq!(lines(session.client(0).unwrap()), ["client nil true"]);
}
