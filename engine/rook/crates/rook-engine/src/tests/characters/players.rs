//! Player and TeleportService members a place calls about its players
//! (creator-docs Player, TeleportService).

use crate::session::host::PlayerExitReason;
use crate::tests::*;

fn player_names(dm: &DataModel) -> Vec<String> {
    let w = dm.runtime().world();
    let Some(players) = w.dom.find_service("Players") else {
        return Vec::new();
    };
    let mut names: Vec<String> = (w.dom.children(players).iter())
        .map(|&p| w.dom.name(p).to_owned())
        .collect();
    names.sort();
    names
}

/// `DistanceFromCharacter` measures from the character's Head, and reads 0
/// for a player with no character (creator-docs Player:DistanceFromCharacter).
/// A character without a Head also reads 0 (Inference, not measured).
#[test]
fn distance_from_character_measures_from_the_head() {
    let setup = r#"game.Players.CharacterAutoLoads = false
        game.Players.PlayerAdded:Connect(function(p)
            print("none", p:DistanceFromCharacter(Vector3.new(1, 2, 3)))
            p:LoadCharacter()
            local head = p.Character:WaitForChild("Head")
            print("head", p:DistanceFromCharacter(head.Position + Vector3.new(3, 4, 0)))
            print("type", typeof(p:DistanceFromCharacter(Vector3.zero)))
            head:Destroy()
            print("headless", p:DistanceFromCharacter(Vector3.new(1, 2, 3)))
            print("bad", (pcall(p.DistanceFromCharacter, p, "x")))
        end)
        "#;
    let session = session_with(setup, &["A"], 0.5, &Options::default());
    assert_eq!(
        lines(session.server()),
        ["none 0", "head 5", "type number", "headless 0", "bad false"]
    );
}

/// A player who didn't arrive by teleport has no teleport data and no
/// arriving loading screen (creator-docs TeleportService, whose sample
/// prints `nil` for a player who joined directly).
#[test]
fn a_direct_join_arrives_without_teleport_data() {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_local_script(
        &server,
        "Arrive",
        r#"local TeleportService = game:GetService("TeleportService")
        print("data", TeleportService:GetLocalPlayerTeleportData())
        print("gui", TeleportService:GetArrivingTeleportGui())"#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(lines(session.client(0).unwrap()), ["data nil", "gui nil"]);
}

/// A server script kicks one of two players: the targeted player and their
/// character are removed from the server and every client, both removals fire
/// in order before the objects go, the remaining client keeps working, and a
/// repeated call on the stale Player does nothing.
#[test]
fn server_kick_removes_player_and_signals_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local oldA
        Players.PlayerAdded:Connect(function(p)
            print("server join", p.Name, p.UserId, p.Parent == Players)
            if p.Name == "A" then oldA = p end
            p.CharacterAdded:Connect(function(c)
                print("server char+", p.Name, c.Name, c == p.Character)
            end)
            p.CharacterRemoving:Connect(function(c)
                print("server char-", p.Name, c.Name, c.Parent == workspace, c == p.Character, p.Parent == Players)
            end)
        end)
        Players.PlayerRemoving:Connect(function(p, reason)
            local listed = false
            for _, q in Players:GetPlayers() do
                if q == p then listed = true end
            end
            print("server leave", p.Name, reason.Name, listed, p.Parent == Players, p.Character ~= nil)
        end)
        task.wait(0.2)
        print("server before kick", #Players:GetPlayers())
        local badOk, badErr = pcall(function() Players.B:Kick({}) end)
        print("server bad", badOk, string.find(tostring(badErr), "string expected, got table", 1, true) ~= nil)
        local ok, err = pcall(function() Players.A:Kick("custom reason") end)
        local okAgain, errAgain = pcall(function() Players.A:Kick("second reason") end)
        print("server kick", ok, err, okAgain, errAgain, #Players:GetPlayers())
        task.wait(0.2)
        print("server after kick", #Players:GetPlayers(), Players:FindFirstChild("A") == nil, Players:FindFirstChild("B") ~= nil)
        local ok2, err2 = pcall(function() oldA:Kick("again") end)
        print("server repeat", ok2, err2, #Players:GetPlayers())
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        if me.Name == "A" then
            Players.PlayerRemoving:Connect(function(p, reason)
                local listed = false
                for _, q in Players:GetPlayers() do
                    if q == p then listed = true end
                end
                print("client A leave", p.Name, reason.Name, p == me, listed, p.Parent == Players, p.Character ~= nil)
            end)
            me.CharacterRemoving:Connect(function(c)
                print("client A char-", c.Name, c.Parent == workspace, c == me.Character, me.Parent == Players)
            end)
        else
            local a = Players:WaitForChild("A")
            Players.PlayerRemoving:Connect(function(p, reason)
                print("client B leave", p.Name, reason.Name, p.Parent == Players, p.Character ~= nil)
            end)
            a.CharacterRemoving:Connect(function(c)
                print("client B char-", c.Name, c.Parent == workspace, c == a.Character, a.Parent == Players)
            end)
            task.wait(0.9)
            print("client B after", Players:FindFirstChild("A") == nil, Players:FindFirstChild("B") ~= nil)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.1);
    let a_player = session.player(0).unwrap();
    let (a_char, _) = character(session.server(), "A");
    let b_player = session.player(1).unwrap();
    let (b_char, _) = character(session.server(), "B");
    session.run_for(1.0);

    let server_log = lines(session.server());
    for line in [
        "server join A 1 true",
        "server join B 2 true",
        "server char+ A A true",
        "server char+ B B true",
        "server before kick 2",
        "server bad false true",
        "server kick true nil true nil 2",
        "server leave A CreatorKick true true true",
        "server char- A A true true true",
        "server after kick 1 true true",
        "server repeat true nil 1",
    ] {
        assert!(
            server_log.iter().any(|l| l == line),
            "{line} not in {server_log:?}"
        );
    }
    let leave_at = server_log
        .iter()
        .position(|l| l == "server leave A CreatorKick true true true")
        .unwrap();
    let char_at = server_log
        .iter()
        .position(|l| l == "server char- A A true true true")
        .unwrap();
    assert!(leave_at < char_at, "{server_log:?}");
    assert_eq!(
        server_log
            .iter()
            .filter(|l| l.starts_with("server leave "))
            .count(),
        1,
        "{server_log:?}"
    );
    assert_eq!(
        server_log
            .iter()
            .filter(|l| l.starts_with("server char- "))
            .count(),
        1,
        "{server_log:?}"
    );

    let b_log = lines(session.client(1).unwrap());
    assert!(
        b_log.contains(&"client B leave A CreatorKick true true".to_owned()),
        "{b_log:?}"
    );
    assert!(
        b_log.contains(&"client B char- A true true true".to_owned()),
        "{b_log:?}"
    );
    assert!(
        b_log.contains(&"client B after true true".to_owned()),
        "{b_log:?}"
    );
    let b_leave = b_log
        .iter()
        .position(|l| l == "client B leave A CreatorKick true true")
        .unwrap();
    let b_char_at = b_log
        .iter()
        .position(|l| l == "client B char- A true true true")
        .unwrap();
    assert!(b_leave < b_char_at, "{b_log:?}");

    let a_log = lines(session.client(0).unwrap());
    assert!(
        a_log.contains(&"client A leave A CreatorKick true true true true".to_owned()),
        "{a_log:?}"
    );
    assert!(
        a_log.contains(&"client A char- A true true true".to_owned()),
        "{a_log:?}"
    );
    let a_leave = a_log
        .iter()
        .position(|l| l == "client A leave A CreatorKick true true true true")
        .unwrap();
    let a_char_at = a_log
        .iter()
        .position(|l| l == "client A char- A true true true")
        .unwrap();
    assert!(a_leave < a_char_at, "{a_log:?}");

    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
    assert_eq!(session.player(0), None);
    assert_eq!(session.player(1), Some(b_player));
    assert!(!session.kick(0, Some("no")));
    let notice = session.disconnect_notice(0).unwrap();
    assert_eq!(notice.reason, PlayerExitReason::CreatorKick);
    assert_eq!(notice.message.as_deref(), Some("custom reason"));
    assert!(session.disconnect_notice(1).is_none());

    let w = session.server().runtime().world();
    assert!(w.dom.is_destroyed(a_player));
    assert!(w.dom.is_destroyed(a_char));
    assert!(!w.dom.is_destroyed(b_player));
    assert!(!w.dom.is_destroyed(b_char));
    assert_eq!(w.dom.parent(a_player), None);
    assert_eq!(w.dom.parent(a_char), None);
    assert_eq!(player_names(session.server()), ["B"]);
    assert_eq!(
        session
            .client(0)
            .unwrap()
            .runtime()
            .world()
            .dom
            .local_player(),
        None
    );
    assert_eq!(player_names(session.client(0).unwrap()), ["B"]);
    assert_eq!(player_names(session.client(1).unwrap()), ["B"]);
}

/// Client scripts may only kick their own LocalPlayer. Another player's Kick
/// raises and leaves them connected; the local player's own Kick reaches the
/// server as a CreatorKick, and a bad message argument is refused.
#[test]
fn client_kick_authorizes_only_the_local_player() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p) print("join", p.Name) end)
        Players.PlayerRemoving:Connect(function(p, reason) print("leave", p.Name, reason.Name) end)
        task.wait(0.05)
        local ok, err = pcall(function() Players.B:Kick({}) end)
        print("bad arg", ok, string.find(tostring(err), "string expected, got table", 1, true) ~= nil)
        task.wait(0.55)
        print("after", #Players:GetPlayers())
        "#,
    );
    add_local_script(
        &server,
        "Try",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        if me.Name == "A" then
            local other = Players:WaitForChild("B")
            local ok, err = pcall(function() other:Kick("nope") end)
            print("A other denied", ok, string.find(tostring(err), "local player", 1, true) ~= nil)
            task.wait(0.05)
            local ok2, err2 = pcall(function() me:Kick("self request") end)
            print("A self queued", ok2, err2)
            task.wait(0.1)
            print("A ghost")
        elseif me.Name == "B" then
            Players.PlayerRemoving:Connect(function(p, reason)
                print("B saw leave", p.Name, reason.Name, p.Parent == Players)
            end)
            task.wait(0.8)
            print("B alive", Players:FindFirstChild("A") == nil, Players:FindFirstChild("B") ~= nil, me == Players.LocalPlayer)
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
        server_log.contains(&"bad arg false true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"leave A CreatorKick".to_owned()),
        "{server_log:?}"
    );
    assert!(server_log.contains(&"after 1".to_owned()), "{server_log:?}");
    assert_eq!(
        server_log
            .iter()
            .filter(|l| l.starts_with("leave "))
            .count(),
        1,
        "{server_log:?}"
    );
    let a_log = lines(session.client(0).unwrap());
    assert!(
        a_log.contains(&"A other denied false true".to_owned()),
        "{a_log:?}"
    );
    assert!(
        a_log.contains(&"A self queued true nil".to_owned()),
        "{a_log:?}"
    );
    assert!(!a_log.contains(&"A ghost".to_owned()), "{a_log:?}");
    let b_log = lines(session.client(1).unwrap());
    assert!(
        b_log.contains(&"B saw leave A CreatorKick true".to_owned()),
        "{b_log:?}"
    );
    assert!(
        b_log.contains(&"B alive true true true".to_owned()),
        "{b_log:?}"
    );
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
    let notice = session.disconnect_notice(0).unwrap();
    assert_eq!(notice.reason, PlayerExitReason::CreatorKick);
    assert_eq!(notice.message.as_deref(), Some("self request"));
    assert_eq!(player_names(session.server()), ["B"]);
    assert_eq!(
        session
            .client(0)
            .unwrap()
            .runtime()
            .world()
            .dom
            .local_player(),
        None
    );
    assert_eq!(player_names(session.client(1).unwrap()), ["B"]);
}

/// A kicked client stops simulating and stops sending input/scripts, while the
/// other client keeps playing. Rejoining uses the same name and user id with a
/// fresh Player and a new stable client index; a late client sees only the
/// current players.
#[test]
fn leaving_client_stops_and_rejoin_or_late_join_stays_isolated() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(400, 2, 400)
        floor.Position = Vector3.new(0, -1, 0)
        floor.Parent = workspace
        local ping = Instance.new("RemoteEvent")
        ping.Name = "Ping"
        ping.Parent = game:GetService("ReplicatedStorage")
        ping.OnServerEvent:Connect(function(p, msg) print("ping", p.Name, msg) end)
        local aJoins = 0
        Players.PlayerAdded:Connect(function(p)
            if p.Name == "A" then
                aJoins += 1
                p:SetAttribute("AJoin", aJoins)
            end
            print("join", p.Name, p.UserId)
        end)
        Players.PlayerRemoving:Connect(function(p, reason) print("leave", p.Name, reason.Name) end)
        task.wait(0.5)
        Players.A:Kick("isolation test")
        task.wait(0.4)
        local b = Players:FindFirstChild("B")
        print("after", #Players:GetPlayers(), b ~= nil, b and b.Character ~= nil)
        if b and b.Character then
            local root = b.Character:FindFirstChild("HumanoidRootPart")
            print("B owner", root ~= nil and root:GetNetworkOwner() == b)
        end
        "#,
    );
    add_local_script(
        &server,
        "Client",
        r#"
        local Players = game:GetService("Players")
        local RunService = game:GetService("RunService")
        local me = Players.LocalPlayer
        local c = me.Character or me.CharacterAdded:Wait()
        local root = c:WaitForChild("HumanoidRootPart")
        local frames = 0
        RunService.Heartbeat:Connect(function() frames += 1 end)
        if me.Name == "A" then
            local n = me:GetAttribute("AJoin")
            task.wait(0.3)
            print("A client", n, frames > 0, root ~= nil)
            task.wait(0.5)
            print("A later", n)
        elseif me.Name == "B" then
            task.wait(0.8)
            print("B alive", frames > 20, Players:FindFirstChild("B") ~= nil, me == Players.LocalPlayer)
            local ping = game:GetService("ReplicatedStorage"):WaitForChild("Ping")
            ping:FireServer("still here")
        elseif me.Name == "Late" then
            task.wait(0.1)
            local names = {}
            for _, p in Players:GetPlayers() do table.insert(names, p.Name) end
            table.sort(names)
            print("late sees", #names, table.concat(names, ","))
            local ping = game:GetService("ReplicatedStorage"):WaitForChild("Ping")
            ping:FireServer("late hello")
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.1);
    let a_player = session.player(0).unwrap();
    let (a_char, _) = character(session.server(), "A");
    let b_player = session.player(1).unwrap();
    let (b_char, _) = character(session.server(), "B");
    session.run_for(1.0);

    let server_log = lines(session.server());
    assert_eq!(
        server_log
            .iter()
            .filter(|l| *l == "leave A CreatorKick")
            .count(),
        1,
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"ping B still here".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"after 1 true true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"B owner true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        !server_log.contains(&"ping A ghost".to_owned()),
        "{server_log:?}"
    );

    let b_log = lines(session.client(1).unwrap());
    assert!(
        b_log.contains(&"B alive true true true".to_owned()),
        "{b_log:?}"
    );
    let a_log = lines(session.client(0).unwrap());
    assert!(
        a_log.contains(&"A client 1 true true".to_owned()),
        "{a_log:?}"
    );
    assert!(!a_log.contains(&"A later 1".to_owned()), "{a_log:?}");

    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
    assert_eq!(session.player(0), None);
    assert_eq!(session.player(1), Some(b_player));
    let notice = session.disconnect_notice(0).unwrap().clone();
    assert_eq!(notice.reason, PlayerExitReason::CreatorKick);
    assert_eq!(notice.message.as_deref(), Some("isolation test"));
    assert_eq!(player_names(session.server()), ["B"]);
    assert_eq!(player_names(session.client(0).unwrap()), ["B"]);
    assert_eq!(player_names(session.client(1).unwrap()), ["B"]);
    {
        let w = session.client(0).unwrap().runtime().world();
        let players = w.dom.find_service("Players").unwrap();
        assert_eq!(w.dom.children(players).len(), 1);
        assert_eq!(w.dom.local_player(), None);
    }
    {
        let w = session.server().runtime().world();
        assert!(w.dom.is_destroyed(a_player));
        assert!(w.dom.is_destroyed(a_char));
        assert!(!w.dom.is_destroyed(b_player));
        assert!(!w.dom.is_destroyed(b_char));
    }

    let a_time = session.client(0).unwrap().now();
    let b_time = session.client(1).unwrap().now();
    session.input(
        0,
        InputEvent::Key {
            code: "W".into(),
            down: true,
        },
    );
    assert!(
        session
            .client(0)
            .unwrap()
            .runtime()
            .world()
            .input
            .keys
            .is_empty()
    );
    session.run_for(0.2);
    assert_eq!(session.client(0).unwrap().now(), a_time);
    assert!(session.client(1).unwrap().now() > b_time);

    let a2 = session.join("A", 1).unwrap();
    assert_eq!(a2, 2);
    assert_eq!(session.player(1), Some(b_player));
    assert!(session.is_connected(a2));
    let late = session.join("Late", 3).unwrap();
    assert_eq!(late, 3);
    let a2_player = session.player(a2).unwrap();
    assert_ne!(a2_player, a_player);
    session.run_for(1.0);

    let server_log = lines(session.server());
    assert_eq!(
        server_log
            .iter()
            .filter(|l| l.starts_with("join A "))
            .count(),
        1,
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"join A 1".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"join Late 3".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"ping Late late hello".to_owned()),
        "{server_log:?}"
    );
    assert_eq!(
        server_log
            .iter()
            .filter(|l| *l == "leave A CreatorKick")
            .count(),
        0,
        "{server_log:?}"
    );
    let a2_log = lines(session.client(a2).unwrap());
    assert!(a2_log.contains(&"A later 2".to_owned()), "{a2_log:?}");
    let late_log = lines(session.client(late).unwrap());
    assert!(
        late_log.contains(&"late sees 3 A,B,Late".to_owned()),
        "{late_log:?}"
    );
    assert_eq!(session.client(0).unwrap().now(), a_time);
    assert_eq!(player_names(session.client(0).unwrap()), ["B"]);
    assert_eq!(player_names(session.client(1).unwrap()), ["A", "B", "Late"]);
    assert_eq!(
        player_names(session.client(late).unwrap()),
        ["A", "B", "Late"]
    );
    assert_eq!(
        player_names(session.client(a2).unwrap()),
        ["A", "B", "Late"]
    );
    assert_eq!(player_names(session.server()), ["A", "B", "Late"]);
    let w = session.server().runtime().world();
    let a2_char = w.dom.ref_property(a2_player, "Character").unwrap();
    assert!(!w.dom.is_destroyed(a2_player));
    assert!(!w.dom.is_destroyed(a2_char));
    assert!(w.dom.is_destroyed(a_player));
    assert!(w.dom.is_destroyed(a_char));
}

/// A lost connection through the host API uses reason Unknown, is idempotent,
/// and a kick message over 500 bytes is discarded for the default notice while
/// one of exactly 500 bytes is kept.
#[test]
fn host_leave_and_kick_message_limits() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Watch",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerRemoving:Connect(function(p, reason) print("server leave", p.Name, reason.Name) end)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerRemoving:Connect(function(p, reason) print("client leave", p.Name, reason.Name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.1);
    assert!(session.leave(0));
    assert!(!session.leave(0));
    session.run_for(0.1);
    assert_eq!(lines(session.server()), ["server leave A Unknown"]);
    assert_eq!(
        lines(session.client(1).unwrap()),
        ["client leave A Unknown"]
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["client leave A Unknown"]
    );
    assert_eq!(
        session.disconnect_notice(0).unwrap().reason,
        PlayerExitReason::Unknown
    );
    assert_eq!(session.disconnect_notice(0).unwrap().message, None);
    assert!(session.is_connected(1));

    let long = "x".repeat(501);
    assert!(session.kick(1, Some(&long)));
    assert!(!session.kick(1, Some("no")));
    session.run_for(0.1);
    assert_eq!(lines(session.server()), ["server leave B CreatorKick"]);
    assert_eq!(
        lines(session.client(1).unwrap()),
        ["client leave B CreatorKick"]
    );
    assert_eq!(
        session.disconnect_notice(1).unwrap().reason,
        PlayerExitReason::CreatorKick
    );
    assert_eq!(session.disconnect_notice(1).unwrap().message, None);
    assert_eq!(player_names(session.server()), Vec::<String>::new());
    assert_eq!(player_names(session.client(0).unwrap()), ["B"]);
    assert_eq!(
        player_names(session.client(1).unwrap()),
        Vec::<String>::new()
    );

    let c = session.join("C", 3).unwrap();
    session.run_for(0.05);
    let exact = "y".repeat(500);
    assert!(session.kick(c, Some(&exact)));
    session.run_for(0.1);
    assert_eq!(lines(session.server()), ["server leave C CreatorKick"]);
    assert_eq!(
        session.disconnect_notice(c).unwrap().message.as_deref(),
        Some(exact.as_str())
    );
}

/// A kick issued in PlayerAdded removes the player before the pending first
/// spawn: no character is ever spawned or reported removing.
#[test]
fn early_kick_does_not_leave_a_pending_spawn() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            print("join", p.Name)
            p.CharacterAdded:Connect(function(c) print("char+", p.Name) end)
            p.CharacterRemoving:Connect(function(c) print("char-", p.Name) end)
            if p.Name == "A" then p:Kick("early") end
        end)
        Players.PlayerRemoving:Connect(function(p, reason) print("leave", p.Name, reason.Name) end)
        task.wait(0.2)
        print("players", #Players:GetPlayers())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.server()),
        ["join A", "leave A CreatorKick", "players 0"]
    );
    assert!(!session.is_connected(0));
    let notice = session.disconnect_notice(0).unwrap();
    assert_eq!(notice.reason, PlayerExitReason::CreatorKick);
    assert_eq!(notice.message.as_deref(), Some("early"));
    assert_eq!(player_names(session.server()), Vec::<String>::new());
    assert_eq!(
        player_names(session.client(0).unwrap()),
        Vec::<String>::new()
    );
    {
        let w = session.server().runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        assert!(w.dom.find_first_child(ws, "A", false).is_none());
    }
    assert_eq!(
        session
            .client(0)
            .unwrap()
            .runtime()
            .world()
            .dom
            .local_player(),
        None
    );
}

/// A kick while the player's dead character waits to respawn cancels the
/// respawn: Died and PlayerRemoving each fire once, with no ghost character.
#[test]
fn kick_while_waiting_to_respawn_cancels_it() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.RespawnTime = 1
        Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                print("char+", p.Name)
                c:WaitForChild("Humanoid").Died:Connect(function() print("died", p.Name) end)
            end)
            p.CharacterRemoving:Connect(function(c) print("char-", p.Name) end)
        end)
        Players.PlayerRemoving:Connect(function(p, reason) print("leave", p.Name, reason.Name) end)
        task.wait(0.3)
        Players.A.Character.Humanoid.Health = 0
        task.wait(0.3)
        Players.A:Kick("gone")
        task.wait(1.5)
        print("players", #Players:GetPlayers(), Players:FindFirstChild("A") == nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(2.2);
    let log = lines(session.server());
    assert_eq!(log.iter().filter(|l| *l == "char+ A").count(), 1, "{log:?}");
    assert_eq!(log.iter().filter(|l| *l == "died A").count(), 1, "{log:?}");
    assert_eq!(log.iter().filter(|l| *l == "char- A").count(), 1, "{log:?}");
    assert_eq!(
        log.iter().filter(|l| *l == "leave A CreatorKick").count(),
        1,
        "{log:?}"
    );
    assert!(log.contains(&"players 0 true".to_owned()), "{log:?}");
    let leave = log
        .iter()
        .position(|l| *l == "leave A CreatorKick")
        .unwrap();
    let last_char = log.iter().rposition(|l| *l == "char+ A").unwrap();
    assert!(leave > last_char, "{log:?}");
    assert_eq!(player_names(session.server()), Vec::<String>::new());
}

/// Kicking a player while the server waits on an InvokeClient for them fails
/// that invoke instead of leaving the server script waiting forever.
#[test]
fn kick_fails_a_pending_server_invoke() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local ask = Instance.new("RemoteFunction")
        ask.Name = "Ask"
        ask.Parent = game:GetService("ReplicatedStorage")
        task.wait(0.1)
        task.spawn(function()
            local ok, err = pcall(function() return ask:InvokeClient(Players.A) end)
            print("invoke failed", ok, string.find(tostring(err), "Player is not connected", 1, true) ~= nil)
        end)
        task.wait(0.3)
        Players.A:Kick("bye")
        "#,
    );
    add_local_script(
        &server,
        "Wait",
        r#"
        local ask = game:GetService("ReplicatedStorage"):WaitForChild("Ask")
        ask.OnClientInvoke = function() task.wait(100) end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.8);
    let log = lines(session.server());
    assert!(
        log.contains(&"invoke failed false true".to_owned()),
        "{log:?}"
    );
    assert!(!session.is_connected(0));
}

/// LoadCharacter fires CharacterRemoving before CharacterAdded on the server
/// and on the local client, once each.
#[test]
fn load_character_removing_and_added_reach_the_client_once() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            p.CharacterAdded:Connect(function(c) print("server +", c.Name) end)
            p.CharacterRemoving:Connect(function(c) print("server -", c.Name) end)
        end)
        task.wait(0.3)
        Players.A:LoadCharacter()
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local p = game.Players.LocalPlayer
        p.CharacterRemoving:Connect(function(c) print("client -", c.Name, c.Parent == workspace) end)
        p.CharacterAdded:Connect(function(c) print("client +", c.Name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.6);
    assert_eq!(
        lines(session.server()),
        ["server + A", "server - A", "server + A"]
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["client + A", "client - A true", "client + A"]
    );
}

/// The web-backed Players members ask their domains in Roblox's shape and
/// read the answers: friends, profile configuration, an outfit's
/// description, a model from a user's avatar and the appearance request.
#[test]
fn players_web_members_ask_their_endpoints() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    use rook_platform::endpoints::Endpoints;

    fn serve(answer: fn(&str) -> String) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (seen, requests) = channel();
        let accept = move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                use std::io::Read;
                reader.read_exact(&mut body).unwrap();
                let mut parts = line.split_whitespace();
                let (method, path) = (parts.next().unwrap(), parts.next().unwrap());
                let reply = answer(path);
                let _ = seen.send(format!(
                    "{method} {path} {}",
                    String::from_utf8_lossy(&body)
                ));
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(reply.as_bytes()).unwrap();
            }
        };
        rook_platform::get()
            .threads
            .spawn("test-players-web", Box::new(accept))
            .unwrap();
        (base, requests)
    }

    let (base, requests) = serve(|path| {
        match path {
            "/friends/v1/users/5/friends" => {
                r#"{"data":[{"id":7,"name":"Bo","displayName":"Bo B"}]}"#
            }
            "/users/v1/users/5/profile-configuration" => {
                r#"{"backgroundAssetId":111,"frameAssetId":222}"#
            }
            "/avatar/v1/outfits/9/details" => {
                r#"{"playerAvatarType":"R6","bodyColors":{"headColorId":21},"scales":{"height":1.05,"width":0.9,"depth":0.8,"head":1.1},"assets":[{"id":9001,"assetType":{"id":8,"name":"Hat"}}]}"#
            }
            "/avatar/v1/users/5/avatar" => {
                r#"{"playerAvatarType":"R6","bodyColors":{"headColorId":21,"torsoColorId":21,"leftArmColorId":21,"rightArmColorId":21,"leftLegColorId":21,"rightLegColorId":21},"scale":{"height":1.05,"width":0.9,"depth":0.8,"head":1.1},"assets":[{"id":9001,"assetType":{"id":8,"name":"Hat"}}]}"#
            }
            _ => "{}",
        }
        .to_owned()
    });
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(Some(&base), []))),
        wait_for_sounds: false,
        ..Options::default()
    };
    let mut server = Server::new(&options).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local fp = Players:GetFriendsAsync(5)
        local page = fp:GetCurrentPage()
        print("friends", fp.ClassName, fp.IsFinished, #page, page[1].Id, page[1].Username, page[1].DisplayName)
        fp:AdvanceToNextPageAsync()
        print("friendsNext", #fp:GetCurrentPage(), fp.IsFinished)
        local pc = Players:GetProfileConfigurationFromUserIdAsync(5)
        print("profile", pc.BackgroundAssetId, pc.FrameAssetId)
        local d = Players:GetHumanoidDescriptionFromOutfitIdAsync(9)
        print("outfit", d.ClassName, d.HatAccessory, string.format("%.2f", d.HeightScale), string.format("%.2f", d.WidthScale))
        local m = Players:CreateHumanoidModelFromUserIdAsync(5)
        local applied = m:FindFirstChildOfClass("Humanoid"):FindFirstChildOfClass("HumanoidDescription")
        print("model", m.ClassName, m:FindFirstChild("Head").Color == d.HeadColor, applied.HatAccessory, string.format("%.2f", applied.HeightScale))
        local a = Players:GetCharacterAppearanceAsync(5)
        print("appearance", a.ClassName, a.Parent == nil)
        print("done")
        "#,
    );
    server.start();
    let out = step_until(&mut server, |out| out.iter().any(|l| l == "done"));
    assert_eq!(
        out,
        [
            "friends FriendPages true 1 7 Bo Bo B",
            "friendsNext 1 true",
            "profile 111 222",
            "outfit HumanoidDescription 9001 1.05 0.90",
            "model Model true 9001 1.05",
            "appearance Model true",
            "done",
        ]
    );
    let seen: Vec<String> = requests.try_iter().collect();
    assert_eq!(
        seen,
        [
            "GET /friends/v1/users/5/friends ",
            "GET /users/v1/users/5/profile-configuration ",
            "GET /avatar/v1/outfits/9/details ",
            "GET /avatar/v1/users/5/avatar ",
            "GET /avatar/v1/users/5/avatar ",
        ]
    );
}

/// SkateboardPlatform:ApplySpecificImpulse adds to Velocity on the server
/// and on each client; a client's local call stays on that client, and the
/// server's replicated value survives with two clients connected.
#[test]
fn skateboard_impulse_is_isolated_across_two_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local board = Instance.new("SkateboardPlatform")
        board.Name = "Board"
        board.Anchored = true
        board.Position = Vector3.new(0, 50, 0)
        board.Parent = workspace
        task.wait(0.1)
        board:ApplySpecificImpulse(Vector3.new(4, 0, 0))
        print("server impulse", board.Velocity)
        local ok, err = pcall(function() board:ApplySpecificImpulse(nil) end)
        print("server bad", ok, string.find(tostring(err), "missing or nil", 1, true) ~= nil)
        task.wait(0.4)
        print("server after", board.Velocity)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local board = workspace:WaitForChild("Board")
        local me = game.Players.LocalPlayer
        task.wait(0.2)
        print(me.Name, "sees", board.Velocity)
        if me.Name == "A" then
            local ok, err = pcall(function() board:ApplySpecificImpulse("x") end)
            print("A bad", ok, string.find(tostring(err), "Vector3 expected", 1, true) ~= nil, board.Velocity)
            board:ApplySpecificImpulse(Vector3.new(0, 5, 0))
            print("A local", board.Velocity)
            task.wait(0.2)
            print("A later", board.Velocity)
        elseif me.Name == "B" then
            task.wait(0.4)
            print("B after", board.Velocity)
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
        server_log.contains(&"server impulse 4, 0, 0".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server bad false true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server after 4, 0, 0".to_owned()),
        "{server_log:?}"
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        [
            "A sees 4, 0, 0",
            "A bad false true 4, 0, 0",
            "A local 4, 5, 0",
            "A later 4, 5, 0",
        ]
    );
    assert_eq!(
        lines(session.client(1).unwrap()),
        ["B sees 4, 0, 0", "B after 4, 0, 0"]
    );
}

#[test]
fn join_data_is_an_empty_copy_per_player_and_a_rejoin_starts_clean() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Join",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            local data = p:GetJoinData()
            print("server", p.Name, typeof(data), next(data) == nil)
            data.SourcePlaceId = 99
            data.TeleportData = {hello = "x"}
            local again = p:GetJoinData()
            print("server isolated", p.Name, again.SourcePlaceId == nil, again.TeleportData == nil)
            for _, other in Players:GetPlayers() do
                if other ~= p then
                    print("server other", p.Name, other.Name, next(other:GetJoinData()) == nil)
                    other:GetJoinData().SourceGameId = 7
                    print("server other isolated", p.Name, next(other:GetJoinData()) == nil)
                end
            end
            print("server wrong workspace", pcall(function() return p.GetJoinData(workspace) end))
            print("server wrong players", pcall(function() return p.GetJoinData(Players) end))
            print("server wrong nil", pcall(function() return p.GetJoinData(nil) end))
        end)
        "#,
    );
    add_local_script(
        &server,
        "Join",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local data = me:GetJoinData()
        print("client", me.Name, typeof(data), next(data) == nil)
        data.LaunchData = "mutated"
        print("client isolated", me.Name, me:GetJoinData().LaunchData == nil, me:GetJoinData().Members == nil)
        task.wait(0.2)
        for _, other in Players:GetPlayers() do
            if other ~= me then
                print("client other", me.Name, other.Name, next(other:GetJoinData()) == nil)
                other:GetJoinData().Members = {1}
                print("client other isolated", me.Name, next(other:GetJoinData()) == nil)
            end
        end
        print("client wrong", pcall(function() return me.GetJoinData(workspace) end))
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.6);

    let server_log = lines(session.server());
    let a_log = lines(session.client(0).unwrap());
    let b_log = lines(session.client(1).unwrap());
    for (log, name) in [
        (&server_log, "server"),
        (&a_log, "client"),
        (&b_log, "client"),
    ] {
        assert!(
            log.iter()
                .any(|l| l.starts_with(&format!("{name} ")) && l.ends_with(" table true")),
            "{log:?}"
        );
        assert!(
            log.iter()
                .any(|l| l.starts_with(&format!("{name} isolated")) && l.ends_with("true true")),
            "{log:?}"
        );
        assert!(
            log.iter().any(|l| l.starts_with(&format!("{name} wrong"))
                && l.contains("Expected ':' not '.' calling member function GetJoinData")),
            "{log:?}"
        );
    }
    assert!(
        server_log.contains(&"server other B A true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"server other isolated B true".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(
            &"server wrong nil false Expected ':' not '.' calling member function GetJoinData"
                .to_owned()
        ),
        "{server_log:?}"
    );

    let a = session.player(0).unwrap();
    {
        let w = session.server().runtime().world();
        assert!(w.join_data.contains_key(&a));
    }
    assert!(session.leave(0));
    session.run_for(0.1);
    {
        let w = session.server().runtime().world();
        assert!(!w.join_data.contains_key(&a));
        assert!(!w.dom.is_destroyed(session.player(1).unwrap()));
    }
    assert!(
        session
            .client(0)
            .unwrap()
            .runtime()
            .world()
            .join_data
            .is_empty()
    );
    let a2 = session.join("A", 1).unwrap();
    session.run_for(0.2);
    let new_a = session.player(a2).unwrap();
    assert_ne!(new_a, a);
    let w = session.server().runtime().world();
    assert!(w.join_data.contains_key(&new_a));
    assert!(!w.join_data.contains_key(&a));
}
