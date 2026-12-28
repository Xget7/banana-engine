use crate::tests::*;

fn set_streaming(server: &Server, enabled: bool) {
    let ws = service(server, "Workspace");
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(ws, "StreamingEnabled", rook_types::Value::Bool(enabled))
        .unwrap();
}

fn add_named_part(server: &Server, parent: InstanceId, class: &str, name: &str) -> InstanceId {
    add_under(server, parent, class, name, "")
}

fn run_script(session: &Session, source: &str) -> Vec<String> {
    session.server().run_extra_script(source).unwrap();
    lines(session.server())
}

fn foci(session: &Session, player: InstanceId) -> Vec<InstanceId> {
    session.server().runtime().world().replication_foci(player)
}

#[test]
fn server_replication_focus_methods_validate_and_track() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_streaming(&server, true);
    let ws = service(&server, "Workspace");
    let part_a = add_named_part(&server, ws, "Part", "FocusA");
    let part_b = add_named_part(&server, ws, "Part", "FocusB");
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.1);
    let player_a = session.player(0).unwrap();

    let log = run_script(
        &session,
        r#"
        local Players = game:GetService("Players")
        local p = Players:GetPlayerByUserId(1)
        local a = workspace:WaitForChild("FocusA")
        local b = workspace:WaitForChild("FocusB")
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        print("stream", workspace.StreamingEnabled)
        probe("addA", function() return p:AddReplicationFocus(a) end)
        probe("addARepeat", function() return p:AddReplicationFocus(a) end)
        probe("addB", function() return p:AddReplicationFocus(b) end)
        "#,
    );
    assert_eq!(
        log,
        [
            "stream true",
            "addA true nil",
            "addARepeat true nil",
            "addB true nil"
        ]
    );
    assert_eq!(foci(&session, player_a), [part_a, part_b]);

    let log = run_script(
        &session,
        r#"
        local p = game:GetService("Players"):GetPlayerByUserId(1)
        local a = workspace.FocusA
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        probe("removeUnknown", function() return p:RemoveReplicationFocus(Instance.new("Part")) end)
        probe("removeA", function() return p:RemoveReplicationFocus(a) end)
        probe("removeARepeat", function() return p:RemoveReplicationFocus(a) end)
        "#,
    );
    assert_eq!(
        log,
        [
            "removeUnknown true nil",
            "removeA true nil",
            "removeARepeat true nil"
        ]
    );
    assert_eq!(foci(&session, player_a), [part_b]);

    let log = run_script(
        &session,
        r#"
        local ok, err = pcall(function()
            return game:GetService("Players"):GetPlayerByUserId(1):AddReplicationFocus(workspace.FocusA)
        end)
        print("addAgain", ok, tostring(err))
        "#,
    );
    assert_eq!(log, ["addAgain true nil"]);
    assert_eq!(foci(&session, player_a), [part_b, part_a]);

    let log = run_script(
        &session,
        r#"
        local p = game:GetService("Players"):GetPlayerByUserId(1)
        local a = workspace.FocusA
        local folder = Instance.new("Folder")
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        probe("missingAdd", function() return p:AddReplicationFocus() end)
        probe("nilAdd", function() return p:AddReplicationFocus(nil) end)
        probe("missingRemove", function() return p:RemoveReplicationFocus() end)
        probe("nilRemove", function() return p:RemoveReplicationFocus(nil) end)
        probe("wrongClassAdd", function() return p:AddReplicationFocus(folder) end)
        probe("wrongValueAdd", function() return p:AddReplicationFocus({}) end)
        probe("wrongClassRemove", function() return p:RemoveReplicationFocus(folder) end)
        probe("wrongValueRemove", function() return p:RemoveReplicationFocus("x") end)
        probe("wrongReceiverAdd", function() return workspace:AddReplicationFocus(a) end)
        probe("wrongReceiverRemove", function() return workspace:RemoveReplicationFocus(a) end)
        local gone = Instance.new("Part")
        gone:Destroy()
        probe("destroyedAdd", function() return p:AddReplicationFocus(gone) end)
        probe("destroyedRemove", function() return p:RemoveReplicationFocus(gone) end)
        "#,
    );
    for expected in [
        "missingAdd false Argument 1 missing or nil",
        "nilAdd false Invalid replication focus",
        "missingRemove false Argument 1 missing or nil",
        "nilRemove false Invalid replication focus",
        "wrongClassAdd false Invalid replication focus",
        "wrongValueAdd false Unable to cast value to Object",
        "wrongClassRemove false Invalid replication focus",
        "wrongValueRemove false Unable to cast value to Object",
        "destroyedAdd true nil",
        "destroyedRemove true nil",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    for (wrong, member) in [
        ("wrongReceiverAdd", "AddReplicationFocus"),
        ("wrongReceiverRemove", "RemoveReplicationFocus"),
    ] {
        assert!(
            log.iter()
                .any(|l| l.starts_with(&format!("{wrong} false ")) && l.contains(member)),
            "missing {wrong} in {log:?}"
        );
    }
    assert_eq!(log.len(), 12);
    assert_eq!(foci(&session, player_a), [part_b, part_a]);

    let log = run_script(&session, "workspace.FocusB:Destroy()");
    assert!(log.is_empty(), "{log:?}");
    assert_eq!(foci(&session, player_a), [part_a]);

    let log = run_script(&session, "workspace.FocusA:Destroy()");
    assert!(log.is_empty(), "{log:?}");
    assert!(foci(&session, player_a).is_empty());
}

const DISABLED_FOCUS: &str = r#"
local p = game:GetService("Players"):GetPlayers()[1]
local a = workspace:WaitForChild("FocusA")
local folder = Instance.new("Folder")
local function probe(label, fn)
    local ok, err = pcall(fn)
    print(label, ok, tostring(err))
end
print("stream", workspace.StreamingEnabled)
for _, method in { "AddReplicationFocus", "RemoveReplicationFocus" } do
    probe("part", function() return p[method](p, a) end)
    probe("nil", function() return p[method](p, nil) end)
    probe("folder", function() return p[method](p, folder) end)
    probe("missing", function() return p[method](p) end)
    probe("string", function() return p[method](p, "x") end)
end
"#;

const DISABLED_FOCUS_ROWS: [&str; 11] = [
    "stream false",
    "part false Workspace.StreamingEnabled is false, cannot AddReplicationFocus",
    "nil false Invalid replication focus",
    "folder false Invalid replication focus",
    "missing false Argument 1 missing or nil",
    "string false Unable to cast value to Object",
    "part false Workspace.StreamingEnabled is false, cannot RemoveReplicationFocus",
    "nil false Invalid replication focus",
    "folder false Invalid replication focus",
    "missing false Argument 1 missing or nil",
    "string false Unable to cast value to Object",
];

#[test]
fn replication_focus_is_refused_on_both_sides_when_streaming_is_disabled() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_streaming(&server, false);
    let ws = service(&server, "Workspace");
    add_named_part(&server, ws, "Part", "FocusA");
    add_local_script(&server, "FocusClient", DISABLED_FOCUS);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.5);
    let player_a = session.player(0).unwrap();
    assert_eq!(run_script(&session, DISABLED_FOCUS), DISABLED_FOCUS_ROWS);
    assert_eq!(lines(session.client(0).unwrap()), DISABLED_FOCUS_ROWS);
    assert!(foci(&session, player_a).is_empty());
}

#[test]
fn client_replication_focus_calls_are_noops_and_validate_inputs() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_streaming(&server, true);
    let ws = service(&server, "Workspace");
    let part_a = add_named_part(&server, ws, "Part", "FocusA");
    add_named_part(&server, ws, "Part", "FocusB");
    add_local_script(
        &server,
        "FocusClient",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        repeat task.wait() until #Players:GetPlayers() >= 2
            and workspace:FindFirstChild("FocusA") ~= nil
            and workspace:FindFirstChild("FocusB") ~= nil
        task.wait(0.2)
        local a = workspace.FocusA
        local b = workspace.FocusB
        local folder = Instance.new("Folder")
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(me.Name, label, ok, tostring(err))
        end
        local other = Players:FindFirstChild(me.Name == "A" and "B" or "A")
        probe("addSelf", function() return me:AddReplicationFocus(a) end)
        probe("removeSelf", function() return me:RemoveReplicationFocus(a) end)
        probe("addOther", function() return other:AddReplicationFocus(b) end)
        probe("removeOther", function() return other:RemoveReplicationFocus(b) end)
        probe("missing", function() return me:AddReplicationFocus() end)
        probe("wrongClass", function() return me:RemoveReplicationFocus(folder) end)
        print(me.Name, "done")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.2);
    let player_a = session.player(0).unwrap();
    let player_b = session.player(1).unwrap();
    let server_log = run_script(
        &session,
        r#"
        local ok, err = pcall(function()
            return game:GetService("Players").A:AddReplicationFocus(workspace.FocusA)
        end)
        print("serverAdd", ok, tostring(err))
        "#,
    );
    assert_eq!(server_log, ["serverAdd true nil"]);
    assert_eq!(foci(&session, player_a), [part_a]);
    assert!(foci(&session, player_b).is_empty());
    session.run_for(0.8);
    for (index, name) in [(0, "A"), (1, "B")] {
        let log = lines(session.client(index).unwrap());
        for expected in [
            format!("{name} addSelf true nil"),
            format!("{name} removeSelf true nil"),
            format!("{name} addOther true nil"),
            format!("{name} removeOther true nil"),
            format!("{name} missing false Argument 1 missing or nil"),
            format!("{name} wrongClass false Invalid replication focus"),
            format!("{name} done"),
        ] {
            assert!(log.contains(&expected), "missing {expected:?} in {log:?}");
        }
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let local = w.dom.local_player().unwrap();
        assert!(w.replication_foci(local).is_empty());
    }
    assert_eq!(foci(&session, player_a), [part_a]);
    assert!(foci(&session, player_b).is_empty());
}

#[test]
fn replication_focus_lifetime_is_per_player_and_cleans_up_on_leave_and_rejoin() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_streaming(&server, true);
    let ws = service(&server, "Workspace");
    let part_a = add_named_part(&server, ws, "Part", "FocusA");
    let part_b = add_named_part(&server, ws, "Part", "FocusB");
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.1);
    let old_a = session.player(0).unwrap();
    let log = run_script(
        &session,
        r#"
        local ok, err = pcall(function()
            return game:GetService("Players").A:AddReplicationFocus(workspace.FocusA)
        end)
        print("a", ok, tostring(err))
        "#,
    );
    assert_eq!(log, ["a true nil"]);
    assert_eq!(foci(&session, old_a), [part_a]);

    session.join("B", 2).unwrap();
    session.run_for(0.1);
    let player_b = session.player(1).unwrap();
    let log = run_script(
        &session,
        r#"
        local Players = game:GetService("Players")
        local a = workspace.FocusA
        local b = workspace.FocusB
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        probe("addB", function() return Players.B:AddReplicationFocus(b) end)
        probe("removeUnknown", function() return Players.B:RemoveReplicationFocus(a) end)
        probe("addCross", function() return Players.B:AddReplicationFocus(a) end)
        "#,
    );
    assert_eq!(
        log,
        [
            "addB true nil",
            "removeUnknown true nil",
            "addCross true nil"
        ]
    );
    assert_eq!(foci(&session, old_a), [part_a]);
    assert_eq!(foci(&session, player_b), [part_b, part_a]);

    run_script(&session, "workspace.FocusA:Destroy()");
    assert!(foci(&session, old_a).is_empty());
    assert_eq!(foci(&session, player_b), [part_b]);

    let log = run_script(
        &session,
        r#"
        local ok, err = pcall(function()
            return game:GetService("Players").A:AddReplicationFocus(workspace.FocusB)
        end)
        print("addToA", ok, tostring(err))
        "#,
    );
    assert_eq!(log, ["addToA true nil"]);
    assert_eq!(foci(&session, old_a), [part_b]);
    assert_eq!(foci(&session, player_b), [part_b]);

    assert!(session.leave(0));
    session.run_for(0.1);
    assert!(!session.is_connected(0));
    assert!(foci(&session, old_a).is_empty());
    assert_eq!(foci(&session, player_b), [part_b]);

    let a2 = session.join("A", 1).unwrap();
    session.run_for(0.1);
    let new_a = session.player(a2).unwrap();
    assert_ne!(new_a, old_a);
    assert!(foci(&session, new_a).is_empty());
    assert_eq!(foci(&session, player_b), [part_b]);

    let c = session.join("C", 3).unwrap();
    session.run_for(0.1);
    let player_c = session.player(c).unwrap();
    assert!(foci(&session, player_c).is_empty());
    assert_eq!(foci(&session, player_b), [part_b]);
    for index in [1, a2, c] {
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let local = w.dom.local_player().unwrap();
        assert!(w.replication_foci(local).is_empty());
    }
}

#[test]
fn a_streamed_player_receives_what_is_around_its_character_or_replication_focus() {
    let mut server = Server::new(&Options::default()).unwrap();
    set_streaming(&server, true);
    add_script(
        &server,
        "ServerScriptService",
        "World",
        r#"
        for name, x in { Near = 40, Far = 4000 } do
            local part = Instance.new("Part")
            part.Name, part.Anchored, part.Position = name, true, Vector3.new(x, 0, 0)
            part.Parent = workspace
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(1.0);
    let held = |session: &Session| {
        let client = session.client(0).unwrap();
        let w = client.runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        ["Near", "Far"].map(|name| w.dom.find_first_child(ws, name, false).is_some())
    };
    assert_eq!(held(&session), [true, false]);
    session
        .server()
        .run_extra_script(r#"game.Players.A.ReplicationFocus = workspace.Far"#)
        .unwrap();
    session.run_for(0.1);
    assert_eq!(held(&session), [true, true]);
}
