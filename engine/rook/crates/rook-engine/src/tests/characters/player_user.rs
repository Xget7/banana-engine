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
fn a_user_sent_through_a_remote_arrives_whole_and_only_where_it_is_sent() {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Send",
        r#"
        local event = Instance.new("RemoteEvent")
        event.Name = "UserEvent"
        event.Parent = game.ReplicatedStorage
        local ask = Instance.new("RemoteFunction")
        ask.Name = "UserAsk"
        ask.Parent = game.ReplicatedStorage
        event.OnServerEvent:Connect(function(sender, own, peer, zero, nested)
            local other = game.Players.B.User
            print(sender.Name, typeof(own), own == sender.User, peer == other, zero == User.fromId(0), nested.list[1] == other)
            local far = nested.list[2]
            print(far.Id, far.DomainType.Name, far.DomainId, tostring(far))
            event:FireClient(sender, sender.User, other, { list = { other } })
        end)
        ask.OnServerInvoke = function(sender, value)
            print(sender.Name, value == game.Players.B.User)
            return game.Players.B.User
        end
        "#,
    );
    add_local_script(
        &server,
        "Send",
        r#"
        local player = game.Players.LocalPlayer
        local event = game.ReplicatedStorage:WaitForChild("UserEvent")
        local ask = game.ReplicatedStorage:WaitForChild("UserAsk")
        local peer = game.Players:WaitForChild("B").User
        event.OnClientEvent:Connect(function(own, other, nested)
            print(player.Name, typeof(own), own == player.User, other == peer, nested.list[1] == peer)
        end)
        if player.Name == "A" then
            event:FireServer(player.User, peer, User.fromId(0), { list = { peer, User.fromString("U1.AwAAAAAAAAAHAAAAAAAAACo") } })
            print("answer", ask:InvokeServer(peer) == peer)
        end
        "#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 11).unwrap();
    session.join("B", 22).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        [
            "A User true true true true",
            "42 OAuth 7 U1.AwAAAAAAAAAHAAAAAAAAACo",
            "A true"
        ]
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["A User true true true", "answer true"]
    );
    assert!(lines(session.client(1).unwrap()).is_empty());
}
