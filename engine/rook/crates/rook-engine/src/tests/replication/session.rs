use crate::session::host::{ServerHost, ToClient, ToServer};
use crate::tests::*;
use rook_lua::{NetValue, RemoteKind, RemoteMessage};

#[test]
fn session_join_runs_local_scripts_where_roblox_does() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        game.Players.PlayerAdded:Connect(function(p)
            print("server: joined", p.Name, p.UserId, #p.PlayerGui:GetChildren())
        end)
        task.wait(0.2)
        local part = Instance.new("Part")
        part.Name = "Late"
        part.Parent = workspace
        "#,
    );
    let ss = service(&server, "ServerStorage");
    add_under(&server, ss, "Folder", "Secret", "");
    let gui = service(&server, "StarterGui");
    let screen = add_under(&server, gui, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "HudScript",
        r#"
        local rs = game:GetService("RunService")
        print("gui:", game.Players.LocalPlayer.Name, rs:IsClient(), rs:IsServer(), script:GetFullName())
        print("gui: secret visible?", game:GetService("ServerStorage"):FindFirstChild("Secret") ~= nil)
        print("gui: late part", workspace:WaitForChild("Late").ClassName)
        "#,
    );
    let sp = service(&server, "StarterPlayer");
    let sps = server
        .runtime
        .world()
        .dom
        .find_first_child(sp, "StarterPlayerScripts", false);
    let sps = sps.unwrap_or_else(|| {
        add_under(
            &server,
            sp,
            "StarterPlayerScripts",
            "StarterPlayerScripts",
            "",
        )
    });
    add_under(
        &server,
        sps,
        "LocalScript",
        "Control",
        "print('player scripts:', script.Parent.ClassName)",
    );
    let rf = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        rf,
        "LocalScript",
        "Loading",
        "print('replicated first')",
    );
    let ws = service(&server, "Workspace");
    add_under(
        &server,
        ws,
        "LocalScript",
        "Nope",
        "print('workspace local script must not run')",
    );
    server.start();

    let mut session = Session::new(server, Options::default());
    let index = session.join("Builderman", 156).unwrap();
    session.run_for(1.0);

    let server_log = lines(session.server());
    // StarterGui is copied when the character spawns (creator-docs
    // StarterGui), after PlayerAdded.
    assert_eq!(server_log, ["server: joined Builderman 156 0"]);
    let mut client_log = lines(session.client(index).unwrap());
    client_log.sort();
    assert_eq!(
        client_log,
        [
            "gui: Builderman true false Players.Builderman.PlayerGui.Hud.HudScript",
            "gui: late part Part",
            "gui: secret visible? false",
            "player scripts: PlayerScripts",
            "replicated first",
        ]
    );
}

#[test]
fn a_client_knows_its_window_before_its_scripts_start() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rf = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        rf,
        "LocalScript",
        "Boot",
        r#"
        local screen = Instance.new("ScreenGui")
        screen.Parent = game.Players.LocalPlayer:WaitForChild("PlayerGui")
        print(workspace.CurrentCamera.ViewportSize.X, screen.AbsoluteSize.X)
        "#,
    );
    server.start();

    let options = Options {
        window: Some((1280, 720)),
        ..Options::default()
    };
    let mut session = Session::new(server, options);
    let index = session.join("Builderman", 156).unwrap();
    assert_eq!(lines(session.client(index).unwrap()), ["1280 1280"]);
}

#[test]
fn remote_events_and_functions_cross_the_session() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteEvent", "Ping", "");
    add_under(&server, rs, "RemoteFunction", "Ask", "");
    let ws = service(&server, "Workspace");
    add_under(&server, ws, "Part", "Target", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        rs.Ping.OnServerEvent:Connect(function(player, data, part, fn)
            print("server got", player.Name, data.a, data.list[2], part == workspace.Target, fn)
            rs.Ping:FireClient(player, "pong", workspace.Target)
        end)
        rs.Ask.OnServerInvoke = function(player, n)
            if n < 0 then error("negative!") end
            task.wait(0.1)
            return n * 2, player.Name
        end
        print(pcall(function() rs.Ping:FireServer() end))
        "#,
    );
    add_local_script(
        &server,
        "Client",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        rs.Ping.OnClientEvent:Connect(function(word, part)
            print("client got", word, part == workspace.Target)
        end)
        rs.Ping:FireServer({ a = 1, list = { 10, 20 } }, workspace.Target, function() end)
        print("invoke", rs.Ask:InvokeServer(21))
        print("invoke error", pcall(function() return rs.Ask:InvokeServer(-1) end))
        local own = Instance.new("RemoteFunction", rs)
        task.spawn(function() print("own answered", pcall(own.InvokeServer, own)) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.0);
    let server_log = lines(session.server());
    let client_log = lines(session.client(index).unwrap());
    assert_eq!(
        server_log,
        [
            "false FireServer can only be called from the client",
            "server got Player1 1 20 true nil",
        ]
    );
    assert_eq!(
        client_log,
        [
            "client got pong true",
            "invoke 42 Player1",
            "invoke error false ServerScriptService.Main:8: negative!",
        ]
    );
}

/// A `buffer` sent through a remote arrives as the receiver's own copy
/// (creator-docs "Remote events and callbacks" lists buffers among the
/// values that pass), and the player's ping reads as a number.
#[test]
fn remote_buffers_arrive_as_copies() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteEvent", "Bytes", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        rs.Bytes.OnServerEvent:Connect(function(player, b, nested)
            print(typeof(b), buffer.len(b), buffer.readu8(b, 1), buffer.tostring(nested.inner))
            buffer.writeu8(b, 0, 99)
            rs.Bytes:FireClient(player, b)
            print(typeof(player:GetNetworkPing()))
        end)
        "#,
    );
    add_local_script(
        &server,
        "Client",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local mine = buffer.fromstring("abc")
        rs.Bytes.OnClientEvent:Connect(function(b)
            print(buffer.readu8(b, 0), buffer.readu8(mine, 0))
        end)
        rs.Bytes:FireServer(mine, { inner = buffer.fromstring("hi") })
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(lines(session.server()), ["buffer 3 98 hi", "number"]);
    assert_eq!(lines(session.client(index).unwrap()), ["99 97"]);
}

#[test]
fn input_mouse_and_click_detectors() {
    let mut server = Server::new(&Options::default()).unwrap();
    let ws = service(&server, "Workspace");
    let button = add_under(&server, ws, "Part", "Button", "");
    {
        let mut w = server.runtime.world_mut();
        // No character: reach is then measured from the camera.
        let players = w.dom.get_service("Players").unwrap();
        w.dom
            .set_property_by_name(players, "CharacterAutoLoads", Value::Bool(false))
            .unwrap();
        let cf = rook_types::CFrame::from_position(glam::Vec3::new(0.0, 0.0, -10.0));
        w.dom
            .set_property_by_name(button, "CFrame", Value::CFrame(cf))
            .unwrap();
        w.dom
            .set_property_by_name(
                button,
                "Size",
                Value::Vector3(rook_types::Vector3::new(4.0, 4.0, 1.0)),
            )
            .unwrap();
    }
    add_under(&server, button, "ClickDetector", "ClickDetector", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        "workspace.Button.ClickDetector.MouseClick:Connect(function(p) print('server click', p.Name) end)",
    );
    add_local_script(
        &server,
        "Input",
        r#"
        local uis = game:GetService("UserInputService")
        local mouse = game.Players.LocalPlayer:GetMouse()
        uis.InputBegan:Connect(function(input, processed)
            print("began", input.UserInputType.Name, input.KeyCode.Name, processed)
        end)
        uis.InputEnded:Connect(function(input)
            print("ended", input.UserInputType.Name, input.KeyCode.Name, input.UserInputState.Name)
        end)
        mouse.KeyDown:Connect(function(key) print("keydown", key, uis:IsKeyDown(Enum.KeyCode.W)) end)
        mouse.Button1Down:Connect(function() print("button1", mouse.Target and mouse.Target.Name, math.round(mouse.Hit.Position.Z)) end)
        local cd = workspace:WaitForChild("Button"):WaitForChild("ClickDetector")
        cd.MouseHoverEnter:Connect(function(p) print("hover", p.Name) end)
        cd.MouseClick:Connect(function(p) print("client click", p.Name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Clicker", 7).unwrap();
    {
        let client = session.client_mut(index).unwrap();
        client.set_viewport(800, 600);
        let camera = client.current_camera().unwrap();
        client.set_property(
            camera,
            "CFrame",
            Value::CFrame(rook_types::CFrame::IDENTITY),
        );
    }
    session.run_for(0.1);
    session.input(
        index,
        InputEvent::Key {
            code: "W".into(),
            down: true,
        },
    );
    session.input(
        index,
        InputEvent::Key {
            code: "W".into(),
            down: false,
        },
    );
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: true,
        },
    );
    session.input(
        index,
        InputEvent::MouseButton {
            button: 1,
            down: false,
        },
    );
    session.run_for(0.1);
    let client = lines(session.client(index).unwrap());
    let server_log = lines(session.server());
    assert_eq!(
        client,
        [
            "began Keyboard W false",
            "keydown w true",
            "ended Keyboard W End",
            "hover Clicker",
            "began MouseButton1 None false",
            "button1 Button -10",
            "ended MouseButton1 None End",
            "client click Clicker",
        ]
    );
    assert_eq!(server_log, ["server click Clicker"]);
}

/// Measured: the mouse looks through the local player's whole Character
/// model, a part put in it included, so a click reaches the button behind
/// it; an NPC's body would block it.
#[test]
fn clicks_pass_through_ones_own_character() {
    let mut server = Server::new(&Options::default()).unwrap();
    {
        let mut w = server.runtime.world_mut();
        let players = w.dom.get_service("Players").unwrap();
        w.dom
            .set_property_by_name(players, "CharacterAutoLoads", Value::Bool(false))
            .unwrap();
    }
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local function part(name, z, parent)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(4, 4, 1)
            p.Position = Vector3.new(0, 0, z)
            p.Parent = parent
            return p
        end
        local button = part("Button", -10, workspace)
        Instance.new("ClickDetector", button).MouseClick:Connect(function(p) print("server click", p.Name) end)
        game.Players.PlayerAdded:Connect(function(player)
            local body = Instance.new("Model")
            body.Name = player.Name
            part("Shield", -5, body)
            body.Parent = workspace
            player.Character = body
        end)
        "#,
    );
    add_local_script(
        &server,
        "Input",
        r#"
        local mouse = game.Players.LocalPlayer:GetMouse()
        mouse.Button1Down:Connect(function() print("button1", mouse.Target and mouse.Target.Name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Clicker", 7).unwrap();
    {
        let client = session.client_mut(index).unwrap();
        client.set_viewport(800, 600);
        let camera = client.current_camera().unwrap();
        client.set_property(
            camera,
            "CFrame",
            Value::CFrame(rook_types::CFrame::IDENTITY),
        );
    }
    session.run_for(0.3);
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    for down in [true, false] {
        session.input(index, InputEvent::MouseButton { button: 1, down });
    }
    session.run_for(0.1);
    assert_eq!(lines(session.client(index).unwrap()), ["button1 Button"]);
    assert_eq!(lines(session.server()), ["server click Clicker"]);
}

#[test]
fn player_gui_from_the_server_reaches_only_its_player() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Give",
        r#"
        local Players = game:GetService("Players")
        local function give(p, name)
            local gui = Instance.new("ScreenGui")
            gui.Name = name
            Instance.new("Frame", gui)
            gui.Parent = p.PlayerGui
        end
        Players.PlayerAdded:Connect(function(p) give(p, "Early") end)
        task.wait(0.3)
        for _, p in Players:GetPlayers() do give(p, "Late") end
        task.wait(0.3)
        Players.A:LoadCharacter()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    let b = session.join("B", 2).unwrap();
    // Each client's view of every player's PlayerGui.
    let guis = |session: &Session, index| {
        let w = session.client(index).unwrap().runtime.world();
        let dom = &w.dom;
        let players = dom.find_service("Players").unwrap();
        let mut seen = Vec::new();
        for &p in dom.children(players) {
            if let Some(gui) = dom.find_first_child(p, "PlayerGui", false) {
                for &g in dom.children(gui) {
                    seen.push(format!("{}.{}", dom.name(p), dom.name(g)));
                }
            }
        }
        seen
    };
    session.run_for(0.5);
    // The first spawn keeps what PlayerAdded gave.
    assert_eq!(guis(&session, a), ["A.Early", "A.Late"]);
    assert_eq!(guis(&session, b), ["B.Early", "B.Late"]);
    session.run_for(0.3);
    // A later spawn resets them.
    assert!(guis(&session, a).is_empty());
    assert_eq!(guis(&session, b), ["B.Early", "B.Late"]);
}

/// A ClickDetector's reach is measured from the character's root part,
/// whatever it is called: here a body with a Torso and no
/// HumanoidRootPart stands beside a detector the camera is too far from.
#[test]
fn click_detectors_reach_from_a_torso_root() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        game.Players.CharacterAutoLoads = false
        local button = Instance.new("Part")
        button.Name = "Button"
        button.Anchored = true
        button.Size = Vector3.new(4, 4, 1)
        button.CFrame = CFrame.new(0, 0, -10)
        local cd = Instance.new("ClickDetector")
        cd.MaxActivationDistance = 5
        cd.Parent = button
        button.Parent = workspace
        game.Players.PlayerAdded:Connect(function(p)
            local body = Instance.new("Model")
            body.Name = p.Name
            local torso = Instance.new("Part")
            torso.Name = "Torso"
            torso.Anchored = true
            torso.CanQuery = false
            torso.CFrame = CFrame.new(3, 0, -7)
            torso.Parent = body
            Instance.new("Humanoid").Parent = body
            body.Parent = workspace
            p.Character = body
        end)
        "#,
    );
    add_local_script(
        &server,
        "Input",
        r#"
        local cd = workspace:WaitForChild("Button"):WaitForChild("ClickDetector")
        cd.MouseHoverEnter:Connect(function(p) print("hover", p.Name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Clicker", 7).unwrap();
    session.run_for(0.2);
    {
        let client = session.client_mut(index).unwrap();
        client.set_viewport(800, 600);
        let camera = client.current_camera().unwrap();
        client.set_property(
            camera,
            "CFrame",
            Value::CFrame(rook_types::CFrame::IDENTITY),
        );
    }
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    session.run_for(0.1);
    let client = session.client(index).unwrap();
    assert_eq!(lines(client), ["hover Clicker"]);
    assert_eq!(client.cursor_look(), crate::CursorLook::DetectorHand);
}

/// The mouse looks under the cursor again only when the camera, the
/// cursor or the world changed, and Mouse fires no Changed for what it
/// writes (measured in Studio: none while the cursor and camera moved).
#[test]
fn the_mouse_looks_again_only_when_something_changed() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        game.Players.CharacterAutoLoads = false
        local wall = Instance.new("Part")
        wall.Name = "Wall"
        wall.Anchored = true
        wall.Size = Vector3.new(8, 8, 1)
        wall.CFrame = CFrame.new(0, 0, -10)
        wall.Parent = workspace
        task.wait(0.5)
        wall.CFrame = CFrame.new(0, 0, -20)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local mouse = game.Players.LocalPlayer:GetMouse()
        mouse.Changed:Connect(function(name) print("changed", name) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 7).unwrap();
    session.run_for(0.1);
    {
        let client = session.client_mut(index).unwrap();
        client.set_viewport(800, 600);
        let camera = client.current_camera().unwrap();
        let cf = rook_types::CFrame::IDENTITY;
        client.set_property(camera, "CFrame", Value::CFrame(cf));
    }
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    session.run_for(0.05);
    let looks = |session: &Session| session.client(index).unwrap().input.looks;
    let target_z = |session: &Session| {
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let mouse = w.input.mouse_object.unwrap();
        w.dom
            .cframe_property(mouse, "Hit")
            .unwrap()
            .position
            .z
            .round()
    };
    let before = looks(&session);
    session.run_for(0.2);
    assert_eq!(looks(&session), before, "idle frames looked again");
    assert_eq!(target_z(&session), -10.0);
    session.run_for(0.4);
    assert_eq!(target_z(&session), -20.0);
    assert!(lines(session.client(index).unwrap()).is_empty());
}

/// Server and client build their physics world as they start, so the
/// first query (a script's first ray, the client's first mouse ray)
/// doesn't build it in a frame.
#[test]
fn the_physics_world_is_built_while_loading() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        "game.Players.CharacterAutoLoads = false",
    );
    server.start();
    let built = |dm: &DataModel| dm.runtime().world().physics.is_built();
    assert!(built(&server), "the server's world isn't built");
    let mut session = Session::new(server, Options::default());
    let index = session.join("Loader", 8).unwrap();
    assert!(
        built(session.client(index).unwrap()),
        "the client's world isn't built"
    );
}

#[test]
fn an_invoke_is_answered_only_by_the_client_it_was_sent_to() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteFunction", "Ask", "");
    server.start();
    let mut host = ServerHost::new(server);
    let (a, _) = host.join("A", 1).unwrap();
    let (b, _) = host.join("B", 2).unwrap();
    host.step();
    host.outgoing();
    host.server()
        .run_extra_script(
            r#"task.spawn(function()
                print("answer", game.ReplicatedStorage.Ask:InvokeClient(game.Players.A))
            end)"#,
        )
        .unwrap();
    let call = host
        .outgoing()
        .into_iter()
        .find_map(|(to, msg)| match msg {
            ToClient::Remote(RemoteMessage {
                kind: RemoteKind::InvokeClient { call, .. },
                ..
            }) => {
                assert_eq!(to, a);
                Some(call)
            }
            _ => None,
        })
        .expect("the invoke went out");
    let reply = |text: &str| {
        ToServer::Remote(RemoteMessage {
            remote: None,
            kind: RemoteKind::Reply { call, ok: true },
            args: vec![NetValue::String(text.into())],
        })
    };
    host.deliver(b, reply("forged"));
    host.step();
    assert!(lines(host.server()).is_empty());
    host.deliver(a, reply("real"));
    host.step();
    host.deliver(a, reply("again"));
    host.step();
    assert_eq!(lines(host.server()), ["answer real"]);
}

#[test]
fn a_broadcast_reaches_only_the_clients_connected_when_it_was_fired() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteEvent", "News", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local news = game.ReplicatedStorage.News
        news:FireAllClients("start")
        game.Players.PlayerAdded:Connect(function(player)
            news:FireAllClients("joined " .. player.Name)
        end)
        "#,
    );
    add_local_script(
        &server,
        "Listen",
        "game.ReplicatedStorage.News.OnClientEvent:Connect(function(text) print(text) end)",
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let a = session.join("A", 1).unwrap();
    session.run_for(0.2);
    session
        .server()
        .run_extra_script("game.ReplicatedStorage.News:FireAllClients('before B')")
        .unwrap();
    let b = session.join("B", 2).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(a).unwrap()),
        ["joined A", "before B", "joined B"]
    );
    assert_eq!(lines(session.client(b).unwrap()), ["joined B"]);
}

#[test]
fn remote_events_arrive_between_the_changes_in_the_order_the_server_made_them() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteEvent", "Ev", "");
    add_under(&server, rs, "RemoteEvent", "Go", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local shelf = Instance.new("Folder")
        shelf.Name = "Shelf"
        shelf.Parent = workspace
        rs.Go.OnServerEvent:Connect(function(player)
            local made = Instance.new("StringValue")
            made.Value = "first"
            made.Parent = shelf
            rs.Ev:FireClient(player, "made", made)
            made.Value = "second"
            shelf:SetAttribute("Order", 1)
            rs.Ev:FireClient(player, "attribute")
            shelf:SetAttribute("Order", 2)
            local brief = Instance.new("IntValue")
            brief.Name = "Brief"
            brief.Value = 7
            brief.Parent = shelf
            rs.Ev:FireClient(player, "brief")
            brief:Destroy()
            local secret = Instance.new("StringValue")
            secret.Name = "Secret"
            secret.Parent = shelf
            rs.Ev:FireClient(player, "secret")
            secret.Parent = game:GetService("ServerStorage")
            secret.Value = "hidden"
            secret:Destroy()
            rs.Ev:FireClient(player, "end")
        end)
        "#,
    );
    add_local_script(
        &server,
        "Client",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local shelf = workspace:WaitForChild("Shelf")
        shelf.ChildAdded:Connect(function(c)
            print("added", c.Name, c.Value)
        end)
        shelf.ChildRemoved:Connect(function(c)
            print("removed", c.Name)
        end)
        rs.Ev.OnClientEvent:Connect(function(label, made)
            print(label, made and made.Value, shelf:GetAttribute("Order"))
        end)
        rs.Go:FireServer()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "added Value second",
            "made second nil",
            "attribute nil 2",
            "added Brief 7",
            "brief nil 2",
            "removed Brief",
            "secret nil 2",
            "end nil 2",
        ]
    );
}

#[test]
fn remote_values_refusals_and_queued_events_read_as_in_studio() {
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    add_under(&server, rs, "RemoteEvent", "Queued", "");
    add_under(&server, rs, "RemoteFunction", "Ask", "");
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local function try(f)
            local ok, message = pcall(f)
            print(ok, ok and "" or (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        try(function() rs.Queued.OnClientEvent:Connect(print) end)
        try(function() rs.Ask.OnClientInvoke = print end)
        try(function() rs.Ask:InvokeClient(workspace) end)
        try(function() rs.Ask:InvokeClient() end)
        try(function() Instance.new("RemoteEvent").OnClientEvent:Connect(print) end)
        try(function() Instance.new("RemoteFunction").OnClientInvoke = print end)
        rs.Ask.OnServerInvoke = function(_, what, value)
            if what == "fail" then
                error(value)
            end
            local keys = {}
            for key in value do
                table.insert(keys, typeof(key) .. " " .. (string.gsub(tostring(key), "0x%x+", "0x")))
            end
            table.sort(keys)
            return table.concat(keys, ", ")
        end
        game.Players.PlayerAdded:Connect(function(player)
            for i = 1, 3 do
                rs.Queued:FireClient(player, i)
            end
        end)
        "#,
    );
    add_local_script(
        &server,
        "Client",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local function try(f)
            local ok, message = pcall(f)
            print(ok, ok and tostring(message) or (string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        for _, value in { { [2] = 1, [5] = 1 }, { 1, 2, x = 3 }, { [{}] = 1 } } do
            try(function() return rs.Ask:InvokeServer("keys", value) end)
        end
        local cycle = {}
        cycle.self = cycle
        try(function() rs.Ask:InvokeServer("keys", cycle) end)
        try(function() rs.Ask:InvokeServer("fail", {}) end)
        try(function() rs.Ask.OnClientInvoke = 5 end)
        try(function() rs.Ask.OnServerInvoke = print end)
        try(function() rs.Queued.OnServerEvent:Connect(print) end)
        try(function() Instance.new("RemoteEvent").OnServerEvent:Connect(print) end)
        try(function() Instance.new("RemoteFunction").OnServerInvoke = print end)
        task.wait(0.2)
        local seen = {}
        rs.Queued.OnClientEvent:Connect(function(i)
            table.insert(seen, i)
        end)
        print("at connect", table.concat(seen, " "))
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        [
            "false OnClientEvent can only be used on the client",
            "false OnClientInvoke can only be implemented on the client",
            "false Argument 1 is invalid: expected 'Player' instance type",
            "false Argument 1 missing or nil",
            "true ",
            "true ",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "true string 2, string 5",
            "true number 1, number 2",
            "true string <Table> (table: 0x)",
            "false tables cannot be cyclic",
            "false ",
            "true nil",
            "false OnServerInvoke can only be implemented on the server",
            "false OnServerEvent can only be used on the server",
            "true nil",
            "true nil",
            "at connect 1 2 3",
        ]
    );
}

#[test]
fn a_dropped_part_reports_both_touch_pairs_and_only_the_current_camera_glides() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_local_script(
        &server,
        "Client",
        r#"
        local floor = Instance.new("Part")
        floor.Name, floor.Size, floor.Position, floor.Anchored = "Floor", Vector3.new(8, 1, 8), Vector3.new(0, 50, 0), true
        floor.Parent = workspace
        local seen = {}
        for _, event in { "Touched", "LocalSimulationTouched", "TouchEnded", "StoppedTouching" } do
            floor[event]:Connect(function() seen[event] = true end)
        end
        local block = Instance.new("Part")
        block.Position = Vector3.new(0, 52, 0)
        block.Parent = workspace
        task.wait(0.5)
        block:Destroy()
        floor.Position = Vector3.new(0, 80, 0)
        local ball = Instance.new("Part")
        ball.Position = Vector3.new(0, 82, 0)
        ball.Parent = workspace
        task.wait(0.5)
        ball.CFrame = CFrame.new(100, 80, 0)
        task.wait(0.2)
        print(seen.Touched, seen.LocalSimulationTouched, seen.TouchEnded, seen.StoppedTouching)

        local own = Instance.new("Camera")
        own.Parent = workspace
        for _, camera in { workspace.CurrentCamera, own } do
            camera.CameraType = Enum.CameraType.Scriptable
            camera.CFrame = CFrame.new(0, 0, 0)
            local finished = false
            camera.InterpolationFinished:Connect(function() finished = true end)
            camera:Interpolate(CFrame.new(0, 0, 5), CFrame.new(0, 0, -20), 0.1)
            task.wait(0.3)
            print(finished, camera.CFrame.Position.Z)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(3.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["true true true true", "true 5", "false 0"]
    );
}

#[test]
fn the_mouse_names_the_face_it_points_at() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Main",
        r#"
        game.Players.CharacterAutoLoads = false
        local block = Instance.new("Part")
        block.Anchored = true
        block.Size = Vector3.new(40, 30, 20)
        block.CFrame = CFrame.new(0, 100, 0) * CFrame.Angles(math.rad(90), math.rad(90), 0)
        block.Parent = workspace
        "#,
    );
    add_local_script(&server, "Watch", "game.Players.LocalPlayer:GetMouse()");
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 7).unwrap();
    session.run_for(0.1);
    let camera = {
        let client = session.client_mut(index).unwrap();
        client.set_viewport(800, 600);
        client.current_camera().unwrap()
    };
    session.input(index, InputEvent::MouseMove { x: 400.0, y: 300.0 });
    let rows = [
        ([1.0, 0.0, 0.0], "Right"),
        ([-1.0, 0.0, 0.0], "Left"),
        ([0.0, 1.0, 0.0], "Top"),
        ([0.0, -1.0, 0.0], "Bottom"),
        ([0.0, 0.0, 1.0], "Back"),
        ([0.0, 0.0, -1.0], "Front"),
    ];
    for (normal, face) in rows {
        let block = glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
            * glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let out = block * glam::Vec3::from(normal);
        let center = glam::Vec3::new(0.0, 100.0, 0.0);
        let up = if out.y.abs() > 0.9 {
            glam::Vec3::X
        } else {
            glam::Vec3::Y
        };
        let view = glam::camera::rh::view::look_at_mat4(center + out * 60.0, center, up).inverse();
        let (_, rotation, position) = view.to_scale_rotation_translation();
        let cf = rook_types::CFrame {
            position,
            rotation: glam::Mat3::from_quat(rotation),
        };
        let client = session.client_mut(index).unwrap();
        client.set_property(camera, "CFrame", Value::CFrame(cf));
        session.run_for(0.05);
        let client = session.client(index).unwrap();
        let w = client.runtime().world();
        let mouse = w.input.mouse_object.unwrap();
        assert_eq!(
            w.dom.enum_item_property(mouse, "TargetSurface"),
            Some(face),
            "{normal:?}"
        );
    }
}

#[test]
#[ignore = "runs a full 64-player round"]
fn sixty_four_clients_finish_one_round() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Round",
        r#"
        local event = Instance.new("RemoteEvent")
        event.Name = "Round"
        event.Parent = workspace
        local ready, count = {}, 0
        event.OnServerEvent:Connect(function(player, score)
            assert(not ready[player] and score == player.UserId + 64)
            assert(workspace.Score.Value == -1)
            ready[player] = true
            count += 1
            if count == 64 then
                for _, p in game.Players:GetPlayers() do
                    event:FireClient(p, p.UserId)
                end
                workspace.Score.Value = count
                print(count)
            end
        end)
        task.wait()
        local score = Instance.new("IntValue")
        score.Name = "Score"
        score.Value = -1
        score.Parent = workspace
    "#,
    );
    add_local_script(
        &server,
        "Ready",
        r#"
        local id = game.Players.LocalPlayer.UserId
        local event = workspace:WaitForChild("Round")
        local score = workspace:WaitForChild("Score")
        assert(score.Value == -1)
        score.Value = id + 64
        event.OnClientEvent:Connect(function(recipient)
            assert(recipient == id and score.Value == id + 64)
            print(recipient)
        end)
        event:FireServer(score.Value)
        score.Changed:Wait()
        assert(score.Value == 64)
        print(#game.Players:GetPlayers())
    "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    for id in 1..=64 {
        session.join(&format!("Player{id}"), id).unwrap();
    }
    session.run_for(0.3);
    assert_eq!(lines(session.server()), ["64"]);
    for (index, client) in session.clients().enumerate() {
        assert_eq!(lines(client), [(index + 1).to_string(), "64".into()]);
    }
}
