use crate::tests::*;

/// A client LocalScript running `script`.
fn client_with(script: &str) -> (Session, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(&server, screen, "LocalScript", "Controller", script);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player", 1).unwrap();
    session.run_for(0.1);
    (session, index)
}

#[test]
fn controller_buttons_follow_keyboard_and_gamepad_input() {
    let (mut session, index) = client_with(
        r#"
        local service = game:GetService("ControllerService")
        local humanoid = service:FindFirstChildOfClass("HumanoidController")
        humanoid:BindButton(Enum.Button.Jump, "Jump")
        humanoid:BindButton(Enum.Button.Dismount, "Dismount")
        humanoid.ButtonChanged:Connect(function(button)
            print("changed", button.Name, humanoid:GetButton(button))
        end)
        print("start", humanoid:GetButton(Enum.Button.Jump), humanoid:GetButton(Enum.Button.Dismount))
        "#,
    );
    session.run_for(0.05);
    let mut out = lines(session.client(index).unwrap());
    assert_eq!(out, ["start false false"]);
    for (code, expected) in [("Space", "Jump"), ("Backspace", "Dismount")] {
        session.input(
            index,
            InputEvent::Key {
                code: code.into(),
                down: true,
            },
        );
        session.input(
            index,
            InputEvent::Key {
                code: code.into(),
                down: true,
            },
        );
        session.input(
            index,
            InputEvent::Key {
                code: code.into(),
                down: false,
            },
        );
        session.input(
            index,
            InputEvent::Key {
                code: code.into(),
                down: false,
            },
        );
        session.run_for(0.05);
        out.extend(lines(session.client(index).unwrap()));
        assert_eq!(
            out,
            vec![
                "start false false".to_owned(),
                format!("changed {expected} true"),
                format!("changed {expected} false"),
            ]
        );
        out.clear();
        out.push("start false false".to_owned());
    }
    session.input(
        index,
        InputEvent::GamepadConnected {
            pad: 0,
            kind: crate::GamepadKind::Xbox,
            supported: rook_types::GamepadKey::ITEMS
                .iter()
                .map(|&(_, k)| k)
                .collect(),
        },
    );
    for (key, expected) in [
        (rook_types::GamepadKey::ButtonA, "Jump"),
        (rook_types::GamepadKey::ButtonB, "Dismount"),
    ] {
        session.input(
            index,
            InputEvent::GamepadButton {
                pad: 0,
                key,
                down: true,
            },
        );
        session.input(
            index,
            InputEvent::GamepadButton {
                pad: 0,
                key,
                down: false,
            },
        );
        session.run_for(0.05);
        out.extend(lines(session.client(index).unwrap()));
        assert_eq!(
            out,
            vec![
                "start false false".to_owned(),
                format!("changed {expected} true"),
                format!("changed {expected} false"),
            ]
        );
        out.clear();
        out.push("start false false".to_owned());
    }
}

#[test]
fn controller_binds_stay_on_their_side_and_client() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Server",
        r#"
        local service = game:GetService("ControllerService")
        assert(service == nil)
        local humanoid = Instance.new("VehicleController")
        humanoid:BindButton(Enum.Button.Jump, "server jump")
        humanoid.ButtonChanged:Connect(function(button)
            print("server changed", button.Name, humanoid:GetButton(button))
        end)
        print("server start", humanoid:GetButton(Enum.Button.Jump))
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Controller",
        r#"
        local service = game:GetService("ControllerService")
        local humanoid = service:FindFirstChildOfClass("HumanoidController")
        humanoid:BindButton(Enum.Button.Jump, "jump")
        humanoid.ButtonChanged:Connect(function(button)
            print(game.Players.LocalPlayer.Name, button.Name, humanoid:GetButton(button))
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let first = session.join("First", 1).unwrap();
    let second = session.join("Second", 2).unwrap();
    session.run_for(0.1);
    assert_eq!(lines(session.server()), ["server start false"]);
    session.input(
        first,
        InputEvent::Key {
            code: "Space".into(),
            down: true,
        },
    );
    session.input(
        second,
        InputEvent::Key {
            code: "Space".into(),
            down: true,
        },
    );
    session.run_for(0.05);
    assert_eq!(lines(session.client(first).unwrap()), ["First Jump true"]);
    assert_eq!(lines(session.client(second).unwrap()), ["Second Jump true"]);
    session.input(
        first,
        InputEvent::Key {
            code: "Space".into(),
            down: false,
        },
    );
    session.input(
        second,
        InputEvent::Key {
            code: "Space".into(),
            down: false,
        },
    );
    session.run_for(0.05);
    assert_eq!(lines(session.client(first).unwrap()), ["First Jump false"]);
    assert_eq!(
        lines(session.client(second).unwrap()),
        ["Second Jump false"]
    );
    assert!(lines(session.server()).is_empty());
}

#[test]
fn controller_unbinding_stops_events_but_keeps_the_held_state() {
    let (mut session, index) = client_with(
        r#"
        local service = game:GetService("ControllerService")
        local humanoid = service:FindFirstChildOfClass("HumanoidController")
        humanoid:BindButton(Enum.Button.Jump, "jump")
        humanoid.ButtonChanged:Connect(function(button)
            print("changed", button.Name, humanoid:GetButton(button))
        end)
        "#,
    );
    session.input(
        index,
        InputEvent::Key {
            code: "Space".into(),
            down: true,
        },
    );
    session.run_for(0.05);
    assert_eq!(lines(session.client(index).unwrap()), ["changed Jump true"]);
    session
        .client_mut(index)
        .unwrap()
        .runtime()
        .run_source(
            "Controller.Unbind",
            "local h = game:GetService('ControllerService'):FindFirstChildOfClass('HumanoidController') h:UnbindButton(Enum.Button.Jump) print('unbound', pcall(function() return h:GetButton(Enum.Button.Jump) end)) h:BindButton(Enum.Button.Jump, 'jump') print('held', h:GetButton(Enum.Button.Jump)) h:UnbindButton(Enum.Button.Jump)",
            None,
        )
        .unwrap();
    session.run_for(0.05);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "unbound false Button has not been bound. Call BindButton first.",
            "held true",
        ]
    );
    session.input(
        index,
        InputEvent::Key {
            code: "Space".into(),
            down: false,
        },
    );
    session.input(
        index,
        InputEvent::Key {
            code: "Space".into(),
            down: true,
        },
    );
    session.run_for(0.05);
    assert!(lines(session.client(index).unwrap()).is_empty());
    session
        .client_mut(index)
        .unwrap()
        .runtime()
        .run_source(
            "Controller.Held",
            "local h = game:GetService('ControllerService'):FindFirstChildOfClass('HumanoidController') h:BindButton(Enum.Button.Jump, 'jump') print('held', h:GetButton(Enum.Button.Jump))",
            None,
        )
        .unwrap();
    session.run_for(0.05);
    assert_eq!(lines(session.client(index).unwrap()), ["held true"]);
}

#[test]
fn button_changed_reaches_controllers_in_the_order_they_bound_the_button() {
    let (mut session, client) = client_with(
        r#"
        local heard = {}
        local controllers = {}
        for i = 1, 12 do
            local controller = Instance.new("HumanoidController")
            controllers[i] = controller
            controller.ButtonChanged:Connect(function()
                table.insert(heard, i)
            end)
        end
        for i = 12, 1, -1 do
            controllers[i]:BindButton(Enum.Button.Jump, "Jump")
        end
        controllers[12]:BindButton(Enum.Button.Jump, "Again")
        controllers[5]:UnbindButton(Enum.Button.Jump)
        controllers[5]:BindButton(Enum.Button.Jump, "Back")
        controllers[7]:UnbindButton(Enum.Button.Jump)
        task.wait(0.2)
        print(table.concat(heard, " "))
        "#,
    );
    session.input(
        client,
        InputEvent::Key {
            code: "Space".into(),
            down: true,
        },
    );
    session.run_for(0.5);
    assert_eq!(
        lines(session.client(client).unwrap()),
        ["12 11 10 9 8 6 4 3 2 1 5"]
    );
}

#[test]
fn virtual_keys_reach_input_events_but_not_controllers() {
    let (mut session, index) = client_with(
        r#"
        local uis = game:GetService("UserInputService")
        local Button, Key = Enum.Button, Enum.KeyCode
        local controller = Instance.new("VehicleController", workspace)
        controller:BindButton(Button.Jump, "jump")
        controller:BindButton(Button.Dismount, "leave")
        local events = {}
        controller.ButtonChanged:Connect(function(button)
            table.insert(events, "button:" .. button.Name)
        end)
        uis.InputBegan:Connect(function(input) table.insert(events, "began:" .. input.KeyCode.Name) end)
        uis.InputEnded:Connect(function(input) table.insert(events, "ended:" .. input.KeyCode.Name) end)
        local vi = uis:CreateVirtualInput()
        local function report(label, ok, err)
            task.wait(0.05)
            print(label, ok, err, controller:GetButton(Button.Jump), controller:GetButton(Button.Dismount), table.concat(events, ","))
            table.clear(events)
        end
        for _, key in { Key.Space, Key.Backspace, Key.ButtonA, Key.ButtonB } do
            report("press " .. key.Name, pcall(function() vi:SendKey(true, key) end))
            report("release " .. key.Name, pcall(function() vi:SendKey(false, key) end))
        end
        report("repeated", pcall(function() vi:SendKey(true, Key.Space, true) end))
        "#,
    );
    session.run_for(1.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "press Space true nil false false began:Space",
            "release Space true nil false false ended:Space",
            "press Backspace true nil false false began:Backspace",
            "release Backspace true nil false false ended:Backspace",
            "press ButtonA true nil false false began:ButtonA",
            "release ButtonA true nil false false ended:ButtonA",
            "press ButtonB false VirtualInput::SendKey: key is permanently bound to a CoreGUI core action. VirtualInput cannot process this key. false false ",
            "release ButtonB false VirtualInput::SendKey: key is permanently bound to a CoreGUI core action. VirtualInput cannot process this key. false false ",
            "repeated false VirtualInput::SendKey: isRepeatedKey is only valid for text manipulation keys. false false ",
        ]
    );
}
