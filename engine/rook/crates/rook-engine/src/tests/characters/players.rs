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
        "server kick true nil true nil 2",
        "server leave A CreatorKick true true true",
        "server char- A A false true true",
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
        .position(|l| l == "server char- A A false true true")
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
        b_log.contains(&"client B leave A CreatorKick true false".to_owned()),
        "{b_log:?}"
    );
    assert!(
        b_log.contains(&"client B char- A false false true".to_owned()),
        "{b_log:?}"
    );
    assert!(
        b_log.contains(&"client B after true true".to_owned()),
        "{b_log:?}"
    );
    let b_leave = b_log
        .iter()
        .position(|l| l == "client B leave A CreatorKick true false")
        .unwrap();
    let b_char_at = b_log
        .iter()
        .position(|l| l == "client B char- A false false true")
        .unwrap();
    assert!(b_char_at < b_leave, "{b_log:?}");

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

#[test]
fn a_kick_message_takes_any_kind_of_value_as_text() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(player) player:Kick(print) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.5);
    let notice = session.disconnect_notice(0).unwrap();
    assert_eq!(notice.message.as_deref(), Some("function"));
}

/// Client scripts may only kick their own LocalPlayer. Another player's Kick
/// raises and leaves them connected; the local player's own Kick reaches the
/// server as a CreatorKick.
#[test]
fn client_kick_authorizes_only_the_local_player() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p) print("join", p.Name) end)
        Players.PlayerRemoving:Connect(function(p, reason) print("leave", p.Name, reason.Name) end)
        task.wait(0.05)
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
    session.server().runtime().lua().gc_collect().unwrap();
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
    let players = w.dom.find_service("Players").unwrap();
    let workspace = w.dom.find_service("Workspace").unwrap();
    assert!(!w.dom.children(players).contains(&a_player));
    assert!(!w.dom.children(workspace).contains(&a_char));
}

/// A lost connection through the host API uses reason Unknown, is idempotent,
/// and a kick message over 500 bytes is discarded for the default notice while
/// one of exactly 500 bytes is kept.
#[test]
fn host_leave_and_kick_message_limits() {
    let mut server = Server::new(&Options::default()).unwrap();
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

#[test]
fn a_scripts_write_of_character_removes_the_old_model_and_announces_the_new() {
    let setup = r#"local players=game:GetService("Players")
local p=players:GetPlayers()[1] or players.PlayerAdded:Wait()
if not p.Character then p.CharacterAdded:Wait() end
task.wait(1)
local names,count,trail,hooks={},0,{},{}
local function name(c)
 if c==nil then return "nil" end
 if not names[c] then count+=1 names[c]="x"..count end
 return names[c]
end
local function model(label)
 local m=Instance.new("Model")
 local part=Instance.new("Part")
 part.Name="HumanoidRootPart"
 part.Anchored=true
 part.Parent=m
 m.PrimaryPart=part
 m.Parent=workspace
 names[m]=label
 return m
end
local function event(kind,c)
 table.insert(trail,kind..":"..name(c).."(current="..name(p.Character)..",parented="..tostring(c~=nil and c.Parent~=nil)..")")
 local hook=hooks[kind]
 if hook then hooks[kind]=nil hook() end
end
p.CharacterAdded:Connect(function(c) event("added",c) end)
p.CharacterRemoving:Connect(function(c) event("removing",c) end)
p:GetPropertyChangedSignal("Character"):Connect(function() table.insert(trail,"changed:"..name(p.Character)) end)
local function set(value)
 local ok=pcall(function() p.Character=value end)
 table.insert(trail,(ok and "set:" or "refused:")..name(value))
end
local function case(label,start,act)
 hooks={}
 set(start)
 task.wait(0.2)
 trail={}
 act()
 task.wait(0.2)
 print(label,"order",table.concat(trail," "),"final",name(p.Character),"startParented",start~=nil and start.Parent~=nil)
end
local a,b=model("a"),model("b")
case("replace",a,function() set(b) end)
a=model("a")
case("same",a,function() set(a) end)
a=model("a")
case("to-nil",a,function() set(nil) end)
case("nil-nil",nil,function() set(nil) end)
a=model("a")
case("from-nil",nil,function() set(a) end)
a,b=model("a"),model("b")
local c=model("c")
case("in-removing-other",a,function() hooks.removing=function() set(c) end set(b) end)
a,b=model("a"),model("b")
case("in-removing-nil",a,function() hooks.removing=function() set(nil) end set(b) end)
a,b=model("a"),model("b")
case("in-removing-same-target",a,function() hooks.removing=function() set(b) end set(b) end)
a,b,c=model("a"),model("b"),model("c")
case("in-added-other",a,function() hooks.added=function() set(c) end set(b) end)
a,b=model("a"),model("b")
case("in-added-nil",a,function() hooks.added=function() set(nil) end set(b) end)
a=model("a")
local part=Instance.new("Part")
part.Parent=workspace
names[part]="part"
case("part",a,function() set(part) end)
"#;
    let session = session_with(setup, &["A"], 8.0, &Options::default());
    assert_eq!(
        lines(session.server()),
        [
            "replace order removing:a(current=a,parented=true) added:b(current=b,parented=true) changed:b set:b final b startParented false",
            "same order set:a final a startParented true",
            "to-nil order removing:a(current=a,parented=true) changed:nil set:nil final nil startParented false",
            "nil-nil order set:nil final nil startParented false",
            "from-nil order added:a(current=a,parented=true) changed:a set:a final a startParented false",
            "in-removing-other order removing:a(current=a,parented=true) removing:a(current=a,parented=true) added:c(current=c,parented=true) changed:c set:c added:b(current=b,parented=true) changed:b set:b final b startParented false",
            "in-removing-nil order removing:a(current=a,parented=true) removing:a(current=a,parented=true) changed:nil set:nil added:b(current=b,parented=true) changed:b set:b final b startParented false",
            "in-removing-same-target order removing:a(current=a,parented=true) removing:a(current=a,parented=true) added:b(current=b,parented=true) changed:b set:b added:b(current=b,parented=true) changed:b set:b final b startParented false",
            "in-added-other order removing:a(current=a,parented=true) added:b(current=b,parented=true) removing:b(current=b,parented=true) added:c(current=c,parented=true) changed:c set:c changed:c set:b final c startParented false",
            "in-added-nil order removing:a(current=a,parented=true) added:b(current=b,parented=true) removing:b(current=b,parented=true) changed:nil set:nil changed:nil set:b final nil startParented false",
            "part order refused:part final a startParented true",
        ]
    );
}

#[test]
fn a_replaced_character_outlives_the_load_that_replaced_it() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Order",
        r#"
        local p = game:GetService("Players").PlayerAdded:Wait()
        local first = p.Character or p.CharacterAdded:Wait()
        task.wait(0.2)
        first.Destroying:Connect(function() print("destroying", p.Character == first) end)
        first.AncestryChanged:Connect(function(_, parent) print("ancestry", parent) end)
        p.CharacterRemoving:Connect(function(c) print("removing", c == first, c.Parent) end)
        p.CharacterAdded:Connect(function(c) print("added", c ~= first, p.Character == c, c.Parent) end)
        p:LoadCharacter()
        print("loaded", first.Parent)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.6);
    assert_eq!(
        lines(session.server()),
        [
            "removing true Workspace",
            "ancestry nil",
            "added true true nil",
            "loaded nil"
        ]
    );
}

#[test]
fn losing_the_head_kills_and_a_respawn_replaces_the_backpack() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Head",
        r#"
        local p = game:GetService("Players").PlayerAdded:Wait()
        local first = p.Character or p.CharacterAdded:Wait()
        task.wait(0.2)
        local spare = Instance.new("Tool")
        spare.Parent = p.Backpack
        local backpack = p.Backpack
        local humanoid = first:WaitForChild("Humanoid")
        humanoid.Died:Connect(function() print("died") end)
        local keeper = Instance.new("Model")
        local kept = Instance.new("Humanoid", keeper)
        kept.RequiresNeck = false
        local head = Instance.new("Part", keeper)
        head.Name, head.Anchored = "Head", true
        keeper.Parent = workspace
        task.wait()
        head:Destroy()
        first:FindFirstChild("Head"):Destroy()
        task.wait(0.2)
        print("head", humanoid.Health, humanoid:GetState().Name, kept.Health)
        p:LoadCharacter()
        print("backpack", p.Backpack ~= backpack, backpack.Parent == nil, spare.Parent == nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(1.5);
    assert_eq!(
        lines(session.server()),
        ["died", "head 0 Dead 100", "backpack true true true"]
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
                r#"{"playerAvatarType":"R15","bodyColors":{"headColorId":21},"scales":{"height":1.05,"width":0.9,"depth":0.8,"head":1.1},"assets":[{"id":9001,"assetType":{"id":8,"name":"Hat"}}]}"#
            }
            "/avatar/v1/users/5/avatar" => {
                r#"{"playerAvatarType":"R15","bodyColors":{"headColorId":21,"torsoColorId":21,"leftArmColorId":21,"rightArmColorId":21,"leftLegColorId":21,"rightLegColorId":21},"scale":{"height":1.05,"width":0.9,"depth":0.8,"head":1.1},"assets":[{"id":9001,"assetType":{"id":8,"name":"Hat"}}]}"#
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
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local fp = Players:GetFriendsAsync(5)
        local page = fp:GetCurrentPage()
        print("friends", fp.ClassName, fp.IsFinished, #page, page[1].Id, page[1].Username, page[1].DisplayName)
        print(pcall(fp.AdvanceToNextPageAsync, fp))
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
            "false No pages to advance to",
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

/// SkateboardPlatform:ApplySpecificImpulse moves the board from the next
/// physics step on the server and on each client; a client's local call
/// stays on that client, and the server's replicated value survives with
/// two clients connected.
#[test]
fn skateboard_impulse_is_isolated_across_two_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local board = Instance.new("SkateboardPlatform")
        workspace.Gravity = 0
        board.Name = "Board"
        board.Anchored = true
        board.Position = Vector3.new(0, 50, 0)
        board.Parent = workspace
        task.wait(0.1)
        board.Anchored = false
        board:ApplySpecificImpulse(Vector3.new(4, 0, 0))
        print("server impulse", board.Velocity)
        game:GetService("RunService").Heartbeat:Wait()
        game:GetService("RunService").Heartbeat:Wait()
        board.Anchored = true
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
        print(me.Name, "sees", board.Position.X > 0, board.Position.Y)
        if me.Name == "A" then
            local ok, err = pcall(function() board:ApplySpecificImpulse("x") end)
            print("A bad", ok, string.find(tostring(err), "to Vector3", 1, true) ~= nil)
            board.Anchored = false
            board:ApplySpecificImpulse(Vector3.new(0, 5, 0))
            print("A at once", board.Velocity)
            game:GetService("RunService").Heartbeat:Wait()
            game:GetService("RunService").Heartbeat:Wait()
            board.Anchored = true
        elseif me.Name == "B" then
            task.wait(0.4)
            print("B after", board.Position.X > 0, board.Position.Y)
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
        server_log.contains(&"server impulse 0, 0, 0".to_owned()),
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
        ["A sees true 50", "A bad false true", "A at once 0, 0, 0",]
    );
    assert_eq!(
        lines(session.client(1).unwrap()),
        ["B sees true 50", "B after true 50"]
    );
}

#[test]
fn join_data_is_an_empty_copy_per_player_and_a_rejoin_starts_clean() {
    let mut server = Server::new(&Options::default()).unwrap();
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

#[test]
fn get_camera_state_returns_local_camera_on_clients_and_answers_the_server_and_denies_other_players()
 {
    let mut server = Server::new(&Options::default()).unwrap();
    let ws = service(&server, "Workspace");
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(ws, "AuthorityMode", rook_types::Value::Enum(0))
        .unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "CameraServer",
        r#"
        local Players = game:GetService("Players")
        local p = Players:GetPlayerByUserId(1) or Players.PlayerAdded:Wait()
        task.wait(0.1)
        local ok, err = pcall(function() return p:GetCameraState() end)
        print("server", ok, typeof(err))
        "#,
    );
    add_local_script(
        &server,
        "CameraClient",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        repeat task.wait() until #Players:GetPlayers() >= 2
        local other
        for _, p in ipairs(Players:GetPlayers()) do
            if p ~= me then other = p end
        end
        task.wait(0.1)
        local cam = workspace.CurrentCamera
        if me.Name == "A" then
            cam.CFrame = CFrame.new(1, 2, 3)
            cam.FieldOfView = 65
        else
            cam.CFrame = CFrame.new(4, 5, 6)
            cam.FieldOfView = 75
        end
        task.wait()
        local state = me:GetCameraState()
        local expected = me.Name == "A" and Vector2.new(800, 600) or Vector2.new(640, 480)
        print("client", me.Name, state.CFrame == cam.CFrame, state.FieldOfView == cam.FieldOfView,
            state.ViewportSize == expected)
        local okOther, errOther = pcall(function() return other:GetCameraState() end)
        print("other", me.Name, okOther, tostring(errOther))
        local okWrong, errWrong = pcall(function() return workspace:GetCameraState() end)
        print("wrong", me.Name, okWrong, string.find(tostring(errWrong), "GetCameraState", 1, true) ~= nil)
        local okDot, errDot = pcall(function() return me.GetCameraState(workspace) end)
        print("dot", me.Name, okDot, string.find(tostring(errDot), "Expected ':' not '.' calling member function GetCameraState", 1, true) ~= nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    for (i, (w, h)) in [(0, (800.0, 600.0)), (1, (640.0, 480.0))] {
        let camera = session.client(i).unwrap().current_camera().unwrap();
        session.client_mut(i).unwrap().set_property(
            camera,
            "ViewportSize",
            rook_types::Value::Vector2(rook_types::Vector2::new(w, h)),
        );
    }
    session.run_for(0.8);

    let server_log = lines(session.server());
    assert!(
        server_log.iter().any(|l| l == "server true table"),
        "{server_log:?}"
    );
    let a_log = lines(session.client(0).unwrap());
    assert_eq!(
        a_log,
        [
            "client A true true true",
            "other A false GetCameraState can only be called on the local player from the client",
            "wrong A false true",
            "dot A false true",
        ]
    );
    let b_log = lines(session.client(1).unwrap());
    assert_eq!(
        b_log,
        [
            "client B true true true",
            "other B false GetCameraState can only be called on the local player from the client",
            "wrong B false true",
            "dot B false true",
        ]
    );

    assert!(session.leave(1));
    session.run_for(0.1);
    let b2 = session.join("B", 2).unwrap();
    let camera = session.client(b2).unwrap().current_camera().unwrap();
    session.client_mut(b2).unwrap().set_property(
        camera,
        "ViewportSize",
        rook_types::Value::Vector2(rook_types::Vector2::new(640.0, 480.0)),
    );
    session.run_for(0.6);
    let new_b_log = lines(session.client(b2).unwrap());
    assert_eq!(
        new_b_log,
        [
            "client B true true true",
            "other B false GetCameraState can only be called on the local player from the client",
            "wrong B false true",
            "dot B false true",
        ]
    );
}

pub(super) fn r15_options(name: &str) -> (Options, std::path::PathBuf) {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/avatar")).unwrap();
    let rig = r#"<roblox version="4"><Item class="Model" referent="M"><Properties><string name="Name">Player</string></Properties>
        <Item class="Part" referent="R"><Properties><string name="Name">HumanoidRootPart</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17</Y><Z>22</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>2</Y><Z>1</Z></Vector3></Properties>
          <Item class="Motor6D" referent="J"><Properties><string name="Name">Root</string><Ref name="Part0">R</Ref><Ref name="Part1">T</Ref>
            <CoordinateFrame name="C0"><X>0</X><Y>0.2</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame></Properties></Item></Item>
        <Item class="Part" referent="T"><Properties><string name="Name">UpperTorso</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17.2</Y><Z>22</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>1.6</Y><Z>1</Z></Vector3></Properties></Item>
        <Item class="Humanoid" referent="H"><Properties><string name="Name">Humanoid</string><token name="RigType">1</token><float name="HipHeight">1.35</float></Properties></Item>
        </Item></roblox>"#;
    std::fs::write(
        dir.join("content/avatar/characterR15DynamicHeadV2.rbxm"),
        rig,
    )
    .unwrap();
    (install_options(&dir), dir)
}

#[test]
fn load_character_with_avatar_rules_spawns_with_rules_for_one_spawn_only() {
    let (options, dir) = r15_options("player-rules-spawn");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        local p = Players.PlayerAdded:Wait()
        if not p.Character then p.CharacterAdded:Wait() end
        task.wait(0.1)
        local function rig(c)
            return c:FindFirstChild("UpperTorso") ~= nil, c:FindFirstChild("Torso") ~= nil, c:FindFirstChild("CollisionPart") ~= nil
        end
        local function show(label, c)
            local up, to, col = rig(c)
            print(label, up, to, col)
        end
        local first = p.Character
        show("initial", first)
        p.CharacterAdded:Connect(function(c)
            local up, to, col = rig(c)
            print("added", up, to, col)
        end)
        local old = first
        local ok, err = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarBodyRules = {AvatarType = Enum.GameAvatarType.R6}}})
        end)
        local c = p.Character
        local up, to, col = rig(c)
        print("r6", ok, tostring(err), c ~= old, up, to, col)
        p:LoadCharacterAsync()
        local up2, to2, col2 = rig(p.Character)
        print("plain", p.Character ~= old, up2, to2, col2)
        old = p.Character
        local okc, errc = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {
                CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider,
                SingleColliderSize = Vector3.new(2, 4, 1),
            }}})
        end)
        c = p.Character
        local box = c:FindFirstChild("CollisionPart")
        local upc, toc, colc = rig(c)
        print("collision", okc, tostring(errc), c ~= old, upc, toc, colc, box and box.Size == Vector3.new(2, 4, 1))
        old = c
        p:LoadCharacterAsync()
        local up3, to3, col3 = rig(p.Character)
        print("plain2", p.Character ~= old, up3, to3, col3)
        old = p.Character
        local badOk, badErr = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {}})
        end)
        print("invalid", badOk, p.Character == old, tostring(badErr))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    let log = lines(session.server());
    assert_eq!(
        log,
        [
            "initial true false false",
            "r6 false Invalid or unsupported AvatarBodyRules.AvatarType false true false false",
            "added true false false",
            "plain true true false false",
            "added true false true",
            "collision true nil true true false true true",
            "added true false false",
            "plain2 true true false false",
            "invalid false true Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category",
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_with_avatar_rules_does_not_persist_to_auto_respawn() {
    let (options, dir) = r15_options("player-rules-respawn");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        local p = Players.PlayerAdded:Wait()
        if not p.Character then p.CharacterAdded:Wait() end
        task.wait(0.1)
        local function rig(c)
            return c:FindFirstChild("UpperTorso") ~= nil, c:FindFirstChild("CollisionPart") ~= nil
        end
        Players.RespawnTime = 0.5
        local ok, err = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider}}})
        end)
        local up, col = rig(p.Character)
        print("rules", ok, tostring(err), up, col)
        task.wait(0.1)
        p.Character.Humanoid.Health = 0
        task.wait(1.2)
        local up2, col2 = rig(p.Character)
        print("respawned", up2, col2)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(2.5);
    assert_eq!(
        lines(session.server()),
        ["rules true nil true true", "respawned true false"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_with_avatar_rules_denies_clients_and_replicates_to_two_clients() {
    let (options, dir) = r15_options("player-rules-clients");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        local a = Players:GetPlayerByUserId(1) or Players.PlayerAdded:Wait()
        repeat task.wait() until #Players:GetPlayers() >= 2
        local b
        for _, p in ipairs(Players:GetPlayers()) do
            if p ~= a then b = p end
        end
        task.wait(0.5)
        local okb, errb = pcall(function()
            b:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {
                CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider,
                SingleColliderSize = Vector3.new(2, 4, 1),
            }}})
        end)
        local box = b.Character and b.Character:FindFirstChild("CollisionPart")
        print("serverB", okb, tostring(errb), b.Character:FindFirstChild("UpperTorso") ~= nil, box ~= nil, box and box.Size == Vector3.new(2, 4, 1))
        "#,
    );
    add_local_script(
        &server,
        "RulesClient",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        repeat task.wait() until #Players:GetPlayers() >= 2
        local other
        for _, p in ipairs(Players:GetPlayers()) do
            if p ~= me then other = p end
        end
        if not me.Character then me.CharacterAdded:Wait() end
        repeat task.wait() until other.Character ~= nil
        local mine = me.Character
        local okBad, errBad = pcall(function() return me:LoadCharacterWithAvatarRulesAsync(nil) end)
        local okDenied, errDenied = pcall(function()
            return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {}}})
        end)
        print("denied", me.Name, okBad, tostring(errBad), okDenied, tostring(errDenied), me.Character == mine)
        local watched = if me.Name == "B" then me else other
        local deadline = os.clock() + 2
        repeat
            task.wait()
            local c = watched.Character
            local box = c and c:FindFirstChild("CollisionPart")
            if box then break end
        until os.clock() >= deadline
        local c = watched.Character
        local box = c and c:FindFirstChild("CollisionPart")
        print("seesB", me.Name, c and c:FindFirstChild("UpperTorso") ~= nil, box ~= nil, box and box.Size == Vector3.new(2, 4, 1))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(2.0);
    let server_log = lines(session.server());
    assert_eq!(server_log, ["serverB true nil true true true",]);
    let a_log = lines(session.client(0).unwrap());
    assert_eq!(
        a_log,
        [
            "denied A false Argument 1 missing or nil false LoadCharacter can only be called by the backend server true",
            "seesB A true true true",
        ]
    );
    let b_log = lines(session.client(1).unwrap());
    assert_eq!(
        b_log,
        [
            "denied B false Argument 1 missing or nil false LoadCharacter can only be called by the backend server true",
            "seesB B true true true",
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_with_avatar_rules_waits_for_avatar_and_applies_rules_after_answer() {
    use rook_platform::endpoints::Endpoints;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let body = r#"{"playerAvatarType":"R15","bodyColors":{"headColorId":21,"torsoColorId":21,"leftArmColorId":21,"rightArmColorId":21,"leftLegColorId":21,"rightLegColorId":21},"scales":{},"assets":[]}"#;
    let accept = move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(150));
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    };
    rook_platform::get()
        .threads
        .spawn("test-avatar-rules", Box::new(accept))
        .unwrap();
    let (mut options, dir) = r15_options("player-rules-avatar");
    options.endpoints = Some(Arc::new(Endpoints::new(
        Some("off"),
        [("avatar", base.as_str())],
    )));
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        Players.CharacterAutoLoads = false
        local p = Players.PlayerAdded:Wait()
        task.wait(0.05)
        local ok, err = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider}}})
        end)
        local c = p.Character
        local torso = c and c:FindFirstChild("UpperTorso")
        print("avatarRules", ok, tostring(err), c and c:FindFirstChild("CollisionPart") ~= nil, torso ~= nil, torso and torso.Color == BrickColor.new(21).Color)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        ["avatarRules true nil true true true"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_with_avatar_rules_applies_no_collider_when_appearance_loading_is_off() {
    let (options, dir) = r15_options("player-rules-appearance-off");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        local sp = game:GetService("StarterPlayer")
        sp.LoadCharacterAppearance = false
        local p = Players.PlayerAdded:Wait()
        if not p.Character then p.CharacterAdded:Wait() end
        task.wait(0.1)
        print("state", p.CanLoadCharacterAppearance, sp.LoadCharacterAppearance)
        local function load(label)
            local ok, err = pcall(function()
                p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {
                    AvatarBodyRules = {AvatarType = Enum.GameAvatarType.R15},
                    AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider},
                }})
            end)
            local c = p.Character
            print(label, ok, tostring(err), c:FindFirstChild("UpperTorso") ~= nil, c:FindFirstChild("CollisionPart") ~= nil)
        end
        load("starter player off")
        sp.LoadCharacterAppearance = true
        p.CanLoadCharacterAppearance = false
        load("player off")
        p.CanLoadCharacterAppearance = true
        load("on")
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        [
            "state false false",
            "starter player off true nil true false",
            "player off true nil true false",
            "on true nil true true",
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_with_avatar_rules_skips_rules_for_a_starter_character() {
    let (options, dir) = r15_options("player-rules-starter");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        r#"
        local Players = game:GetService("Players")
        local sp = game:GetService("StarterPlayer")
        local model = Instance.new("Model")
        model.Name = "StarterCharacter"
        local torso = Instance.new("Part")
        torso.Name = "Torso"
        torso.Parent = model
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        model.Parent = sp
        local p = Players.PlayerAdded:Wait()
        if not p.Character then p.CharacterAdded:Wait() end
        task.wait(0.1)
        local old = p.Character
        local ok, err = pcall(function()
            p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {
                AvatarBodyRules = {AvatarType = Enum.GameAvatarType.R15},
                AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider},
            }})
        end)
        local c = p.Character
        print("starter", ok, tostring(err), c ~= old, c:FindFirstChild("Torso") ~= nil, c:FindFirstChild("UpperTorso") ~= nil, c:FindFirstChild("CollisionPart") ~= nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        ["starter true nil true true false false"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn set_request_streaming(server: &Server, enabled: bool) {
    let ws = service(server, "Workspace");
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(ws, "StreamingEnabled", rook_types::Value::Bool(enabled))
        .unwrap();
}

fn pending_streams(session: &Session, player: InstanceId) -> Vec<(rook_types::Vector3, f64)> {
    session
        .server()
        .runtime()
        .world()
        .pending_stream_requests(player)
}

fn stream_transcript(side: &str) -> Vec<String> {
    [
        format!("side {side}"),
        "missing-position error Argument 1 missing or nil".into(),
        "nil-position error Argument 1 missing or nil".into(),
        "string-position error Unable to cast string to Vector3".into(),
        "table-position error Unable to cast Array to Vector3".into(),
        "string-timeout error Unable to cast string to double".into(),
        "bool-timeout error Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync"
            .into(),
        "wrong-receiver error RequestStreamAroundAsync is not a valid member of Workspace \"Workspace\""
            .into(),
        "valid error Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync bounded false"
            .into(),
        "done".into(),
    ]
    .to_vec()
}

#[test]
fn request_stream_around_validation_and_disabled_error_reach_server_and_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_request_streaming(&server, false);
    add_script(
        &server,
        "ServerScriptService",
        "Stream",
        r#"
        local rs = game:GetService("RunService")
        print("side", rs:IsServer(), rs:IsClient())
        local Players = game:GetService("Players")
        local p
        for _ = 1, 60 do
            p = Players:GetPlayers()[1]
            if p then break end
            task.wait(0.05)
        end
        local function clean(err)
            return (tostring(err):gsub("^.-:%d+: ", ""))
        end
        local function probe(label, fn)
            local ok, value = pcall(fn)
            if ok then
                print(label, "ok", value == nil and "nil" or tostring(value))
            else
                print(label, "error", clean(value))
            end
        end
        probe("missing-position", function() return p:RequestStreamAroundAsync() end)
        probe("nil-position", function() return p:RequestStreamAroundAsync(nil, 0.25) end)
        probe("string-position", function() return p:RequestStreamAroundAsync("x", 0.25) end)
        probe("table-position", function() return p:RequestStreamAroundAsync({}, 0.25) end)
        probe("string-timeout", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), "x") end)
        probe("bool-timeout", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), true) end)
        probe("wrong-receiver", function() return workspace:RequestStreamAroundAsync(Vector3.new(1, 2, 3), 0.25) end)
        local started = time()
        local ok, value = pcall(function()
            return p:RequestStreamAroundAsync(Vector3.new(4, 5, 6), 0.25)
        end)
        local elapsed = time() - started
        if ok then
            print("valid", "ok", value == nil and "nil" or tostring(value), "bounded", elapsed >= 0.1)
        else
            print("valid", "error", clean(value), "bounded", elapsed >= 0.1)
        end
        print("done")
        "#,
    );
    add_local_script(
        &server,
        "Stream",
        r#"
        local rs = game:GetService("RunService")
        print("side", rs:IsServer(), rs:IsClient())
        local Players = game:GetService("Players")
        local p
        for _ = 1, 60 do
            p = Players.LocalPlayer
            if p then break end
            task.wait(0.05)
        end
        local function clean(err)
            return (tostring(err):gsub("^.-:%d+: ", ""))
        end
        local function probe(label, fn)
            local ok, value = pcall(fn)
            if ok then
                print(label, "ok", value == nil and "nil" or tostring(value))
            else
                print(label, "error", clean(value))
            end
        end
        probe("missing-position", function() return p:RequestStreamAroundAsync() end)
        probe("nil-position", function() return p:RequestStreamAroundAsync(nil, 0.25) end)
        probe("string-position", function() return p:RequestStreamAroundAsync("x", 0.25) end)
        probe("table-position", function() return p:RequestStreamAroundAsync({}, 0.25) end)
        probe("string-timeout", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), "x") end)
        probe("bool-timeout", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), true) end)
        probe("wrong-receiver", function() return workspace:RequestStreamAroundAsync(Vector3.new(1, 2, 3), 0.25) end)
        local started = time()
        local ok, value = pcall(function()
            return p:RequestStreamAroundAsync(Vector3.new(4, 5, 6), 0.25)
        end)
        local elapsed = time() - started
        if ok then
            print("valid", "ok", value == nil and "nil" or tostring(value), "bounded", elapsed >= 0.1)
        else
            print("valid", "error", clean(value), "bounded", elapsed >= 0.1)
        end
        print("done")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.3);
    assert_eq!(lines(session.server()), stream_transcript("true false"));
    for index in [0, 1] {
        assert_eq!(
            lines(session.client(index).unwrap()),
            stream_transcript("false true")
        );
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        assert!(
            w.pending_stream_requests(w.dom.local_player().unwrap())
                .is_empty()
        );
    }
    for index in [0, 1] {
        assert!(pending_streams(&session, session.player(index).unwrap()).is_empty());
    }
}

#[test]
fn request_stream_around_yields_per_player_and_cleans_up_on_leave_and_rejoin() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_request_streaming(&server, true);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.1);
    let a = session.player(0).unwrap();
    let b = session.player(1).unwrap();

    session
        .server()
        .run_extra_script(
            r#"
            local Players = game:GetService("Players")
            print("A start")
            local ok, v = pcall(function()
                return Players.A:RequestStreamAroundAsync(Vector3.new(1, 2, 3))
            end)
            print("A done", ok, v == nil)
            "#,
        )
        .unwrap();
    session
        .server()
        .run_extra_script(
            r#"
            local Players = game:GetService("Players")
            print("B start")
            local ok, v = pcall(function()
                return Players.B:RequestStreamAroundAsync(Vector3.new(4, 5, 6), 0.2)
            end)
            print("B done", ok, v == nil)
            "#,
        )
        .unwrap();
    session.run_for(0.05);
    assert_eq!(lines(session.server()), ["A start", "B start"]);
    assert_eq!(
        pending_streams(&session, a),
        [(rook_types::Vector3::new(1.0, 2.0, 3.0), 0.0)]
    );
    assert_eq!(
        pending_streams(&session, b),
        [(rook_types::Vector3::new(4.0, 5.0, 6.0), 0.2)]
    );

    session.run_for(0.25);
    assert_eq!(lines(session.server()), ["B done true true"]);
    assert_eq!(
        pending_streams(&session, a),
        [(rook_types::Vector3::new(1.0, 2.0, 3.0), 0.0)]
    );
    assert!(pending_streams(&session, b).is_empty());

    assert!(session.leave(0));
    session.run_for(0.05);
    assert!(pending_streams(&session, a).is_empty());
    assert!(pending_streams(&session, b).is_empty());

    let a2 = session.join("A", 1).unwrap();
    session.run_for(0.05);
    let new_a = session.player(a2).unwrap();
    assert_ne!(new_a, a);
    assert!(pending_streams(&session, new_a).is_empty());

    let c = session.join("C", 3).unwrap();
    session.run_for(0.05);
    let player_c = session.player(c).unwrap();
    assert!(pending_streams(&session, new_a).is_empty());
    assert!(pending_streams(&session, player_c).is_empty());
}

#[test]
fn request_stream_around_on_client_yields_locally_without_server_state() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_request_streaming(&server, true);
    add_local_script(
        &server,
        "Stream",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        task.wait(0.05)
        print("client start")
        local ok, v = pcall(function()
            return me:RequestStreamAroundAsync(Vector3.new(7, 8, 9), 0.3)
        end)
        print("client done", ok, v == nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(lines(session.client(0).unwrap()), ["client start"]);
    {
        let client = session.client(0).unwrap();
        let w = client.runtime().world();
        let local = w.dom.local_player().unwrap();
        assert_eq!(
            w.pending_stream_requests(local),
            [(rook_types::Vector3::new(7.0, 8.0, 9.0), 0.3)]
        );
    }
    assert!(pending_streams(&session, session.player(0).unwrap()).is_empty());
    session.run_for(0.3);
    assert_eq!(lines(session.client(0).unwrap()), ["client done true true"]);
    let client = session.client(0).unwrap();
    let w = client.runtime().world();
    assert!(
        w.pending_stream_requests(w.dom.local_player().unwrap())
            .is_empty()
    );
    assert!(pending_streams(&session, session.player(0).unwrap()).is_empty());
}

#[test]
fn a_player_is_loading_until_their_client_has_loaded() {
    let setup = r#"
        game.Players.PlayerAdded:Connect(function(p)
            print("added", p.Presence, p.DeviceTrustLevel)
            p:GetPropertyChangedSignal("Presence"):Connect(function()
                print("changed", p.Presence)
            end)
            print("write", select(2, pcall(function() p.Presence = Enum.PlayerPresence.Loading end)))
            print("trust", select(2, pcall(function() p.DeviceTrustLevel = Enum.PlayerDeviceTrustLevel.Full end)))
        end)"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Presence", setup);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("Ada", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(
        lines(session.server()),
        [
            "added Enum.PlayerPresence.Loading Enum.PlayerDeviceTrustLevel.Pending",
            "write The current thread cannot write 'Presence' (lacking capability RobloxEngine)",
            "trust Unable to assign property DeviceTrustLevel. Property is read only",
            "changed Enum.PlayerPresence.Connected",
        ]
    );
}

#[test]
fn a_client_builds_its_r15_rigs_from_the_rig_file() {
    let (options, dir) = r15_options("client-r15-rig");
    let mut server = Server::new(&options).unwrap();
    add_local_script(
        &server,
        "Rig",
        r#"
        local rig = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(
            Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        print("rig", rig.Humanoid.RigType.Name, rig:FindFirstChild("UpperTorso") ~= nil)"#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("Ada", 1).unwrap();
    session.run_for(0.5);
    let client = session.client_mut(0).unwrap();
    let out = step_until(client, |out| out.iter().any(|l| l.starts_with("rig")));
    assert!(out.contains(&"rig R15 true".to_owned()), "{out:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn load_character_appearance_puts_on_what_a_character_can_wear() {
    let session = session_with(
        r#"
        local Players = game:GetService("Players")
        local p = Players.PlayerAdded:Wait()
        local c = p.Character or p.CharacterAdded:Wait()
        task.wait(0.1)
        for _, class in { "Accessory", "Hat", "Shirt", "Shirt", "Pants", "ShirtGraphic", "CharacterMesh", "BodyColors", "Part", "Tool", "Decal", "SpecialMesh", "Folder", "Model", "StringValue", "Humanoid" } do
            local x = Instance.new(class)
            if class == "BodyColors" then
                x.HeadColor3 = Color3.new(1, 0, 0)
            end
            p:LoadCharacterAppearance(x)
            local parent = x.Parent
            print(class, parent == c and "character" or parent and parent.ClassName or "nil")
        end
        print("colored", c.Head.Color == Color3.new(1, 0, 0))
        local tool = Instance.new("Tool")
        tool.Name = "Kept"
        p:LoadCharacterAppearance(tool)
        local first = c
        p:LoadCharacter()
        task.wait(0.1)
        c = p.Character
        print("respawned", c ~= first, p.Backpack:FindFirstChild("Kept") ~= nil)
        print("nil", pcall(p.LoadCharacterAppearance, p, nil))
        print("number", pcall(p.LoadCharacterAppearance, p, 5))
        p.Character = nil
        local shirt = Instance.new("Shirt")
        print("none", pcall(p.LoadCharacterAppearance, p, shirt), shirt.Parent)
        "#,
        &["Ada"],
        1.0,
        &Options::default(),
    );
    assert_eq!(
        lines(session.server()),
        [
            "Accessory character",
            "Hat character",
            "Shirt character",
            "Shirt character",
            "Pants character",
            "ShirtGraphic character",
            "CharacterMesh character",
            "BodyColors character",
            "Part character",
            "Tool StarterGear",
            "Decal nil",
            "SpecialMesh nil",
            "Folder nil",
            "Model nil",
            "StringValue nil",
            "Humanoid nil",
            "colored true",
            "respawned true true",
            "nil true",
            "number false Unable to cast value to Object",
            "none true nil",
        ]
    );
}
