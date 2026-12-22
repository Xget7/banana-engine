use crate::tests::*;

/// InputObject:IsModifierKeyDown sees the modifier keys held during the
/// input trace, mapping Shift/Ctrl/Alt/Meta (left and right, with Super as
/// Meta) and rejecting bad arguments.
#[test]
fn input_object_reports_held_modifier_keys() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Modifiers",
        r#"
        local uis = game:GetService("UserInputService")
        local state = uis:GetGamepadState(Enum.UserInputType.Gamepad1)
        print("server", #state, state[1]:IsModifierKeyDown(Enum.ModifierKey.Shift))
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Modifiers",
        r#"
        local uis = game:GetService("UserInputService")
        local first
        local function report(tag, input)
            print(tag, input.KeyCode.Name,
                input:IsModifierKeyDown(Enum.ModifierKey.Shift),
                input:IsModifierKeyDown(Enum.ModifierKey.Ctrl),
                input:IsModifierKeyDown(Enum.ModifierKey.Alt),
                input:IsModifierKeyDown(Enum.ModifierKey.Meta))
        end
        uis.InputBegan:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.Keyboard then
                first = first or input
                report("down", input)
            end
        end)
        uis.InputEnded:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.Keyboard then
                report("up", input)
            end
        end)
        task.wait(0.1)
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("missing", function() return first:IsModifierKeyDown() end)
        check("wrong-enum", function()
            return first:IsModifierKeyDown(Enum.KeyCode.LeftShift)
        end)
        check("wrong-type", function() return first:IsModifierKeyDown(true) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Mods", 1).unwrap();
    session.run_for(0.05);
    let key = |session: &mut Session, code: &str, down: bool| {
        session.input(
            index,
            InputEvent::Key {
                code: code.into(),
                down,
            },
        );
    };
    key(&mut session, "E", true);
    key(&mut session, "E", false);
    for code in ["LeftShift", "RightShift"] {
        key(&mut session, code, true);
    }
    key(&mut session, "LeftShift", false);
    key(&mut session, "RightShift", false);
    for code in ["LeftControl", "RightControl"] {
        key(&mut session, code, true);
    }
    key(&mut session, "LeftControl", false);
    key(&mut session, "RightControl", false);
    for code in ["LeftAlt", "RightAlt"] {
        key(&mut session, code, true);
    }
    key(&mut session, "LeftAlt", false);
    key(&mut session, "RightAlt", false);
    for code in ["LeftMeta", "RightMeta"] {
        key(&mut session, code, true);
    }
    key(&mut session, "LeftMeta", false);
    key(&mut session, "RightMeta", false);
    for code in ["LeftSuper", "RightSuper"] {
        key(&mut session, code, true);
    }
    key(&mut session, "LeftSuper", false);
    key(&mut session, "RightSuper", false);
    session.run_for(0.2);
    assert_eq!(lines(session.server()), ["server 24 false"]);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "down E false false false false",
            "up E false false false false",
            "down LeftShift true false false false",
            "down RightShift true false false false",
            "up LeftShift true false false false",
            "up RightShift false false false false",
            "down LeftControl false true false false",
            "down RightControl false true false false",
            "up LeftControl false true false false",
            "up RightControl false false false false",
            "down LeftAlt false false true false",
            "down RightAlt false false true false",
            "up LeftAlt false false true false",
            "up RightAlt false false false false",
            "down LeftMeta false false false true",
            "down RightMeta false false false true",
            "up LeftMeta false false false true",
            "up RightMeta false false false false",
            "down LeftSuper false false false true",
            "down RightSuper false false false true",
            "up LeftSuper false false false true",
            "up RightSuper false false false false",
            "missing false Argument 1 missing or nil",
            "wrong-enum false Unable to cast KeyCode to ModifierKey",
            "wrong-type false Unable to cast bool to ModifierKey",
        ]
    );
}

#[test]
fn input_object_is_kept_per_key_with_its_own_modifiers() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Modifiers",
        r#"
        local uis = game:GetService("UserInputService")
        local objects = {}
        local function mods(input)
            local text = ""
            for _, name in { "Shift", "Ctrl", "Alt", "Meta" } do
                text ..= input:IsModifierKeyDown(Enum.ModifierKey[name]) and "1" or "0"
            end
            return text
        end
        local function report(event, input)
            if input.UserInputType ~= Enum.UserInputType.Keyboard then
                return
            end
            local name = input.KeyCode.Name
            local first = objects.LeftShift or input
            local known = objects[name]
            objects[name] = known or input
            print(event, name, known == nil and "new" or known == input,
                first.UserInputState.Name, mods(first), mods(input))
        end
        uis.InputBegan:Connect(function(input) report("began", input) end)
        uis.InputEnded:Connect(function(input) report("ended", input) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let one = session.join("One", 1).unwrap();
    let two = session.join("Two", 2).unwrap();
    session.run_for(0.05);
    let key = |session: &mut Session, client, code: &str, down| {
        session.input(
            client,
            InputEvent::Key {
                code: code.into(),
                down,
            },
        );
    };
    for (code, down) in [
        ("LeftShift", true),
        ("LeftShift", false),
        ("LeftControl", true),
        ("LeftControl", false),
        ("LeftShift", true),
        ("LeftAlt", true),
        ("LeftShift", false),
        ("LeftAlt", false),
    ] {
        key(&mut session, one, code, down);
    }
    key(&mut session, two, "LeftShift", true);
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(one).unwrap()),
        [
            "began LeftShift new Begin 1000 1000",
            "ended LeftShift true End 0000 0000",
            "began LeftControl new End 0000 0100",
            "ended LeftControl true End 0000 0000",
            "began LeftShift true Begin 1000 1000",
            "began LeftAlt new Begin 1000 1010",
            "ended LeftShift true End 0010 0010",
            "ended LeftAlt true End 0010 0000",
        ]
    );
    assert_eq!(
        lines(session.client(two).unwrap()),
        ["began LeftShift new Begin 1000 1000"]
    );
}

#[test]
fn input_object_a_script_destroyed_is_replaced() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Destroys",
        r#"
        local last
        game:GetService("UserInputService").InputEnded:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.Keyboard then
                print(last == input, input.KeyCode.Name, input.UserInputState.Name)
                last = input
                input:Destroy()
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Destroys", 1).unwrap();
    session.run_for(0.05);
    for down in [true, false, true, false] {
        session.input(
            index,
            InputEvent::Key {
                code: "E".into(),
                down,
            },
        );
        session.run_for(0.05);
    }
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["false E End", "false E End"]
    );
}

#[test]
fn a_mouse_button_keeps_its_input_object_until_it_is_released() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Buttons",
        r#"
        local uis = game:GetService("UserInputService")
        local held = {}
        local function isButton(input)
            return input.UserInputType.Name:find("^MouseButton") ~= nil
        end
        local function at(input)
            return `{input.UserInputState.Name} {input.Position.X},{input.Position.Y}`
        end
        uis.InputBegan:Connect(function(input)
            if isButton(input) then
                held[input.UserInputType] = input
                print("began", input.UserInputType.Name, at(input))
                input.Changed:Connect(function(property)
                    print("changed", input.UserInputType.Name, property)
                end)
            end
        end)
        uis.InputChanged:Connect(function()
            for _, button in { "MouseButton1", "MouseButton2", "MouseButton3" } do
                local input = held[Enum.UserInputType[button]]
                if input then print("moved", button, at(input)) end
            end
        end)
        uis.InputEnded:Connect(function(input)
            if isButton(input) then
                local begun = held[input.UserInputType]
                held[input.UserInputType] = nil
                print("ended", input.UserInputType.Name, begun == input, at(begun))
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let client = session.join("Mouse", 1).unwrap();
    session.run_for(0.05);
    let inset = 58.0;
    let move_to = |x: f32, y: f32| InputEvent::MouseMove { x, y: y + inset };
    for button in 1..=3 {
        for event in [
            move_to(10.0, 20.0),
            InputEvent::MouseButton { button, down: true },
            move_to(30.0, 40.0),
            InputEvent::MouseButton {
                button,
                down: false,
            },
        ] {
            session.input(client, event);
            session.run_for(0.05);
        }
    }
    let expected: Vec<String> = (1..=3)
        .flat_map(|n| {
            [
                format!("began MouseButton{n} Begin 10,20"),
                format!("moved MouseButton{n} Begin 10,20"),
                format!("changed MouseButton{n} UserInputState"),
                format!("changed MouseButton{n} Position"),
                format!("ended MouseButton{n} true End 30,40"),
            ]
        })
        .collect();
    assert_eq!(lines(session.client(client).unwrap()), expected);
}
