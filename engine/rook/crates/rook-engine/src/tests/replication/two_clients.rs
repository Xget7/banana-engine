//! Two and more clients together: per-player visibility, local edits,
//! objects moving out of and back into the replicated tree, late join,
//! reconnect, and network ownership hand-offs.

use crate::session::host::{ServerHost, ToServer};
use crate::tests::*;

const CRATE_SETUP: &str = r#"
    local floor = Instance.new("Part")
    floor.Name = "Floor"
    floor.Anchored = true
    floor.Size = Vector3.new(200, 1, 200)
    floor.Position = Vector3.new(0, -0.5, 0)
    floor.Parent = workspace
    local crate = Instance.new("Part")
    crate.Name = "Crate"
    crate.Size = Vector3.new(2, 2, 2)
    crate.Position = Vector3.new(20, 1, 20)
    crate.Parent = workspace
"#;

fn crate_of(dm: &DataModel) -> InstanceId {
    let w = dm.runtime().world();
    let ws = w.dom.find_service("Workspace").unwrap();
    w.dom.find_first_child(ws, "Crate", false).unwrap()
}

fn drag(dm: &DataModel, (x, y, z): (f32, f32, f32)) {
    dm.run_extra_script(&format!(
        r#"
    local target = Vector3.new({x}, {y}, {z})
    local mover = workspace.Crate:FindFirstChild("ClientDrag")
    if not mover then
        mover = Instance.new("BodyPosition")
        mover.Name = "ClientDrag"
        mover.P = 25000
        mover.D = 1500
        mover.MaxForce = Vector3.new(math.huge, math.huge, math.huge)
        mover.Parent = workspace.Crate
    end
    mover.Position = target
"#
    ))
    .unwrap();
}

/// A server model hidden in ServerStorage appears for both clients when
/// moved to Workspace, disappears when moved back (changes made while it
/// was out aren't sent), comes back whole with its current values, and a
/// client joining part way through or after removal sees only the current
/// state.
#[test]
fn models_stream_out_and_back_and_late_join_sees_current_state() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local model = Instance.new("Model")
        model.Name = "Scenery"
        local revision = Instance.new("NumberValue")
        revision.Name = "Revision"
        revision.Value = 0
        revision.Parent = model
        model:SetAttribute("stage", "stored")
        model.Parent = game:GetService("ServerStorage")
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local RunService = game:GetService("RunService")
        local me = Players.LocalPlayer
        local function state()
            local m = workspace:FindFirstChild("Scenery")
            if not m then return "absent" end
            return "present:" .. tostring(m:GetAttribute("stage")) .. ":" .. tostring(m.Revision.Value)
        end
        local last = nil
        RunService.Heartbeat:Connect(function()
            local now = state()
            if now ~= last then
                last = now
                print(me.Name, now)
            end
        end)
        print(me.Name, "start", state())
        last = state()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 11).unwrap();
    let b = session.join("B", 22).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(a).unwrap()), ["A start absent"]);
    assert_eq!(lines(session.client(b).unwrap()), ["B start absent"]);

    session
        .server()
        .run_extra_script(
            r#"local m = game:GetService("ServerStorage").Scenery
            m.Parent = workspace
            m:SetAttribute("stage", "shown")
            m.Revision.Value = 1"#,
        )
        .unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(a).unwrap()).last().unwrap(),
        "A present:shown:1"
    );
    assert_eq!(
        lines(session.client(b).unwrap()).last().unwrap(),
        "B present:shown:1"
    );

    session
        .server()
        .run_extra_script("workspace.Scenery.Revision.Value = 2")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(a).unwrap()).last().unwrap(),
        "A present:shown:2"
    );
    assert_eq!(
        lines(session.client(b).unwrap()).last().unwrap(),
        "B present:shown:2"
    );

    session
        .server()
        .run_extra_script(
            r#"local m = workspace.Scenery
            m.Parent = game:GetService("ServerStorage")
            m:SetAttribute("stage", "hidden-edit")
            m.Revision.Value = 9"#,
        )
        .unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(a).unwrap()).last().unwrap(),
        "A absent"
    );
    assert_eq!(
        lines(session.client(b).unwrap()).last().unwrap(),
        "B absent"
    );

    let c = session.join("C", 33).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(c).unwrap()), ["C start absent"]);
    for index in [a, b, c] {
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        assert!(w.dom.find_first_child(ws, "Scenery", false).is_none());
    }

    session
        .server()
        .run_extra_script(
            r#"local m = game:GetService("ServerStorage").Scenery
            m.Parent = workspace
            m:SetAttribute("stage", "returned")
            m.Revision.Value = 3"#,
        )
        .unwrap();
    session.run_for(0.1);
    for (index, name) in [(a, "A"), (b, "B"), (c, "C")] {
        assert_eq!(
            lines(session.client(index).unwrap()).last().unwrap(),
            &format!("{name} present:returned:3")
        );
    }

    session
        .server()
        .run_extra_script("workspace.Scenery:Destroy()")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        let log = lines(session.client(index).unwrap());
        assert_eq!(
            log.last().unwrap().split_whitespace().nth(1),
            Some("absent"),
            "{log:?}"
        );
    }

    let d = session.join("D", 44).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(d).unwrap()), ["D start absent"]);
    assert!(session.is_connected(a) && session.is_connected(b) && session.is_connected(c));
}

/// An ObjectValue pointing at a workspace model becomes nil on every
/// client while the model is out of what they see, points at the new copy
/// when it returns, and its Changed signal tells scripts each time
/// (creator-docs ObjectValue.Value: nil until the referenced object
/// streams in).
#[test]
fn references_to_streamed_models_clear_and_rebind_on_both_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local scenery = Instance.new("Model")
        scenery.Name = "Scenery"
        scenery.Parent = workspace
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = scenery
        link.Parent = workspace
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local link = workspace:WaitForChild("Link")
        local function shown(v)
            if not v then return "nil" end
            return v.Name
        end
        print(me.Name, "start", shown(link.Value))
        link.Changed:Connect(function(v)
            print(me.Name, "changed", shown(v))
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    assert_eq!(lines(session.client(a).unwrap()), ["A start Scenery"]);
    assert_eq!(lines(session.client(b).unwrap()), ["B start Scenery"]);

    session
        .server()
        .run_extra_script("workspace.Scenery.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(lines(session.client(a).unwrap()), ["A changed nil"]);
    assert_eq!(lines(session.client(b).unwrap()), ["B changed nil"]);

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Scenery.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(lines(session.client(a).unwrap()), ["A changed Scenery"]);
    assert_eq!(lines(session.client(b).unwrap()), ["B changed Scenery"]);

    session
        .server()
        .run_extra_script("workspace.Scenery:Destroy()")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        let client = session.client(index).unwrap();
        assert!(lines(client).is_empty());
        assert_reference_to_destroyed(client, "Link", "Scenery");
    }
}

/// Updates made in one server frame reach both clients in the server's
/// order, and a model moved out of and straight back into the replicated
/// tree in one frame is present again at the end with its final changes.
#[test]
fn ordered_updates_and_same_frame_stream_returns_reach_both_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local shared = Instance.new("Model")
        shared.Name = "Shared"
        shared:SetAttribute("seq", 0)
        shared.Parent = workspace
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local RunService = game:GetService("RunService")
        local me = Players.LocalPlayer
        local m = workspace:WaitForChild("Shared")
        m.AttributeChanged:Connect(function(name)
            if name == "seq" then print(me.Name, "seq", m:GetAttribute("seq")) end
        end)
        local printed = false
        RunService.Heartbeat:Connect(function()
            local current = workspace:FindFirstChild("Shared")
            if printed or not current or current:GetAttribute("seq") ~= 99 then return end
            printed = true
            task.wait(0.1)
            print(me.Name, "present", current:GetAttribute("seq"), current.Child.Value)
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    for n in 1..=5 {
        session
            .server()
            .run_extra_script(&format!("workspace.Shared:SetAttribute('seq', {n})"))
            .unwrap();
        session.run_for(1.0 / 60.0);
    }
    session
        .server()
        .run_extra_script(
            r#"local m = workspace.Shared
            local child = Instance.new("NumberValue")
            child.Name = "Child"
            child.Value = 10
            child.Parent = m
            local storage = game:GetService("ServerStorage")
            m.Parent = storage
            child.Value = 20
            m.Parent = workspace
            m:SetAttribute("seq", 99)
            "#,
        )
        .unwrap();
    session.run_for(0.3);
    for (index, name) in [(a, "A"), (b, "B")] {
        let log = lines(session.client(index).unwrap());
        let mut expected: Vec<String> = (1..=5).map(|n| format!("{name} seq {n}")).collect();
        expected.push(format!("{name} present 99 20"));
        for line in expected {
            assert!(log.contains(&line), "{line} missing from {log:?}");
        }
        let seqs: Vec<&str> = log
            .iter()
            .filter(|l| l.contains(" seq "))
            .map(String::as_str)
            .collect();
        let expected_seqs: Vec<String> = (1..=5).map(|n| format!("{name} seq {n}")).collect();
        assert_eq!(&seqs[..5], expected_seqs, "ordered");
        assert!(
            seqs[5..].iter().all(|s| *s == format!("{name} seq 99")),
            "{seqs:?}"
        );
    }
}

/// ReplicatedFirst:RemoveDefaultLoadingScreen records state on the
/// DataModel that called it: the server's call doesn't reach clients, one
/// client's call doesn't reach another, a late join starts fresh, and a
/// reconnecting client starts fresh until its script calls it again.
#[test]
fn replicated_first_loading_screen_state_is_local_across_clients_and_reconnects() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local rf = game:GetService("ReplicatedFirst")
        local a, b = rf:RemoveDefaultLoadingScreen()
        print("server call", a, b)
        "#,
    );
    add_local_script(
        &server,
        "Mark",
        r#"
        local rf = game:GetService("ReplicatedFirst")
        local me = game.Players.LocalPlayer
        if me.Name == "A" then
            local a, b = rf:RemoveDefaultLoadingScreen()
            local ok, err = pcall(function() return rf:IsDefaultLoadingGuiRemoved() end)
            print("A call", a, b, ok, string.find(tostring(err), "lacking capability RobloxScript", 1, true) ~= nil)
        else
            print(me.Name, "untouched")
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let removed = |dm: &DataModel| dm.runtime().world().default_loading_screen_removed;
    assert!(removed(session.server()));
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(a).unwrap()),
        ["A call nil nil false true"]
    );
    assert_eq!(lines(session.client(b).unwrap()), ["B untouched"]);
    assert!(removed(session.client(a).unwrap()));
    assert!(!removed(session.client(b).unwrap()));
    assert!(removed(session.server()));

    assert!(session.leave(a));
    session.run_for(0.1);
    assert!(removed(session.client(a).unwrap()));
    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(c).unwrap()), ["C untouched"]);
    assert!(!removed(session.client(c).unwrap()));
    assert!(!removed(session.client(b).unwrap()));

    let a2 = session.join("A", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(a2).unwrap()),
        ["A call nil nil false true"]
    );
    assert!(removed(session.client(a2).unwrap()));
    assert!(!removed(session.client(b).unwrap()));
    assert!(!removed(session.client(c).unwrap()));
    assert!(removed(session.server()));
}

/// Engine-managed NetworkReplicator instances per connection: the server
/// has one ServerReplicator per connected client returning that client's
/// Player, each client has only its own ClientReplicator returning its
/// local player, and late join, disconnect and rejoin follow the players.
#[test]
fn network_replicators_follow_each_connection_through_join_leave_and_rejoin() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local net = game:GetService("NetworkServer")
        local function matches(player)
            local found = 0
            for _, r in ipairs(net:GetChildren()) do
                if r:IsA("NetworkReplicator") and r:GetPlayer() == player then
                    found += 1
                end
            end
            return found
        end
        Players.PlayerAdded:Connect(function(p)
            print("added sees", p.Name, matches(p))
        end)
        Players.PlayerRemoving:Connect(function(p)
            print("removing sees", p.Name, matches(p))
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let server_report = |session: &Session| {
        let server = session.server();
        let w = server.runtime().world();
        let net = w.dom.find_service("NetworkServer").unwrap();
        let mut out: Vec<String> = w
            .dom
            .children(net)
            .iter()
            .filter(|&&r| w.dom.is_a(r, "NetworkReplicator"))
            .map(|&r| {
                let p = w.network_replicators.get(&r).copied().flatten();
                let name = p.map_or("nil", |p| w.dom.name(p));
                format!("{}:{name}", w.dom.class_name(r))
            })
            .collect();
        out.sort();
        format!("{} {}", out.len(), out.join(","))
    };
    let client_report = |session: &mut Session, index: usize| {
        let client = session.client_mut(index).unwrap();
        client
            .run_extra_script(
                r#"
                local net = game:GetService("NetworkClient")
                local out = {}
                for _, r in ipairs(net:GetChildren()) do
                    if r:IsA("NetworkReplicator") then
                        local p = r:GetPlayer()
                        table.insert(out, r.ClassName .. ":" .. (p and p.Name or "nil"))
                    end
                end
                table.sort(out)
                print(#out, table.concat(out, ","), "server?", game:FindFirstChild("NetworkServer") ~= nil)
                "#,
            )
            .unwrap();
        let logs = lines(client);
        assert_eq!(logs.len(), 1, "{logs:?}");
        logs[0].clone()
    };

    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.2);
    assert_eq!(
        server_report(&session),
        "2 ServerReplicator:A,ServerReplicator:B"
    );
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"added sees A 1".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"added sees B 1".to_owned()),
        "{server_log:?}"
    );
    assert_eq!(
        client_report(&mut session, a),
        "1 ClientReplicator:A server? false"
    );
    assert_eq!(
        client_report(&mut session, b),
        "1 ClientReplicator:B server? false"
    );
    assert!(
        session
            .server()
            .runtime()
            .world()
            .dom
            .find_service("NetworkClient")
            .is_none()
    );

    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_eq!(
        server_report(&session),
        "3 ServerReplicator:A,ServerReplicator:B,ServerReplicator:C"
    );
    assert_eq!(
        client_report(&mut session, c),
        "1 ClientReplicator:C server? false"
    );
    assert_eq!(
        client_report(&mut session, b),
        "1 ClientReplicator:B server? false"
    );
    assert_eq!(
        client_report(&mut session, a),
        "1 ClientReplicator:A server? false"
    );
    let _ = lines(session.server());

    assert!(session.leave(a));
    session.run_for(0.2);
    assert_eq!(
        server_report(&session),
        "2 ServerReplicator:B,ServerReplicator:C"
    );
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"removing sees A 1".to_owned()),
        "{server_log:?}"
    );
    assert_eq!(client_report(&mut session, a), "0  server? false");
    let w = session.client(a).unwrap().runtime().world();
    let net = w.dom.find_service("NetworkClient").unwrap();
    assert!(
        w.dom
            .find_first_child_of_class(net, "ClientReplicator")
            .is_none()
    );
    assert!(w.network_replicators.is_empty());
    drop(w);
    assert_eq!(
        client_report(&mut session, b),
        "1 ClientReplicator:B server? false"
    );
    assert_eq!(
        client_report(&mut session, c),
        "1 ClientReplicator:C server? false"
    );

    let a2 = session.join("A", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        server_report(&session),
        "3 ServerReplicator:A,ServerReplicator:B,ServerReplicator:C"
    );
    assert_eq!(
        client_report(&mut session, a2),
        "1 ClientReplicator:A server? false"
    );
    assert_eq!(client_report(&mut session, a), "0  server? false");
    assert_eq!(
        client_report(&mut session, b),
        "1 ClientReplicator:B server? false"
    );
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"added sees A 1".to_owned()),
        "{server_log:?}"
    );
}

/// NetworkServer:EncryptStringForPlayerId encrypts for the connected
/// player's session key only: A's client key decrypts A's ciphertexts and
/// not B's, each call gets a fresh nonce, missing players return an empty
/// string, and late join, disconnect and rejoin use the right session
/// keys.
#[test]
fn encrypt_string_for_player_id_follows_session_keys_across_clients_and_reconnects() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    server.start();
    let mut session = Session::new(server, Options::default());
    let encrypt = |session: &Session, text: &str, user_id: i64| -> String {
        session
            .server()
            .run_extra_script(&format!(
                "local net = game:GetService('NetworkServer'); print('__enc', net:EncryptStringForPlayerId('{text}', {user_id}))"
            ))
            .unwrap();
        let log = lines(session.server());
        assert_eq!(log.len(), 1, "{log:?}");
        log[0]
            .strip_prefix("__enc ")
            .unwrap_or_else(|| panic!("unexpected {log:?}"))
            .to_owned()
    };
    let server_key = |session: &Session, name: &str| -> Option<[u8; 32]> {
        let server = session.server();
        let w = server.runtime().world();
        let players = w.dom.find_service("Players").unwrap();
        let p = w.dom.find_first_child(players, name, false)?;
        w.session_keys.get(&p).copied()
    };
    let client_key = |session: &Session, index: usize| -> Option<[u8; 32]> {
        session.client(index).unwrap().runtime().world().session_key
    };

    let a = session.join("A", 11).unwrap();
    let b = session.join("B", 22).unwrap();
    session.run_for(0.2);
    let (ka, kb) = (
        server_key(&session, "A").unwrap(),
        server_key(&session, "B").unwrap(),
    );
    assert_ne!(ka, kb);
    assert_eq!(client_key(&session, a), Some(ka));
    assert_eq!(client_key(&session, b), Some(kb));
    assert_ne!(client_key(&session, a), client_key(&session, b));
    assert!(
        session
            .client(a)
            .unwrap()
            .runtime()
            .world()
            .dom
            .find_service("NetworkServer")
            .is_none()
    );

    let a1 = encrypt(&session, "asset-key", 11);
    let a2 = encrypt(&session, "asset-key", 11);
    let b1 = encrypt(&session, "asset-key", 22);
    assert!(!a1.is_empty() && !b1.is_empty());
    assert_ne!(a1, a2, "fresh nonce per call");
    assert_ne!(a1, b1, "different player keys");
    assert_ne!(a1, "asset-key");
    assert_eq!(
        rook_lua::decrypt_session_string(&ka, &a1).as_deref(),
        Some("asset-key")
    );
    assert_eq!(
        rook_lua::decrypt_session_string(&ka, &a2).as_deref(),
        Some("asset-key")
    );
    assert_eq!(rook_lua::decrypt_session_string(&ka, &b1), None);
    assert_eq!(
        rook_lua::decrypt_session_string(&kb, &b1).as_deref(),
        Some("asset-key")
    );
    assert_eq!(rook_lua::decrypt_session_string(&kb, &a1), None);
    assert_eq!(encrypt(&session, "x", 999), "");
    assert!(!encrypt(&session, "", 11).is_empty());

    let c = session.join("C", 33).unwrap();
    session.run_for(0.2);
    let kc = server_key(&session, "C").unwrap();
    assert_ne!(kc, ka);
    assert_ne!(kc, kb);
    assert_eq!(client_key(&session, c), Some(kc));
    let c1 = encrypt(&session, "asset-key", 33);
    assert_eq!(
        rook_lua::decrypt_session_string(&kc, &c1).as_deref(),
        Some("asset-key")
    );
    assert_eq!(rook_lua::decrypt_session_string(&ka, &c1), None);
    assert_eq!(
        rook_lua::decrypt_session_string(&kb, &b1).as_deref(),
        Some("asset-key")
    );

    assert!(session.leave(a));
    session.run_for(0.1);
    assert_eq!(encrypt(&session, "asset-key", 11), "");
    assert!(server_key(&session, "A").is_none());
    assert_eq!(client_key(&session, a), None);
    assert_eq!(
        rook_lua::decrypt_session_string(&kb, &encrypt(&session, "still", 22)).as_deref(),
        Some("still")
    );
    let a2_index = session.join("A", 11).unwrap();
    session.run_for(0.2);
    let new_ka = server_key(&session, "A").unwrap();
    assert_ne!(new_ka, ka);
    assert_eq!(client_key(&session, a2_index), Some(new_ka));
    let a3 = encrypt(&session, "asset-key", 11);
    assert_eq!(
        rook_lua::decrypt_session_string(&new_ka, &a3).as_deref(),
        Some("asset-key")
    );
    assert_eq!(rook_lua::decrypt_session_string(&ka, &a3), None);
}

/// A leaving player's client stops; a late join sees the current world and
/// players; rejoining uses the same name and user id with a fresh player
/// and a fresh PlayerGui, while the remaining client keeps one of each.
#[test]
fn reconnect_after_disconnect_sees_one_current_player_and_world() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local state = Instance.new("StringValue")
        state.Name = "Phase"
        state.Value = "first"
        state.Parent = workspace
        Players.PlayerAdded:Connect(function(p)
            local gui = Instance.new("ScreenGui")
            gui.Name = p.Name .. "_Gui"
            gui.Parent = p.PlayerGui
            p:SetAttribute("joins", (p:GetAttribute("joins") or 0) + 1)
            print("join", p.Name, p.UserId)
        end)
        Players.PlayerRemoving:Connect(function(p, reason)
            print("leave", p.Name, reason.Name)
        end)
        task.wait(0.4)
        workspace.Phase.Value = "second"
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local RunService = game:GetService("RunService")
        local me = Players.LocalPlayer
        local printed = false
        RunService.Heartbeat:Connect(function()
            if printed then return end
            local phase = workspace:FindFirstChild("Phase")
            if phase and phase.Value == "second" then
                printed = true
                local names = {}
                for _, p in ipairs(Players:GetPlayers()) do table.insert(names, p.Name) end
                table.sort(names)
                local own = me.PlayerGui:FindFirstChild(me.Name .. "_Gui") ~= nil
                local others = 0
                for _, p in ipairs(Players:GetPlayers()) do
                    if p ~= me and p:FindFirstChild("PlayerGui") then others += 1 end
                end
                print(me.Name, "sees", table.concat(names, ","), own, others)
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 11).unwrap();
    let b = session.join("B", 22).unwrap();
    session.run_for(0.8);
    assert_eq!(lines(session.client(a).unwrap()), ["A sees A,B true 0"]);
    assert_eq!(lines(session.client(b).unwrap()), ["B sees A,B true 0"]);
    assert!(session.leave(a));
    session.run_for(0.2);
    assert!(!session.is_connected(a));
    assert!(session.is_connected(b));
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"leave A Unknown".to_owned()),
        "{server_log:?}"
    );

    let c = session.join("C", 33).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(c).unwrap()), ["C sees B,C true 0"]);
    let a2 = session.join("A", 11).unwrap();
    session.run_for(0.2);
    assert_eq!(lines(session.client(a2).unwrap()), ["A sees A,B,C true 0"]);
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"join A 11".to_owned()),
        "{server_log:?}"
    );
    assert!(
        server_log.contains(&"join C 33".to_owned()),
        "{server_log:?}"
    );
    let player_names = |index: usize| {
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let players = w.dom.find_service("Players").unwrap();
        let mut names: Vec<String> = w
            .dom
            .children(players)
            .iter()
            .map(|&p| w.dom.name(p).to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(player_names(b), ["A", "B", "C"]);
    assert_eq!(player_names(c), ["A", "B", "C"]);
    assert_eq!(player_names(a2), ["A", "B", "C"]);
    let local = {
        let client = session.client(a2).unwrap();
        let w = client.runtime().world();
        let p = w.dom.local_player().unwrap();
        w.dom.name(p).to_owned()
    };
    assert_eq!(local, "A");
}

/// Two clients have distinct local players and PlayerGuis, and one client
/// changing a replicated instance stays local until the server changes that
/// instance again. The other client and the server see none of the local
/// edit.
#[test]
fn two_clients_isolate_identity_and_local_edits() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local shared = Instance.new("NumberValue")
        shared.Name = "Shared"
        shared.Value = 1
        shared.Parent = workspace
        Players.PlayerAdded:Connect(function(p)
            local gui = Instance.new("ScreenGui")
            gui.Name = "Hud_" .. p.Name
            gui.Parent = p.PlayerGui
        end)
        task.wait(0.5)
        print("server value", workspace.Shared.Value, workspace.Shared:GetAttribute("who"))
        workspace.Shared.Value = 5
        workspace.Shared:SetAttribute("server", true)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local RunService = game:GetService("RunService")
        local me = Players.LocalPlayer
        local function gui_names(player)
            local gui = player:FindFirstChild("PlayerGui")
            if not gui then return "-" end
            local out = {}
            for _, g in ipairs(gui:GetChildren()) do table.insert(out, g.Name) end
            table.sort(out)
            return #out == 0 and "-" or table.concat(out, ",")
        end
        task.wait(0.2)
        print("me", me.Name, me.UserId)
        for _, p in ipairs(Players:GetPlayers()) do
            print("gui", p.Name, gui_names(p))
        end
        local seen = false
        RunService.Heartbeat:Connect(function()
            local shared = workspace:FindFirstChild("Shared")
            if not shared then return end
            if not seen and shared.Value == 1 then
                seen = true
                shared.Value = 99
                shared:SetAttribute("who", me.Name)
                print("local", shared.Value, shared:GetAttribute("who"))
            elseif seen and shared.Value == 5 then
                print("after server", shared.Value, shared:GetAttribute("who"), shared:GetAttribute("server"))
                seen = false
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 101).unwrap();
    let b = session.join("B", 202).unwrap();
    session.run_for(1.2);
    let a_log = lines(session.client(a).unwrap());
    let b_log = lines(session.client(b).unwrap());
    for (log, me, other) in [(&a_log, "A", "B"), (&b_log, "B", "A")] {
        assert!(
            log.contains(&format!("me {me} {}", if me == "A" { 101 } else { 202 })),
            "{log:?}"
        );
        assert!(log.contains(&format!("gui {me} Hud_{me}")), "{log:?}");
        assert!(log.contains(&format!("gui {other} -")), "{log:?}");
        assert!(log.contains(&format!("local 99 {me}")), "{log:?}");
        assert!(
            log.contains(&format!("after server 5 {me} true")),
            "{log:?}"
        );
    }
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"server value 1 nil".to_owned()),
        "{server_log:?}"
    );
    // The server's value stayed 5 after each client's local write.
    let w = session.server().runtime().world();
    let ws = w.dom.find_service("Workspace").unwrap();
    let shared = w.dom.find_first_child(ws, "Shared", false).unwrap();
    assert_eq!(w.dom.number_property(shared, "Value"), Some(5.0));
}

fn crate_position(dm: &DataModel) -> glam::Vec3 {
    position(dm, crate_of(dm))
}

/// A crate handed from A to B to the server: only the current owner's
/// client moves it, the other client keeps simulating and never wins, both
/// clients see the owner's pose, and automatic ownership returns it to the
/// server.
#[test]
fn ownership_transfers_between_two_clients_and_only_the_owner_writes() {
    let mut session = session_with(CRATE_SETUP, &["A", "B"], 1.0, &Options::default());
    let a = 0;
    let b = 1;
    session
        .server()
        .run_extra_script(
            r#"local crate = workspace.Crate
            crate:SetNetworkOwner(game.Players.A)
            print("owner", crate:GetNetworkOwner().Name, crate:GetNetworkOwnershipAuto())"#,
        )
        .unwrap();
    assert_eq!(lines(session.server()), ["owner A false"]);
    drag(session.client_mut(a).unwrap(), (30.0, 6.0, 20.0));
    drag(session.client_mut(b).unwrap(), (10.0, 6.0, 10.0));
    session.run_for(2.0);
    let at_server = crate_position(session.server());
    assert!(
        at_server.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.5,
        "only A's drag moved the crate: {at_server}"
    );
    let at_b = crate_position(session.client(b).unwrap());
    assert!(
        at_b.distance(at_server) < 0.5,
        "B sees A's pose: {at_b} vs {at_server}"
    );
    let at_a = crate_position(session.client(a).unwrap());
    assert!(
        at_a.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.5,
        "A sees where it put the crate: {at_a}"
    );

    // Transfer to B. A's mover stays on A's copy and keeps pulling toward
    // its old target; B now pulls to a different one.
    session
        .server()
        .run_extra_script(
            r#"local crate = workspace.Crate
            crate:SetNetworkOwner(game.Players.B)
            print("owner", crate:GetNetworkOwner().Name, crate:GetNetworkOwnershipAuto())"#,
        )
        .unwrap();
    assert_eq!(lines(session.server()), ["owner B false"]);
    drag(session.client_mut(b).unwrap(), (20.0, 6.0, 34.0));
    session.run_for(2.0);
    let at_server = crate_position(session.server());
    assert!(
        at_server.distance(glam::Vec3::new(20.0, 6.0, 34.0)) < 0.5,
        "only B's drag moved the crate after the transfer: {at_server}"
    );
    let at_a = crate_position(session.client(a).unwrap());
    assert!(
        at_a.distance(at_server) < 0.5,
        "A follows B's pose: {at_a} vs {at_server}"
    );
    let at_b = crate_position(session.client(b).unwrap());
    assert!(
        at_b.distance(glam::Vec3::new(20.0, 6.0, 34.0)) < 0.5,
        "B sees where it put the crate: {at_b}"
    );

    // Back to automatic: the server simulates and the crate falls, with
    // both clients following.
    session
        .server()
        .run_extra_script(
            r#"local crate = workspace.Crate
            crate:SetNetworkOwnershipAuto()
            print("owner", crate:GetNetworkOwner() == nil, crate:GetNetworkOwnershipAuto())"#,
        )
        .unwrap();
    assert_eq!(lines(session.server()), ["owner true true"]);
    session.run_for(1.0);
    let dropped = crate_position(session.server());
    assert!(dropped.y < 4.0, "the server lets it fall: {dropped}");
    let seen_a = crate_position(session.client(a).unwrap());
    let seen_b = crate_position(session.client(b).unwrap());
    assert!(
        seen_a.distance(dropped) < 0.5 && seen_b.distance(dropped) < 0.5,
        "both clients follow the server: A {seen_a}, B {seen_b}, server {dropped}"
    );
}

/// The server ignores a pose from a client that doesn't own the assembly,
/// even if it arrives after the owner changed, and takes the current
/// owner's pose.
#[test]
fn stale_owner_poses_are_rejected_at_the_server() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(&server, "ServerScriptService", "Setup", CRATE_SETUP);
    server.start();
    let mut host = ServerHost::new(server);
    let (a, _) = host.join("A", 1).unwrap();
    let (b, _) = host.join("B", 2).unwrap();
    for _ in 0..30 {
        host.step();
        let _ = host.updates();
        let _ = host.outgoing();
    }
    host.server()
        .run_extra_script("workspace.Crate:SetNetworkOwner(game.Players.B)")
        .unwrap();
    assert!(host.is_connected(a) && host.is_connected(b));
    let part = crate_of(host.server());
    let pose = |x: f32, y: f32, z: f32| ToServer::Pose {
        part,
        cframe: rook_types::CFrame::from_position(glam::Vec3::new(x, y, z)),
        linear: glam::Vec3::ZERO,
        angular: glam::Vec3::ZERO,
    };
    // A was the owner before the transfer; its late pose must not move
    // the crate now that B owns it.
    host.deliver(a, pose(40.0, 6.0, 40.0));
    host.step();
    let _ = host.updates();
    let held = crate_position(host.server());
    assert!(
        held.distance(glam::Vec3::new(20.0, 1.0, 20.0)) < 0.2,
        "A's stale pose was rejected: {held}"
    );
    // B's pose moves the assembly at once, and A's after that still doesn't.
    host.deliver(b, pose(30.0, 6.0, 20.0));
    let moved = crate_position(host.server());
    assert!(
        moved.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.2,
        "B's pose moved the crate: {moved}"
    );
    host.deliver(a, pose(40.0, 6.0, 40.0));
    let still = crate_position(host.server());
    assert!(
        still.distance(glam::Vec3::new(30.0, 6.0, 20.0)) < 0.2,
        "A's second pose was rejected too: {still}"
    );
}

/// Reference properties stay isolated per client through leave/rejoin,
/// late join and hidden targets: a link to another player's PlayerGui is
/// nil on everyone else, a target moved out and back or hidden then
/// destroyed clears and rebinds without stale references, and a late join
/// or rejoin sees only the current bindings.
#[test]
fn references_stay_isolated_across_leave_rejoin_late_join_and_hidden_targets() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local target = Instance.new("Part")
        target.Name = "Target"
        target.Anchored = true
        target.Parent = workspace
        local other = Instance.new("Part")
        other.Name = "Other"
        other.Anchored = true
        other.Parent = workspace
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = target
        link.Parent = workspace
        local guiLink = Instance.new("ObjectValue")
        guiLink.Name = "GuiLink"
        guiLink.Parent = workspace
        Players.PlayerAdded:Connect(function(p)
            local gui = Instance.new("ScreenGui")
            gui.Name = p.Name .. "_Gui"
            gui.Parent = p.PlayerGui
            if p.Name == "A" then
                guiLink.Value = gui
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let state = |dm: &DataModel| -> String {
        let w = dm.runtime().world();
        let dom = &w.dom;
        let ws = dom.find_service("Workspace").unwrap();
        let shown = |name: &str| -> String {
            let holder = dom.find_first_child(ws, name, false).unwrap();
            match dom.ref_property(holder, "Value") {
                Some(id) => dom.name(id).to_owned(),
                None => "nil".to_owned(),
            }
        };
        format!("{}|{}", shown("Link"), shown("GuiLink"))
    };
    let check = |session: &Session, index: usize, expected: &str| {
        assert_eq!(state(session.client(index).unwrap()), expected);
    };

    let a = session.join("A", 11).unwrap();
    let b = session.join("B", 22).unwrap();
    session.run_for(0.2);
    check(&session, a, "Target|A_Gui");
    check(&session, b, "Target|nil");

    session
        .server()
        .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    check(&session, a, "nil|A_Gui");
    check(&session, b, "nil|nil");

    session
        .server()
        .run_extra_script(
            "game:GetService('ServerStorage').Target.Parent = game:GetService('ReplicatedStorage')",
        )
        .unwrap();
    session.run_for(0.1);
    check(&session, a, "Target|A_Gui");
    check(&session, b, "Target|nil");

    session
        .server()
        .run_extra_script(
            r#"local target = game:GetService("ReplicatedStorage").Target
            target.Parent = game:GetService("ServerStorage")
            target:Destroy()"#,
        )
        .unwrap();
    session.run_for(0.1);
    check(&session, a, "nil|A_Gui");
    check(&session, b, "nil|nil");

    let c = session.join("C", 33).unwrap();
    session.run_for(0.2);
    check(&session, c, "nil|nil");
    check(&session, a, "nil|A_Gui");
    check(&session, b, "nil|nil");

    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.1);
    check(&session, a, "Other|A_Gui");
    check(&session, b, "Other|nil");
    check(&session, c, "Other|nil");

    let d = session.join("D", 44).unwrap();
    session.run_for(0.2);
    check(&session, d, "Other|nil");
    check(&session, a, "Other|A_Gui");
    check(&session, b, "Other|nil");
    check(&session, c, "Other|nil");

    assert!(session.leave(a));
    session.run_for(0.2);
    check(&session, b, "Other|nil");
    check(&session, c, "Other|nil");
    check(&session, d, "Other|nil");

    let a2 = session.join("A", 11).unwrap();
    session.run_for(0.2);
    check(&session, a2, "Other|A_Gui");
    check(&session, b, "Other|nil");
    check(&session, c, "Other|nil");
    check(&session, d, "Other|nil");
}

/// A client's local reference edit stays local while its server target is
/// hidden, reparented back or destroyed while hidden; only a server write
/// to the holder replaces it.
#[test]
fn local_reference_edit_survives_hidden_target_reparent_and_destroy_on_one_client() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local target = Instance.new("Part")
        target.Name = "Target"
        target.Anchored = true
        target.Parent = workspace
        local other = Instance.new("Part")
        other.Name = "Other"
        other.Anchored = true
        other.Parent = workspace
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = target
        link.Parent = workspace
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let link_name = |dm: &DataModel| -> String {
        let w = dm.runtime().world();
        let dom = &w.dom;
        let ws = dom.find_service("Workspace").unwrap();
        let link = dom.find_first_child(ws, "Link", false).unwrap();
        match dom.ref_property(link, "Value") {
            Some(id) => dom.name(id).to_owned(),
            None => "nil".to_owned(),
        }
    };
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.server()), "Target");
    assert_eq!(link_name(session.client(a).unwrap()), "Target");
    assert_eq!(link_name(session.client(b).unwrap()), "Target");

    session
        .client(a)
        .unwrap()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.05);
    assert_eq!(link_name(session.client(a).unwrap()), "Other");
    assert_eq!(link_name(session.client(b).unwrap()), "Target");
    assert_eq!(link_name(session.server()), "Target");

    session
        .server()
        .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.client(a).unwrap()), "Other");
    assert_eq!(link_name(session.client(b).unwrap()), "nil");

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.client(a).unwrap()), "Other");
    assert_eq!(link_name(session.client(b).unwrap()), "Target");

    session
        .server()
        .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target:Destroy()")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.client(a).unwrap()), "Other");
    assert_eq!(link_name(session.client(b).unwrap()), "nil");

    session
        .server()
        .run_extra_script("workspace.Link.Value = nil")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.client(a).unwrap()), "nil");
    assert_eq!(link_name(session.client(b).unwrap()), "nil");
    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.1);
    assert_eq!(link_name(session.client(a).unwrap()), "Other");
    assert_eq!(link_name(session.client(b).unwrap()), "Other");
}

fn workspace_child(dm: &DataModel, name: &str) -> Option<InstanceId> {
    let w = dm.runtime().world();
    let ws = w.dom.find_service("Workspace")?;
    w.dom.find_first_child(ws, name, false)
}

fn reference_holder(dm: &DataModel, holder_name: &str) -> InstanceId {
    workspace_child(dm, holder_name).unwrap_or_else(|| panic!("missing {holder_name}"))
}

fn assert_reference_to_destroyed(dm: &DataModel, holder_name: &str, target_name: &str) {
    let holder = reference_holder(dm, holder_name);
    let dom = &dm.runtime().world().dom;
    let id = dom.ref_property(holder, "Value").unwrap();
    assert!(dom.is_destroyed(id), "{holder_name}");
    assert_eq!(dom.name(id), target_name);
}

fn assert_reference_to(dm: &DataModel, holder_name: &str, target_name: Option<&str>) {
    let holder = reference_holder(dm, holder_name);
    let actual = dm.runtime().world().dom.ref_property(holder, "Value");
    match target_name {
        None => assert_eq!(actual, None, "{holder_name} should be nil"),
        Some(name) => {
            let id = actual.unwrap_or_else(|| panic!("{holder_name} should point at {name}"));
            assert!(
                !dm.runtime().world().dom.is_destroyed(id),
                "{holder_name} points at a destroyed copy of {name}"
            );
            assert_eq!(
                Some(id),
                workspace_child(dm, name),
                "{holder_name} should point at the current {name} copy"
            );
        }
    }
}

/// A target hidden, shown and hidden again in one server frame keeps its
/// remembered references on both clients, which bind when it returns.
#[test]
fn same_frame_target_round_trip_keeps_reference_remembered_on_both_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local target = Instance.new("Part")
        target.Name = "Target"
        target.Anchored = true
        target.Parent = workspace
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = target
        link.Parent = workspace
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
    }

    session
        .server()
        .run_extra_script(
            r#"local target = workspace.Target
            local storage = game:GetService("ServerStorage")
            target.Parent = storage
            target.Parent = workspace
            target.Parent = storage"#,
        )
        .unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
    }

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
    }
}

/// A local override on A survives repeated target hide/show cycles while B
/// and a server-following holder clear and rebind each time, and survives
/// the server destroying a replacement target.
#[test]
fn local_reference_edit_survives_repeated_hide_show_and_replacement_destroy_across_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local function part(name)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Parent = workspace
            return p
        end
        local target = part("Target")
        part("Other")
        part("Replacement")
        for _, name in ipairs({"Link", "Follower"}) do
            local v = Instance.new("ObjectValue")
            v.Name = name
            v.Value = target
            v.Parent = workspace
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
        assert_reference_to(session.client(index).unwrap(), "Follower", Some("Target"));
    }

    session
        .client(a)
        .unwrap()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.05);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to(session.client(a).unwrap(), "Follower", Some("Target"));
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.client(b).unwrap(), "Follower", Some("Target"));

    for _ in 0..2 {
        session
            .server()
            .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
            .unwrap();
        session.run_for(0.1);
        assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
        assert_reference_to(session.client(a).unwrap(), "Follower", None);
        assert_reference_to(session.client(b).unwrap(), "Link", None);
        assert_reference_to(session.client(b).unwrap(), "Follower", None);

        session
            .server()
            .run_extra_script("game:GetService('ServerStorage').Target.Parent = workspace")
            .unwrap();
        session.run_for(0.1);
        assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
        assert_reference_to(session.client(a).unwrap(), "Follower", Some("Target"));
        assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
        assert_reference_to(session.client(b).unwrap(), "Follower", Some("Target"));
    }

    session
        .server()
        .run_extra_script(
            r#"workspace.Link.Value = workspace.Replacement
            workspace.Follower.Value = workspace.Replacement"#,
        )
        .unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Replacement"));
        assert_reference_to(
            session.client(index).unwrap(),
            "Follower",
            Some("Replacement"),
        );
    }

    session
        .client(a)
        .unwrap()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.05);
    session
        .server()
        .run_extra_script("workspace.Replacement:Destroy()")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to_destroyed(session.client(a).unwrap(), "Follower", "Replacement");
    assert_reference_to_destroyed(session.client(b).unwrap(), "Link", "Replacement");
    assert_reference_to_destroyed(session.client(b).unwrap(), "Follower", "Replacement");
}

/// A respawned target with the same name does not bind an old reference;
/// the local override on A stays, late join C sees nil, and a later server
/// write overwrites the local override on every client. A second holder the
/// server updates to the new target in the respawn frame follows it on all
/// clients.
#[test]
fn respawned_target_does_not_bind_stale_reference_across_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local target = Instance.new("Part")
        target.Name = "Target"
        target.Anchored = true
        target.Parent = workspace
        local other = Instance.new("Part")
        other.Name = "Other"
        other.Anchored = true
        other.Parent = workspace
        for _, name in ipairs({"Link", "Updated"}) do
            local v = Instance.new("ObjectValue")
            v.Name = name
            v.Value = target
            v.Parent = workspace
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    session
        .client(a)
        .unwrap()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.05);

    session
        .server()
        .run_extra_script(
            r#"local old = workspace.Target
            old:Destroy()
            local fresh = Instance.new("Part")
            fresh.Name = "Target"
            fresh.Anchored = true
            fresh.Parent = workspace
            workspace.Updated.Value = fresh"#,
        )
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to_destroyed(session.client(b).unwrap(), "Link", "Target");
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Updated", Some("Target"));
    }

    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(c).unwrap(), "Link", None);
    assert_reference_to(session.client(c).unwrap(), "Updated", Some("Target"));
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to_destroyed(session.client(b).unwrap(), "Link", "Target");

    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Other"));
    }

    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Target")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
    }
}

/// A character respawn replaces the character references on both clients
/// with the new character copy, leaving no reference to the destroyed one.
#[test]
fn character_respawn_rebinds_character_references_on_both_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        local link = Instance.new("ObjectValue")
        link.Name = "CharLink"
        link.Parent = workspace
        Players.PlayerAdded:Connect(function(p)
            if p.Name == "A" then
                p.CharacterAdded:Connect(function(character)
                    link.Value = character
                end)
            end
        end)
        task.wait(0.5)
        Players.A:LoadCharacter()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.2);
    let character_of = |dm: &DataModel| -> InstanceId {
        let w = dm.runtime().world();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.find_first_child(players, "A", false).unwrap();
        w.dom.ref_property(player, "Character").unwrap()
    };
    for index in [a, b] {
        let dm = session.client(index).unwrap();
        let first = character_of(dm);
        assert_eq!(
            dm.runtime()
                .world()
                .dom
                .ref_property(reference_holder(dm, "CharLink"), "Value"),
            Some(first)
        );
        assert_eq!(workspace_child(dm, "A"), Some(first));
    }
    let first_a = character_of(session.client(a).unwrap());
    let first_b = character_of(session.client(b).unwrap());

    session.run_for(0.5);
    for index in [a, b] {
        let dm = session.client(index).unwrap();
        let next = character_of(dm);
        assert_eq!(
            dm.runtime()
                .world()
                .dom
                .ref_property(reference_holder(dm, "CharLink"), "Value"),
            Some(next)
        );
        assert_eq!(workspace_child(dm, "A"), Some(next));
        let old = if index == a { first_a } else { first_b };
        assert_ne!(next, old);
        assert!(dm.runtime().world().dom.is_destroyed(old));
    }
}

/// A leaving owner loses the assembly; the server takes it back and both
/// remaining clients see it fall.
#[test]
fn owner_leaving_returns_the_assembly_to_the_server() {
    let mut session = session_with(CRATE_SETUP, &["A", "B"], 1.0, &Options::default());
    session
        .server()
        .run_extra_script("workspace.Crate:SetNetworkOwner(game.Players.A)")
        .unwrap();
    drag(session.client_mut(0).unwrap(), (30.0, 8.0, 20.0));
    session.run_for(2.0);
    let held = crate_position(session.server());
    assert!(
        held.distance(glam::Vec3::new(30.0, 8.0, 20.0)) < 0.5,
        "{held}"
    );
    assert!(session.leave(0));
    session.run_for(1.5);
    let dropped = crate_position(session.server());
    assert!(
        dropped.y < 6.0,
        "the server simulates the crate after its owner left: {dropped}"
    );
    let seen = crate_position(session.client(1).unwrap());
    assert!(
        seen.distance(dropped) < 0.5,
        "the remaining client follows the server: {seen} vs {dropped}"
    );
}

#[test]
fn local_reference_to_replicated_target_clears_and_rebinds_across_clients() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local function part(name)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Parent = workspace
            return p
        end
        local target = part("Target")
        part("Other")
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = target
        link.Parent = workspace
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
    }

    session
        .client(a)
        .unwrap()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.05);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.server(), "Link", Some("Target"));

    session
        .server()
        .run_extra_script("workspace.Other.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.server(), "Link", Some("Target"));

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Other.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));

    session
        .server()
        .run_extra_script("workspace.Other.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Other:Destroy()")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.server(), "Link", Some("Target"));

    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(c).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.client(a).unwrap(), "Link", None);
}

#[test]
fn local_reference_cleared_to_nil_while_hidden_stays_nil_while_follower_rebinds() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local function part(name)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Parent = workspace
            return p
        end
        local target = part("Target")
        part("Other")
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Value = target
        link.Parent = workspace
        workspace:SetAttribute("phase", "start")
        "#,
    );
    add_local_script(
        &server,
        "LinkControl",
        r#"
        local ws = workspace
        local me = game.Players.LocalPlayer
        local link = ws:WaitForChild("Link")
        local rs = game:GetService("RunService")
        local last = nil
        rs.Heartbeat:Connect(function()
            local phase = ws:GetAttribute("phase")
            if phase == last then return end
            last = phase
            if me.Name ~= "A" then return end
            if phase == "other" then
                link.Value = ws.Other
            elseif phase == "clear" then
                link.Value = nil
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));

    session
        .server()
        .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    assert_reference_to(session.client(b).unwrap(), "Link", None);

    session
        .server()
        .run_extra_script("workspace:SetAttribute('phase', 'other')")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", Some("Other"));
    assert_reference_to(session.client(b).unwrap(), "Link", None);
    {
        let server = session.server();
        let world = server.runtime().world();
        let ws = world.dom.find_service("Workspace").unwrap();
        let link = world.dom.find_first_child(ws, "Link", false).unwrap();
        let target = world.dom.ref_property(link, "Value").unwrap();
        assert_eq!(world.dom.name(target), "Target");
    }

    session
        .server()
        .run_extra_script("workspace:SetAttribute('phase', 'clear')")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    assert_reference_to(session.client(b).unwrap(), "Link", None);

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    assert_reference_to(session.client(a).unwrap(), "Link", None);
    assert_reference_to(session.client(b).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.server(), "Link", Some("Target"));

    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(c).unwrap(), "Link", Some("Target"));
    assert_reference_to(session.client(a).unwrap(), "Link", None);

    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Other")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Other"));
    }

    session
        .server()
        .run_extra_script("workspace.Link.Value = workspace.Target")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        assert_reference_to(session.client(index).unwrap(), "Link", Some("Target"));
    }
}

#[test]
fn reference_written_while_hidden_binds_clients_and_late_join() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local storage = game:GetService("ServerStorage")
        local target = Instance.new("Part")
        target.Name = "Target"
        target.Anchored = true
        target.Parent = storage
        local other = Instance.new("Part")
        other.Name = "Other"
        other.Anchored = true
        other.Parent = workspace
        local link = Instance.new("ObjectValue")
        link.Name = "Link"
        link.Parent = workspace
        local stored = Instance.new("ObjectValue")
        stored.Name = "StoredLink"
        stored.Parent = storage
        local otherLink = Instance.new("ObjectValue")
        otherLink.Name = "OtherLink"
        otherLink.Value = other
        otherLink.Parent = workspace
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
        assert_reference_to(session.client(index).unwrap(), "OtherLink", Some("Other"));
    }

    session
        .server()
        .run_extra_script(
            r#"local storage = game:GetService("ServerStorage")
            workspace.Link.Value = storage.Target
            storage.StoredLink.Value = storage.Target"#,
        )
        .unwrap();
    session.run_for(0.1);
    for index in [a, b] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
        assert_reference_to(session.client(index).unwrap(), "OtherLink", Some("Other"));
    }
    {
        let server = session.server();
        let world = server.runtime().world();
        let ws = world.dom.find_service("Workspace").unwrap();
        let storage = world.dom.find_service("ServerStorage").unwrap();
        let target = world
            .dom
            .find_first_child(storage, "Target", false)
            .unwrap();
        let link = world.dom.find_first_child(ws, "Link", false).unwrap();
        let stored = world
            .dom
            .find_first_child(storage, "StoredLink", false)
            .unwrap();
        assert_eq!(world.dom.ref_property(link, "Value"), Some(target));
        assert_eq!(world.dom.ref_property(stored, "Value"), Some(target));
    }

    let c = session.join("C", 3).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(c).unwrap(), "Link", None);
    assert_reference_to(session.client(c).unwrap(), "OtherLink", Some("Other"));

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').StoredLink.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
        assert_reference_to(session.client(index).unwrap(), "StoredLink", None);
        assert_reference_to(session.client(index).unwrap(), "OtherLink", Some("Other"));
    }

    let d = session.join("D", 4).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(d).unwrap(), "Link", None);
    assert_reference_to(session.client(d).unwrap(), "StoredLink", None);
    assert_reference_to(session.client(d).unwrap(), "OtherLink", Some("Other"));

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target.Parent = workspace")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c, d] {
        let dm = session.client(index).unwrap();
        assert_reference_to(dm, "Link", Some("Target"));
        assert_reference_to(dm, "StoredLink", Some("Target"));
        assert_reference_to(dm, "OtherLink", Some("Other"));
        let world = dm.runtime().world();
        let ws = world.dom.find_service("Workspace").unwrap();
        let link = world.dom.find_first_child(ws, "Link", false).unwrap();
        let stored = world.dom.find_first_child(ws, "StoredLink", false).unwrap();
        let target = workspace_child(dm, "Target").unwrap();
        assert_eq!(world.dom.ref_property(link, "Value"), Some(target));
        assert_eq!(world.dom.ref_property(stored, "Value"), Some(target));
    }

    session
        .server()
        .run_extra_script("workspace.Target.Parent = game:GetService('ServerStorage')")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c, d] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
        assert_reference_to(session.client(index).unwrap(), "StoredLink", None);
        assert_reference_to(session.client(index).unwrap(), "OtherLink", Some("Other"));
    }

    session
        .server()
        .run_extra_script("game:GetService('ServerStorage').Target:Destroy()")
        .unwrap();
    session.run_for(0.1);
    for index in [a, b, c, d] {
        assert_reference_to(session.client(index).unwrap(), "Link", None);
        assert_reference_to(session.client(index).unwrap(), "StoredLink", None);
        assert_reference_to(session.client(index).unwrap(), "OtherLink", Some("Other"));
    }
    let e = session.join("E", 5).unwrap();
    session.run_for(0.2);
    assert_reference_to(session.client(e).unwrap(), "Link", None);
    assert_reference_to(session.client(e).unwrap(), "StoredLink", None);
    assert_reference_to(session.client(e).unwrap(), "OtherLink", Some("Other"));
}

#[test]
fn respawning_character_keeps_camera_subject_until_new_humanoid_then_fires_once() {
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
            if not p.Character then p.CharacterAdded:Wait() end
            task.wait(0.4)
            p:LoadCharacter()
        end)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local camera = workspace.CurrentCamera
        repeat task.wait() until camera.CameraSubject ~= nil
        local first = camera.CameraSubject
        local second = nil
        local events = {}
        camera:GetPropertyChangedSignal("CameraSubject"):Connect(function()
            local s = camera.CameraSubject
            table.insert(events, if s == nil then "nil" elseif s == first then "old" elseif s == second then "new" else "other")
        end)
        me.CharacterRemoving:Connect(function()
            print("removing", camera.CameraSubject == first, camera.CameraSubject == nil, #events)
        end)
        me.CharacterAdded:Connect(function(character)
            local humanoid = character:WaitForChild("Humanoid")
            second = humanoid
            print("added", camera.CameraSubject == first, camera.CameraSubject == nil, camera.CameraSubject == humanoid, #events)
            task.wait()
            print("after", camera.CameraSubject == humanoid, #events)
        end)
        task.wait(1)
        print("final", camera.CameraSubject ~= nil, camera.CameraSubject == second, table.concat(events, ","))
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    session.run_for(1.5);
    let log = lines(session.client(a).unwrap());
    assert_eq!(
        log,
        [
            "removing true false 0",
            "added true false false 0",
            "after true 1",
            "final true true new",
        ]
    );
}
