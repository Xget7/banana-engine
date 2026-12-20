use crate::tests::*;

/// GamepadService's cursor starts disabled; Enable/Disable toggle
/// GamepadCursorEnabled with Changed signals, Enable accepts an optional
/// GuiObject under a GUI root and rejects bad arguments/unparented objects,
/// and scripts cannot write the read-only property. Server scripts see the
/// same toggle.
#[test]
fn gamepad_service_cursor_switch_and_validation() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Cursor",
        r#"
        local gs = game:GetService("GamepadService")
        print("server", gs.GamepadCursorEnabled)
        gs:EnableGamepadCursor()
        print("server on", gs.GamepadCursorEnabled)
        gs:DisableGamepadCursor()
        print("server off", gs.GamepadCursorEnabled)
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Cursor",
        r#"
        local gs = game:GetService("GamepadService")
        print("default", gs.GamepadCursorEnabled)
        gs:GetPropertyChangedSignal("GamepadCursorEnabled"):Connect(function()
            print("changed", gs.GamepadCursorEnabled)
        end)
        gs:EnableGamepadCursor()
        print("enabled", gs.GamepadCursorEnabled)
        gs:EnableGamepadCursor()
        gs:DisableGamepadCursor()
        print("disabled", gs.GamepadCursorEnabled)
        gs:DisableGamepadCursor()
        local button = Instance.new("TextButton")
        button.Parent = script.Parent
        gs:EnableGamepadCursor(button)
        print("target", gs.GamepadCursorEnabled)
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("bad-type", function() gs:EnableGamepadCursor("x") end)
        check("not-gui", function() gs:EnableGamepadCursor(workspace) end)
        local loose = Instance.new("TextButton")
        check("unparented", function() gs:EnableGamepadCursor(loose) end)
        check("write-denied", function() gs.GamepadCursorEnabled = false end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Cursor", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        ["server false", "server on true", "server off false"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "default false",
            "changed true",
            "enabled true",
            "changed false",
            "disabled false",
            "changed true",
            "target true",
            "bad-type false Unable to cast value to Object",
            "not-gui false EnableGamepadCursor expects a GuiObject",
            "unparented false EnableGamepadCursor expects a GuiObject parented to a BasePlayerGui",
            "write-denied false The current thread cannot write 'GamepadCursorEnabled' (lacking capability RobloxScript)",
        ]
    );
}
