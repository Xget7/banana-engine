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
